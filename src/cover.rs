//! Album art: embedded picture, cover.jpg/folder.jpg next to the file, or the
//! thumbnail of a streamed song (downloaded in the background).

use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use lofty::prelude::*;

use crate::library::Track;

const SIZE: u32 = 320;
/// Longest side of the covers that fill the window, and how many of those stay loaded.
const BIG_SIZE: u32 = 1200;
const BIG_KEPT: usize = 4;
const SIDECAR_NAMES: &[&str] = &["cover", "folder", "front", "album"];

#[derive(Clone)]
pub struct Cover {
    pub texture: TextureHandle,
    /// Tiny blurred copy that is drawn large.
    pub blur: TextureHandle,
    /// Average color, used by the mesh gradient.
    pub tint: Color32,
    /// The cover's main color: bright for highlights, dark for backgrounds.
    pub vivid: Color32,
    pub deep: Color32,
}

/// A sharp cover for the big views.
struct Big {
    key: String,
    /// `None` while it loads or when there is no better picture.
    texture: Option<TextureHandle>,
    shown: Instant,
}

struct Decoded {
    image: ColorImage,
    small: ColorImage,
    tint: Color32,
    vivid: Color32,
    deep: Color32,
}

enum Slot {
    Ready(Option<Cover>),
    Loading,
}

/// Loads each cover once; a missing cover is cached too so it is not retried.
pub struct CoverCache {
    covers: HashMap<String, Slot>,
    tx: Sender<(String, Option<Decoded>)>,
    rx: Receiver<(String, Option<Decoded>)>,
    /// Most recently used last.
    big: Vec<Big>,
    big_tx: Sender<(String, Option<ColorImage>)>,
    big_rx: Receiver<(String, Option<ColorImage>)>,
}

impl Default for CoverCache {
    fn default() -> Self {
        let (tx, rx) = channel();
        let (big_tx, big_rx) = channel();
        Self { covers: HashMap::new(), tx, rx, big: Vec::new(), big_tx, big_rx }
    }
}

impl CoverCache {
    pub fn get(&mut self, ctx: &egui::Context, track: &Track) -> Option<Cover> {
        self.poll(ctx);
        let key = match &track.remote {
            Some(r) => r.thumb.clone()?,
            None => track.path.to_string_lossy().into_owned(),
        };
        if let Some(slot) = self.covers.get(&key) {
            return match slot {
                Slot::Ready(c) => c.clone(),
                Slot::Loading => None,
            };
        }
        if track.remote.is_some() {
            self.covers.insert(key.clone(), Slot::Loading);
            let tx = self.tx.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let decoded = crate::net::get_bytes(&key).ok().and_then(|b| decode(&b));
                let _ = tx.send((key, decoded));
                ctx.request_repaint();
            });
            return None;
        }
        let decoded = local_bytes(&track.path).and_then(|b| decode(&b));
        let cover = decoded.map(|d| upload(ctx, &key, d));
        self.covers.insert(key, Slot::Ready(cover.clone()));
        cover
    }

    /// The sharp cover and how far it has faded in (0..1), loaded in the background.
    /// Until then, and for songs without a bigger picture, the caller draws the normal one.
    pub fn big(&mut self, ctx: &egui::Context, track: &Track) -> Option<(TextureHandle, f32)> {
        while let Ok((key, image)) = self.big_rx.try_recv() {
            if let Some(b) = self.big.iter_mut().find(|b| b.key == key) {
                b.texture = image.map(|i| ctx.load_texture(format!("{key}#big"), i, TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR }));
                b.shown = Instant::now();
            }
        }
        let key = match &track.remote {
            Some(r) => r.thumb.clone()?,
            None => track.path.to_string_lossy().into_owned(),
        };
        if let Some(i) = self.big.iter().position(|b| b.key == key) {
            let b = self.big.remove(i);
            let fade = (b.shown.elapsed().as_secs_f32() / 0.25).min(1.0);
            let found = b.texture.clone().map(|t| (t, fade));
            self.big.push(b);
            if found.is_some() && fade < 1.0 {
                ctx.request_repaint();
            }
            return found;
        }
        if self.big.len() >= BIG_KEPT {
            self.big.remove(0);
        }
        self.big.push(Big { key: key.clone(), texture: None, shown: Instant::now() });
        let (tx, ctx, path) = (self.big_tx.clone(), ctx.clone(), track.remote.is_none().then(|| track.path.clone()));
        std::thread::spawn(move || {
            let image = match path {
                Some(p) => local_bytes(&p).and_then(|b| decode_big(&b)),
                None => big_urls(&key).iter().find_map(|u| crate::net::get_bytes(u).ok().and_then(|b| decode_big(&b))),
            };
            let _ = tx.send((key, image));
            ctx.request_repaint();
        });
        None
    }

    fn poll(&mut self, ctx: &egui::Context) {
        while let Ok((key, decoded)) = self.rx.try_recv() {
            let cover = decoded.map(|d| upload(ctx, &key, d));
            self.covers.insert(key, Slot::Ready(cover));
        }
    }
}

