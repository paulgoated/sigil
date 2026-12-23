//! Icons from one white sheet (`assets/ui/icons.png`, drawn by `icons.py`), tinted when painted.

use std::sync::OnceLock;

use eframe::egui::{self, Color32, Painter, Rect, TextureFilter, TextureHandle, TextureOptions, pos2, vec2};

/// Same order as in `icons.py`, also for those that no page uses now.
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Play,
    Pause,
    Previous,
    Next,
    Shuffle,
    Repeat,
    RepeatOne,
    Volume,
    VolumeMuted,
    Search,
    SearchFilled,
    Home,
    HomeFilled,
    Note,
    Heart,
    HeartFilled,
    Plus,
    Check,
    Back,
    Forward,
    Down,
    More,
    Settings,
    Sliders,
    Queue,
    Lyrics,
    MiniPlayer,
    Pin,
    Sort,
    Library,
    Folder,
    Disk,
    Minimize,
    Maximize,
    Restore,
    Close,
    Clock,
    Moon,
    Reset,
    Sparkle,
    Gauge,
    Wave,
    Expand,
    Download,
}

const PER_ROW: usize = 12;
const ROWS: usize = 4;

static SHEET: OnceLock<TextureHandle> = OnceLock::new();

/// Decodes a bundled PNG into a texture that stays smooth when drawn small.
pub fn load_png(ctx: &egui::Context, name: &str, bytes: &[u8]) -> TextureHandle {
    let img = image::load_from_memory(bytes).map(|i| i.to_rgba8()).unwrap_or_else(|_| image::RgbaImage::new(1, 1));
    let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    ctx.load_texture(name, color, TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR })
}

pub fn load(ctx: &egui::Context) {
    SHEET.get_or_init(|| load_png(ctx, "icons", include_bytes!("../assets/ui/icons.png")));
}

/// Paints `icon` centered in `rect` (a 24×24 grid scaled to the rect).
pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let Some(sheet) = SHEET.get() else { return };
    // Each cell holds the 24 units plus a tenth of that as margin on every side.
    let size = rect.width().min(rect.height()) * 1.2;
    let i = icon as usize;
    let cell = vec2(1.0 / PER_ROW as f32, 1.0 / ROWS as f32);
    let uv = Rect::from_min_size(pos2((i % PER_ROW) as f32 * cell.x, (i / PER_ROW) as f32 * cell.y), cell);
    p.image(sheet.id(), Rect::from_center_size(rect.center(), vec2(size, size)), uv, color);
}

/// Three equalizer bars for the row that is playing; `t` animates them.
pub fn playing_bars(p: &Painter, rect: Rect, color: Color32, t: Option<f64>) {
    let w = rect.width() / 5.0;
    for i in 0..3 {
        let h = match t {
            Some(t) => 0.35 + 0.65 * (((t * 6.0 + i as f64 * 1.7).sin() * 0.5 + 0.5) as f32),
            None => [0.5, 0.85, 0.65][i],
        };
        let x = rect.left() + i as f32 * 2.0 * w;
        let bar = Rect::from_min_max(pos2(x, rect.bottom() - rect.height() * h), pos2(x + w, rect.bottom()));
        p.rect_filled(bar, 1, color);
    }
}
