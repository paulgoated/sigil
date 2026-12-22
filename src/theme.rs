//! Colors, fonts and text helpers matching Riff's dark Material 3 look.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Galley, Stroke,
    text::{LayoutJob, TextWrapping},
};

// Tokens from Riff's styles.css.
pub const BG: Color32 = Color32::from_rgb(0x12, 0x12, 0x14);
pub const PRIMARY: Color32 = Color32::from_rgb(0x52, 0x47, 0xD1);
pub const ON_SURFACE: Color32 = Color32::from_rgb(0xE6, 0xE6, 0xE8);
pub const ERROR: Color32 = Color32::from_rgb(0xF2, 0xB8, 0xB5);

/// Accent choices in Settings > Appearance (Riff purple first).
pub const ACCENTS: &[(&str, Color32)] = &[
    ("Riff", Color32::from_rgb(0x7C, 0x6C, 0xF2)),
    ("Green", Color32::from_rgb(0x1E, 0xD7, 0x60)),
    ("Blue", Color32::from_rgb(0x3D, 0x8B, 0xFF)),
    ("Pink", Color32::from_rgb(0xFF, 0x5C, 0xA8)),
    ("Orange", Color32::from_rgb(0xFF, 0x8A, 0x3D)),
    ("Red", Color32::from_rgb(0xF0, 0x4A, 0x4A)),
    ("Teal", Color32::from_rgb(0x2D, 0xD4, 0xBF)),
    ("White", Color32::from_rgb(0xF2, 0xF2, 0xF2)),
];

static ACCENT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub fn set_accent(i: usize) {
    ACCENT.store(i.min(ACCENTS.len() - 1), std::sync::atomic::Ordering::Relaxed);
}

/// Colors of the active custom theme, packed as 0xFFRRGGBB; 0 = not set.
static CUSTOM: [std::sync::atomic::AtomicU32; 3] = [const { std::sync::atomic::AtomicU32::new(0) }; 3];

/// Sets (or clears) the custom theme: accent, window background and panel surface.
pub fn set_custom(colors: Option<[[u8; 3]; 3]>) {
    for (i, slot) in CUSTOM.iter().enumerate() {
        let v = colors.map_or(0, |c| 0xFF00_0000 | (c[i][0] as u32) << 16 | (c[i][1] as u32) << 8 | c[i][2] as u32);
        slot.store(v, std::sync::atomic::Ordering::Relaxed);
    }
}

fn custom(i: usize) -> Option<Color32> {
    let v = CUSTOM[i].load(std::sync::atomic::Ordering::Relaxed);
    (v != 0).then(|| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// Window background of the custom theme.
pub fn base() -> Option<Color32> {
    custom(1)
}

/// Panel color: the custom theme's surface, lifted by `lift`, or `default`.
pub fn surface(default: Color32, lift: u8) -> Color32 {
    custom(2).map_or(default, |c| Color32::from_rgb(c.r().saturating_add(lift), c.g().saturating_add(lift), c.b().saturating_add(lift)))
}

pub fn accent() -> Color32 {
    if let Some(c) = custom(0) {
        return c;
    }
    ACCENTS[ACCENT.load(std::sync::atomic::Ordering::Relaxed).min(ACCENTS.len() - 1)].1
}

pub fn white(alpha: f32) -> Color32 {
    Color32::from_white_alpha((alpha * 255.0) as u8)
}

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// Single-line text cut with "…" at `max_width`.
pub fn line(ui: &egui::Ui, text: &str, font: FontId, color: Color32, max_width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = TextWrapping {
        max_width: max_width.max(1.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.painter().layout_job(job)
}

pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);

    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = Color32::from_rgb(0x1E, 0x1F, 0x22);
    v.extreme_bg_color = Color32::TRANSPARENT;
    v.override_text_color = Some(ON_SURFACE);
    v.selection.bg_fill = PRIMARY;
    v.selection.stroke = Stroke::new(1.0, ON_SURFACE);
    v.text_cursor.stroke = Stroke::new(1.5, ON_SURFACE);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(10);
        w.bg_stroke = Stroke::NONE;
    }
    ctx.set_visuals(v);
}

/// Riff uses Google Sans; Segoe UI is the closest font every Windows install has.
/// Missing files fall back to egui's built-in font.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let defaults = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();

    let dir = std::path::Path::new(r"C:\Windows\Fonts");
    let mut family = |name: &str, file: &str, family: FontFamily| {
        let mut list = Vec::new();
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
            list.push(name.to_owned());
        }
        list.extend(defaults.iter().cloned());
        fonts.families.insert(family, list);
    };
    family("segoe", "segoeui.ttf", FontFamily::Proportional);
    family("segoe-semibold", "seguisb.ttf", FontFamily::Name("semibold".into()));
    family("segoe-bold", "segoeuib.ttf", FontFamily::Name("bold".into()));

    // Symbols and Chinese, Japanese and Korean text: eframe's system font
    // provider loads a Windows font on demand when a character is missing.

    ctx.set_fonts(fonts);
}

/// Set while a custom background or mesh gradient is shown: panels turn see-through.
pub static GLASS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `c`, made translucent while a background is shown.
pub fn glass(c: Color32) -> Color32 {
    if GLASS.load(std::sync::atomic::Ordering::Relaxed) {
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 178)
    } else {
        c
    }
}
