//! Album art: embedded picture, cover.jpg/folder.jpg next to the file, or the
//! thumbnail of a streamed song (downloaded in the background).

use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use lofty::prelude::*;

use crate::library::Track;

const SIZE: u32 = 320;
const SIDECAR_NAMES: &[&str] = &["cover", "folder", "front", "album"];

#[derive(Clone)]
pub struct Cover {
    pub texture: TextureHandle,
    /// Tiny copy drawn large with linear filtering: a cheap blur for carousel neighbors.
    pub blur: TextureHandle,
    /// Average color, used to tint the background like Riff does.
    pub tint: Color32,
}

struct Decoded {
    image: ColorImage,
    small: ColorImage,
    tint: Color32,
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
}

impl Default for CoverCache {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self { covers: HashMap::new(), tx, rx }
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
    Cover { texture, blur, tint: d.tint }
}

fn decode(bytes: &[u8]) -> Option<Decoded> {
    let img = image::load_from_memory(bytes).ok()?;

    // Center-crop to a square, then shrink.
    let side = img.width().min(img.height());
    let img = img
        .crop_imm((img.width() - side) / 2, (img.height() - side) / 2, side, side)
        .thumbnail(SIZE, SIZE)
        .to_rgba8();

    let (mut r, mut g, mut b) = (0u64, 0u64, 0u64);
    for px in img.pixels() {
        r += px[0] as u64;
        g += px[1] as u64;
        b += px[2] as u64;
    }
    let n = (img.width() * img.height()).max(1) as u64;
    let tint = Color32::from_rgb((r / n) as u8, (g / n) as u8, (b / n) as u8);

    let small = image::imageops::resize(&img, 12, 12, image::imageops::FilterType::Triangle);
    Some(Decoded {
        image: ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()),
        small: ColorImage::from_rgba_unmultiplied([12, 12], small.as_raw()),
        tint,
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
