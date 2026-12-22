//! Audio effects (EQ, pitch, reverb, echo, distortion, 8D) and the visualizer tap.
//!
//! Speed is done by the player's resampler, which also raises the pitch. "Speed (keep
//! pitch)" and the pitch slider use a granular pitch shifter here to correct for that.

use std::f32::consts::PI;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rodio::Source;
use rodio::source::SeekError;
use serde::{Deserialize, Serialize};

pub const EQ_FREQS: [f32; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FxSettings {
    pub preset: String,
    /// Tempo with the pitch kept (0.5..2).
    pub speed: f32,
    /// Tempo and pitch together, like a record (0.5..2).
    pub speed_pitch: f32,
    /// Semitones (-12..12).
    pub pitch: f32,
    /// 0..100.
    pub reverb: f32,
    pub echo: f32,
    pub distortion: f32,
    /// Rotating stereo ("8D audio"), 0..100.
    pub spatial: f32,
    /// Output gain (0..2).
    pub volume: f32,
    /// Decibels per band (-12..12).
    pub eq: [f32; 10],
    /// Speed slider changes pitch too (record style) instead of keeping it.
    pub link: bool,
    /// "Clear sound" enhancer and its tone controls (-50..50 %).
    pub clear: bool,
    pub vocal: f32,
    pub treble: f32,
    pub bass: f32,
}

impl Default for FxSettings {
    fn default() -> Self {
        Self {
            preset: "p_default".into(),
            speed: 1.0,
            speed_pitch: 1.0,
            pitch: 0.0,
            reverb: 0.0,
            echo: 0.0,
            distortion: 0.0,
            spatial: 0.0,
            volume: 1.0,
            eq: [0.0; 10],
            link: true,
            clear: false,
            vocal: 0.0,
            treble: 0.0,
            bass: 0.0,
        }
    }
}

pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub apply: fn(&mut FxSettings),
}

