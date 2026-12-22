//! Audio engine: plays a local file or a stream on the default output device,
//! through the effects chain.

use std::cell::{Cell, RefCell};
use std::fs::File;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rodio::{Decoder, MixerDeviceSink, Player};

use crate::fx::{Fx, FxParams, FxSettings, Vis};
use crate::stream::PcmStream;

pub struct Engine {
    // Output stream must stay alive for as long as anything plays.
    sink: MixerDeviceSink,
    player: RefCell<Player>,
    /// The previous song fading out during a crossfade, and when it began.
    old: RefCell<Option<(Player, Instant)>>,
    /// When the current song began fading in.
    fade_in: Cell<Option<Instant>>,
    volume: Cell<f32>,
    speed: Cell<f32>,
    crossfade: Cell<f32>,
    pub fx: Arc<FxParams>,
    pub vis: Arc<Vis>,
}

impl Engine {
    pub fn new(fx: &FxSettings) -> Result<Self, String> {
        let mut sink = rodio::DeviceSinkBuilder::open_default_sink().map_err(|e| format!("Cannot open audio device: {e}"))?;
        sink.log_on_drop(false);
        let player = Player::connect_new(sink.mixer());
        let engine = Self {
            sink,
            player: RefCell::new(player),
            old: RefCell::new(None),
            fade_in: Cell::new(None),
            volume: Cell::new(1.0),
            speed: Cell::new(1.0),
            crossfade: Cell::new(0.0),
            fx: Arc::new(FxParams::new(fx.clone())),
            vis: Arc::new(Vis::default()),
        };
        engine.set_fx(fx);
        Ok(engine)
    }

    /// Crossfade length in seconds (0 = off).
    pub fn set_crossfade(&self, secs: f32) {
        self.crossfade.set(secs.max(0.0));
    }

    /// Makes room for a new song: with crossfade on, the playing one keeps going
    /// in the background and fades out; otherwise it stops.
    pub fn handoff(&self) {
        let mut p = self.player.borrow_mut();
        if self.crossfade.get() > 0.05 && !p.empty() && !p.is_paused() {
            let new = Player::connect_new(self.sink.mixer());
            new.set_speed(self.speed.get());
            let old = std::mem::replace(&mut *p, new);
            *self.old.borrow_mut() = Some((old, Instant::now()));
        } else {
            p.clear();
        }
    }

    /// Replaces whatever is playing with `path` and starts playback.
    pub fn load(&self, path: &Path) -> Result<(), String> {
        let file = File::open(path).map_err(|e| format!("Cannot open file: {e}"))?;
        let decoder = Decoder::try_from(file).map_err(|e| format!("Unsupported format: {e}"))?;
        self.handoff();
        self.start(Fx::new(decoder, self.fx.clone(), self.vis.clone()));
        Ok(())
    }

    pub fn load_stream(&self, stream: PcmStream) {
        self.handoff();
        self.start(Fx::new(stream, self.fx.clone(), self.vis.clone()));
    }

    fn start<S: rodio::Source + Send + 'static>(&self, source: S) {
        let p = self.player.borrow();
        let fading = self.old.borrow().is_some();
        self.fade_in.set(fading.then(Instant::now));
        p.set_volume(if fading { 0.0 } else { self.volume.get() });
        if !fading {
            self.vis.clear();
        }
        p.append(source);
        p.play();
    }

    /// Advances crossfade volumes; call every frame.
    pub fn tick(&self) {
        let len = self.crossfade.get().max(0.05);
        let v = self.volume.get();
        let mut old = self.old.borrow_mut();
        if let Some((p, at)) = old.as_ref() {
            let t = at.elapsed().as_secs_f32() / len;
            if t >= 1.0 || p.empty() {
                *old = None;
            } else {
                p.set_volume(v * (1.0 - t) * (1.0 - t));
            }
        }
        if let Some(at) = self.fade_in.get() {
            let t = (at.elapsed().as_secs_f32() / len).min(1.0);
            self.player.borrow().set_volume(v * (1.0 - (1.0 - t) * (1.0 - t)));
            if t >= 1.0 {
                self.fade_in.set(None);
            }
        }
    }

    /// True while a crossfade is running.
    pub fn is_fading(&self) -> bool {
        self.old.borrow().is_some() || self.fade_in.get().is_some()
    }

    pub fn set_fx(&self, s: &FxSettings) {
        self.fx.set(s);
        self.speed.set(s.rate());
        self.player.borrow().set_speed(s.rate());
        if let Some((p, _)) = self.old.borrow().as_ref() {
            p.set_speed(s.rate());
        }
    }

    pub fn play(&self) {
        self.player.borrow().play();
    }

    /// Pausing also ends a crossfade, so the old song doesn't keep playing.
    pub fn pause(&self) {
        self.player.borrow().pause();
        *self.old.borrow_mut() = None;
        if self.fade_in.take().is_some() {
            self.player.borrow().set_volume(self.volume.get());
        }
    }

    pub fn is_paused(&self) -> bool {
        self.player.borrow().is_paused()
    }

    /// True when nothing is queued: the track ended or none was loaded.
    pub fn is_finished(&self) -> bool {
        self.player.borrow().empty()
    }

    pub fn position(&self) -> Duration {
        self.player.borrow().get_pos()
    }

    pub fn seek(&self, pos: Duration) -> Result<(), String> {
        self.player.borrow().try_seek(pos).map_err(|e| format!("Seek failed: {e}"))
    }

    pub fn set_volume(&self, volume: f32) {
        self.volume.set(volume);
        if self.fade_in.get().is_none() {
            self.player.borrow().set_volume(volume);
        }
    }
}