fn upload(ctx: &egui::Context, key: &str, d: Decoded) -> Cover {
    let blur = ctx.load_texture(format!("{key}#blur"), d.small, TextureOptions::LINEAR);
    let texture = ctx.load_texture(key, d.image, TextureOptions::LINEAR);
    Cover { texture, blur, tint: d.tint, vivid: d.vivid, deep: d.deep }
}

/// Bigger versions of a thumbnail address, best first.
fn big_urls(url: &str) -> Vec<String> {
    let mut v = Vec::new();
    if url.contains("googleusercontent.com") {
        if let Some(i) = url.rfind('=') {
            v.push(format!("{}=w1200-h1200-l90-rj", &url[..i]));
        }
    } else if let Some(base) = url.strip_suffix("/mqdefault.jpg").filter(|u| u.contains("ytimg.com")) {
        v.push(format!("{base}/maxresdefault.jpg"));
        v.push(format!("{base}/hq720.jpg"));
    } else if url.contains("dzcdn.net") {
        v.push(url.replace("250x250", "1000x1000").replace("500x500", "1000x1000"));
    }
    v.push(url.to_owned());
    v
}

/// Center-cropped square.
fn square(bytes: &[u8]) -> Option<image::DynamicImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let side = img.width().min(img.height());
    Some(img.crop_imm((img.width() - side) / 2, (img.height() - side) / 2, side, side))
}

fn decode_big(bytes: &[u8]) -> Option<ColorImage> {
    let img = square(bytes)?;
    // Not sharper than the normal cover: nothing gained.
    if img.width() <= SIZE {
        return None;
    }
    let img = if img.width() > BIG_SIZE { img.thumbnail(BIG_SIZE, BIG_SIZE) } else { img }.to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()))
}

fn decode(bytes: &[u8]) -> Option<Decoded> {
    let img = square(bytes)?.thumbnail(SIZE, SIZE).to_rgba8();

    let mut sum = [0u64; 3];
    // Colorful, bright pixels decide the main color; grey covers stay grey.
    let mut main = [0f32; 3];
    let mut weight = 0f32;
    for px in img.pixels() {
        let c = [px[0] as f32, px[1] as f32, px[2] as f32];
        let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        let w = ((hi - lo) / 255.0).powi(2) + 0.0005;
        for i in 0..3 {
            sum[i] += px[i] as u64;
            main[i] += c[i] * w;
        }
        weight += w;
    }
    let n = (img.width() * img.height()).max(1) as u64;
    let tint = Color32::from_rgb((sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8);
    let main = main.map(|v| v / weight.max(f32::EPSILON));
    let peak = main[0].max(main[1]).max(main[2]).max(1.0);
    let level = |to: f32| Color32::from_rgb((main[0] / peak * to) as u8, (main[1] / peak * to) as u8, (main[2] / peak * to) as u8);
    // White text must stay readable on it, so light colors such as yellow get darker.
    let luma = (main[0] * 0.30 + main[1] * 0.59 + main[2] * 0.11) / peak;
    let deep = level(118.0 - 50.0 * luma);

    let small = image::imageops::resize(&img, 48, 48, image::imageops::FilterType::Triangle);
    let small = image::imageops::blur(&small, 3.5);
    Some(Decoded {
        image: ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()),
        small: ColorImage::from_rgba_unmultiplied([48, 48], small.as_raw()),
        tint,
        vivid: level(255.0),
        deep,
    })
}

fn local_bytes(track: &Path) -> Option<Vec<u8>> {
    embedded(track).or_else(|| sidecar(track))
}

fn embedded(track: &Path) -> Option<Vec<u8>> {
    let tagged = lofty::read_from_path(track).ok()?;
    tagged
        .tags()
        .iter()
        .flat_map(|t| t.pictures())
        .next()
        .map(|p| p.data().to_vec())
}

fn sidecar(track: &Path) -> Option<Vec<u8>> {
    let dir = track.parent()?;
    for name in SIDECAR_NAMES {
        for ext in ["jpg", "jpeg", "png"] {
            if let Ok(bytes) = std::fs::read(dir.join(format!("{name}.{ext}"))) {
                return Some(bytes);
            }
        }
    }
    None
}