/// Built-in presets, same names and values as Riff.
pub const PRESETS: &[Preset] = &[
    Preset { id: "p_default", name: "Normal", apply: |_| {} },
    Preset { id: "p_speedup", name: "Speed up (orig pitch)", apply: |s| s.speed = 1.35 },
    Preset { id: "p_speedup_pitch", name: "Speed up", apply: |s| s.speed_pitch = 1.30 },
    Preset {
        id: "p_slowed",
        name: "Slowed + reverb",
        apply: |s| {
            s.speed_pitch = 0.82;
            s.reverb = 65.0;
            s.echo = 15.0;
        },
    },
    Preset {
        id: "p_nightcore",
        name: "Nightcore",
        apply: |s| {
            s.speed_pitch = 1.25;
            s.reverb = 20.0;
        },
    },
    Preset {
        id: "p_daycore",
        name: "Daycore",
        apply: |s| {
            s.speed_pitch = 0.75;
            s.reverb = 35.0;
        },
    },
    Preset {
        id: "p_bass",
        name: "Bass Boost",
        apply: |s| s.eq = [9.0, 7.0, 5.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    },
    Preset {
        id: "p_lofi",
        name: "Lo-Fi",
        apply: |s| {
            s.speed_pitch = 0.94;
            s.reverb = 25.0;
            s.eq = [2.0, 3.0, 2.0, 0.0, 0.0, -1.0, -3.0, -6.0, -9.0, -12.0];
        },
    },
    Preset {
        id: "p_vaporwave",
        name: "Vaporwave",
        apply: |s| {
            s.speed_pitch = 0.8;
            s.reverb = 55.0;
            s.echo = 25.0;
            s.eq = [3.0, 2.0, 0.0, 0.0, 0.0, 0.0, -2.0, -4.0, -6.0, -8.0];
        },
    },
    Preset {
        id: "p_8d",
        name: "8D Audio",
        apply: |s| {
            s.spatial = 80.0;
            s.reverb = 30.0;
        },
    },
    Preset {
        id: "p_concert",
        name: "Concert Hall",
        apply: |s| {
            s.reverb = 80.0;
            s.eq = [2.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 2.0, 1.0];
        },
    },
    Preset {
        id: "p_vocal",
        name: "Vocal Boost",
        apply: |s| s.eq = [-2.0, -2.0, -1.0, 0.0, 2.0, 4.0, 4.0, 3.0, 1.0, 0.0],
    },
    Preset {
        id: "p_distortion",
        name: "Distortion",
        apply: |s| {
            s.distortion = 75.0;
            s.volume = 1.25;
        },
    },
];

impl FxSettings {
    pub fn preset(id: &str) -> Self {
        let mut s = FxSettings { preset: id.into(), ..Default::default() };
        if let Some(p) = PRESETS.iter().find(|p| p.id == id) {
            (p.apply)(&mut s);
        }
        s
    }

    /// Rate the player resamples at.
    pub fn rate(&self) -> f32 {
        (self.speed * self.speed_pitch).clamp(0.25, 4.0)
    }

    /// EQ gains with the enhancer's tone controls added.
    pub fn eq_gains(&self) -> [f32; 10] {
        let mut eq = self.eq;
        if self.clear {
            let db = |pct: f32| pct * 0.12;
            for (i, g) in eq.iter_mut().enumerate() {
                *g += match i {
                    0..=2 => db(self.bass),
                    5 | 6 => db(self.vocal),
                    8 | 9 => db(self.treble),
                    _ => 0.0,
                };
            }
        }
        eq
    }

    /// Pitch correction applied before resampling.
    fn shift(&self) -> f32 {
        2f32.powf(self.pitch / 12.0) / self.speed.max(0.25)
    }
}

/// Settings shared with the audio thread. `version` tells it to rebuild its filters.
#[derive(Default)]
pub struct FxParams {
    settings: Mutex<FxSettings>,
    version: AtomicU64,
}

impl FxParams {
    pub fn new(s: FxSettings) -> Self {
        Self { settings: Mutex::new(s), version: AtomicU64::new(1) }
    }

    pub fn set(&self, s: &FxSettings) {
        if let Ok(mut g) = self.settings.lock() {
            *g = s.clone();
        }
        self.version.fetch_add(1, Ordering::AcqRel);
    }
}

// --------------------------------------------------------------- visualizer

pub const VIS_LEN: usize = 2048;

/// The last samples played (mono), for the spectrum.
pub struct Vis {
    ring: Mutex<(Vec<f32>, usize, u32)>,
}

impl Default for Vis {
    fn default() -> Self {
        Self { ring: Mutex::new((vec![0.0; VIS_LEN], 0, 44_100)) }
    }
}

impl Vis {
    fn push(&self, samples: &[f32], rate: u32) {
        if let Ok(mut g) = self.ring.try_lock() {
            let (ring, pos, r) = &mut *g;
            *r = rate;
            for &s in samples {
                ring[*pos] = s;
                *pos = (*pos + 1) % VIS_LEN;
            }
        }
    }

    pub fn clear(&self) {
        if let Ok(mut g) = self.ring.lock() {
            g.0.iter_mut().for_each(|s| *s = 0.0);
        }
    }

    /// Band magnitudes 0..1 on a log frequency scale (Goertzel over 1024 samples).
    pub fn spectrum(&self, bands: usize) -> Vec<f32> {
        let (samples, rate) = {
            let Ok(g) = self.ring.lock() else { return vec![0.0; bands] };
            let (ring, pos, rate) = &*g;
            let n = 1024;
            let start = (*pos + VIS_LEN - n) % VIS_LEN;
            ((0..n).map(|i| ring[(start + i) % VIS_LEN]).collect::<Vec<f32>>(), *rate as f32)
        };
        let n = samples.len() as f32;
        let windowed: Vec<f32> = samples
            .iter()
            .enumerate()
            .map(|(i, s)| s * (0.5 - 0.5 * (2.0 * PI * i as f32 / n).cos()))
            .collect();
        (0..bands)
            .map(|b| {
                let f = 45.0 * (14000.0f32 / 45.0).powf(b as f32 / (bands - 1).max(1) as f32);
                let w = 2.0 * PI * f / rate;
                let coeff = 2.0 * w.cos();
                let (mut s1, mut s2) = (0.0f32, 0.0f32);
                for &x in &windowed {
                    let s0 = x + coeff * s1 - s2;
                    s2 = s1;
                    s1 = s0;
                }
                let power = (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0);
                let mag = power.sqrt() / (n / 4.0);
                // dB scale, -60..0 to 0..1, with a gentle tilt so highs show up.
                let db = 20.0 * (mag * (1.0 + b as f32 / bands as f32 * 2.0)).max(1e-6).log10();
                ((db + 60.0) / 60.0).clamp(0.0, 1.0)
            })
            .collect()
    }

    /// RMS level of the last ~23 ms, 0..1.
    pub fn level(&self) -> f32 {
        let Ok(g) = self.ring.lock() else { return 0.0 };
        let (ring, pos, _) = &*g;
        let n = 1024;
        let sum: f32 = (0..n).map(|i| ring[(*pos + VIS_LEN - 1 - i) % VIS_LEN].powi(2)).sum();
        (sum / n as f32).sqrt().min(1.0)
    }
}

// ------------------------------------------------------------------ DSP

#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn peaking(rate: f32, freq: f32, db: f32, q: f32) -> Self {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * freq / rate;
        let alpha = w.sin() / (2.0 * q);
        let cos = w.cos();
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: -2.0 * cos / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: -2.0 * cos / a0,
            a2: (1.0 - alpha / a) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Two crossfaded read heads on a delay line moving at (1 - ratio) per sample.
struct PitchShifter {
    buf: Vec<f32>,
    write: usize,
    phase: f32,
    window: f32,
}

impl PitchShifter {
    fn new(rate: f32) -> Self {
        let window = (rate * 0.06).round();
        Self { buf: vec![0.0; (window as usize) * 2 + 4], write: 0, phase: 0.0, window }
    }

    fn run(&mut self, x: f32, ratio: f32) -> f32 {
        let len = self.buf.len();
        self.buf[self.write] = x;
        self.phase = (self.phase + (1.0 - ratio) / self.window).rem_euclid(1.0);
        let tap = |phase: f32, buf: &[f32], write: usize| {
            let d = phase * self.window + 1.0;
            let pos = write as f32 - d + len as f32;
            let i = pos.floor() as usize;
            let frac = pos - pos.floor();
            let a = buf[i % len];
            let b = buf[(i + 1) % len];
            a + (b - a) * frac
        };
        let p2 = (self.phase + 0.5) % 1.0;
        let g1 = (PI * self.phase).sin().powi(2);
        let g2 = (PI * p2).sin().powi(2);
        let y = tap(self.phase, &self.buf, self.write) * g1 + tap(p2, &self.buf, self.write) * g2;
        self.write = (self.write + 1) % len;
        y
    }
}

struct Comb {
    buf: Vec<f32>,
    i: usize,
    store: f32,
}

impl Comb {
    fn run(&mut self, x: f32, feedback: f32, damp: f32) -> f32 {
        let y = self.buf[self.i];
        self.store = y * (1.0 - damp) + self.store * damp;
        self.buf[self.i] = x + self.store * feedback;
        self.i = (self.i + 1) % self.buf.len();
        y
    }
}

struct AllPass {
    buf: Vec<f32>,
    i: usize,
}

impl AllPass {
    fn run(&mut self, x: f32) -> f32 {
        let b = self.buf[self.i];
        let y = b - x;
        self.buf[self.i] = x + b * 0.5;
        self.i = (self.i + 1) % self.buf.len();
        y
    }
}

/// Freeverb-style reverb for one channel.
struct Reverb {
    combs: Vec<Comb>,
    allpasses: Vec<AllPass>,
}

impl Reverb {
    fn new(rate: f32, spread: usize) -> Self {
        let scale = rate / 44_100.0;
        let len = |n: usize| (((n + spread) as f32) * scale).max(1.0) as usize;
        Self {
            combs: [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617]
                .iter()
                .map(|&n| Comb { buf: vec![0.0; len(n)], i: 0, store: 0.0 })
                .collect(),
            allpasses: [556, 441, 341, 225].iter().map(|&n| AllPass { buf: vec![0.0; len(n)], i: 0 }).collect(),
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        let input = x * 0.015;
        let mut out: f32 = self.combs.iter_mut().map(|c| c.run(input, 0.84, 0.2)).sum();
        for a in &mut self.allpasses {
            out = a.run(out);
        }
        out
    }
}

struct Channel {
    eq: Vec<Biquad>,
    shifter: PitchShifter,
    echo: Vec<f32>,
    echo_i: usize,
    reverb: Reverb,
}

/// Wraps a source and applies `FxParams` to it.
pub struct Fx<S: Source> {
    inner: S,
    params: Arc<FxParams>,
    vis: Arc<Vis>,
    version: u64,
    s: FxSettings,
    rate: u32,
    channels: Vec<Channel>,
    frame: Vec<f32>,
    out_i: usize,
    tap: Vec<f32>,
    t: f32,
    check: u32,
}

impl<S: Source> Fx<S> {
    pub fn new(inner: S, params: Arc<FxParams>, vis: Arc<Vis>) -> Self {
        let mut fx = Self {
            inner,
            params,
            vis,
            version: 0,
            s: FxSettings::default(),
            rate: 0,
            channels: Vec::new(),
            frame: Vec::new(),
            out_i: 0,
            tap: Vec::with_capacity(512),
            t: 0.0,
            check: 0,
        };
        fx.refresh(true);
        fx
    }

    fn refresh(&mut self, force: bool) {
        let v = self.params.version.load(Ordering::Acquire);
        let rate = self.inner.sample_rate().get();
        let n = self.inner.channels().get() as usize;
        if !force && v == self.version && rate == self.rate && n == self.channels.len() {
            return;
        }
        if let Ok(g) = self.params.settings.try_lock() {
            self.s = g.clone();
        } else if !force {
            return;
        }
        self.version = v;
        let r = rate as f32;
        let rebuild = rate != self.rate || n != self.channels.len();
        self.rate = rate;
        if rebuild {
            self.channels = (0..n)
                .map(|c| Channel {
                    eq: Vec::new(),
                    shifter: PitchShifter::new(r),
                    echo: vec![0.0; (r * 0.33) as usize],
                    echo_i: 0,
                    reverb: Reverb::new(r, c * 23),
                })
                .collect();
        }
        let gains = self.s.eq_gains();
        let bands: Vec<Biquad> = EQ_FREQS
            .iter()
            .zip(gains.iter())
            .filter(|(f, db)| db.abs() > 0.05 && **f < r * 0.45)
            .map(|(&f, &db)| Biquad::peaking(r, f, db, 1.1))
            .collect();
        for ch in &mut self.channels {
            // Keep filter state when only gains change, to avoid clicks.
            if ch.eq.len() == bands.len() {
                for (old, new) in ch.eq.iter_mut().zip(&bands) {
                    let (z1, z2) = (old.z1, old.z2);
                    *old = *new;
                    old.z1 = z1;
                    old.z2 = z2;
                }
            } else {
                ch.eq = bands.clone();
            }
        }
    }

    fn process_frame(&mut self) {
        let s = &self.s;
        let shift = s.shift();
        let shifting = (shift - 1.0).abs() > 0.002;
        let reverb = s.reverb / 100.0;
        let echo = s.echo / 100.0;
        let drive = s.distortion / 100.0;
        for (x, ch) in self.frame.iter_mut().zip(self.channels.iter_mut()) {
            let mut y = *x;
            for b in &mut ch.eq {
                y = b.run(y);
            }
            if shifting {
                y = ch.shifter.run(y, shift);
            }
            if echo > 0.0 {
                let d = ch.echo[ch.echo_i];
                ch.echo[ch.echo_i] = y + d * (0.25 + 0.35 * echo);
                ch.echo_i = (ch.echo_i + 1) % ch.echo.len();
                y += d * echo * 0.6;
            }
            if reverb > 0.0 {
                let wet = ch.reverb.run(y);
                y = y * (1.0 - 0.35 * reverb) + wet * reverb * 0.9;
            }
            if drive > 0.0 {
                let k = 1.0 + drive * 18.0;
                y = (y * k).tanh() / k.tanh() * drive + y * (1.0 - drive);
            }
            *x = y * s.volume;
        }
        if s.spatial > 0.0 && self.frame.len() == 2 {
            let amt = s.spatial / 100.0;
            let pan = (2.0 * PI * 0.12 * self.t).sin() * amt;
            let mid = (self.frame[0] + self.frame[1]) * 0.5;
            let side = (self.frame[0] - self.frame[1]) * 0.5 * (1.0 - amt);
            let (gl, gr) = (((1.0 - pan) * 0.5).sqrt() * 1.2, ((1.0 + pan) * 0.5).sqrt() * 1.2);
            self.frame[0] = mid * gl + side;
            self.frame[1] = mid * gr - side;
            self.t += 1.0 / self.rate.max(1) as f32;
            if self.t > 1000.0 {
                self.t -= 1000.0;
            }
        }
        // Soft limiter so boosts do not clip harshly.
        for x in &mut self.frame {
            if x.abs() > 0.95 {
                *x = x.signum() * (0.95 + (x.abs() - 0.95).tanh() * 0.05);
            }
        }
        let mono = self.frame.iter().sum::<f32>() / self.frame.len().max(1) as f32;
        self.tap.push(mono);
        if self.tap.len() >= 512 {
            self.vis.push(&self.tap, self.rate);
            self.tap.clear();
        }
    }
}

impl<S: Source> Iterator for Fx<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.out_i < self.frame.len() {
            let v = self.frame[self.out_i];
            self.out_i += 1;
            return Some(v);
        }
        self.check += 1;
        if self.check >= 256 {
            self.check = 0;
            self.refresh(false);
        }
        let n = self.channels.len().max(1);
        self.frame.clear();
        for _ in 0..n {
            self.frame.push(self.inner.next()?);
        }
        self.process_frame();
        self.out_i = 1;
        Some(self.frame[0])
    }
}

impl<S: Source> Source for Fx<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }

    fn channels(&self) -> rodio::ChannelCount {
        self.inner.channels()
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.out_i = self.frame.len();
        self.inner.try_seek(pos)
    }
}
