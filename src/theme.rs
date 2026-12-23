//! Colors, fonts and text helpers.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Galley, Rect, Stroke,
    epaint::text::VariationCoords,
    text::{LayoutJob, TextFormat, TextWrapping},
};

pub const TEXT: Color32 = Color32::from_rgb(0xF6, 0xF4, 0xF8);
/// Text on the light pills.
pub const INK: Color32 = Color32::from_rgb(0x0B, 0x0A, 0x0D);
pub const SOFT: Color32 = Color32::from_rgb(0xC9, 0xC6, 0xCF);
pub const CARD: Color32 = Color32::from_rgb(0x17, 0x16, 0x1A);
/// Slider tracks and chips that are off.
pub const TRACK: Color32 = Color32::from_rgb(0x2B, 0x29, 0x30);
pub const BG: Color32 = Color32::from_rgb(0x12, 0x12, 0x14);
pub const ON_SURFACE: Color32 = Color32::from_rgb(0xE2, 0xDF, 0xE6);
pub const ERROR: Color32 = Color32::from_rgb(0xF2, 0xB8, 0xB5);

/// Accent choices in Settings > Appearance (violet first).
pub const ACCENTS: &[(&str, Color32)] = &[
    ("Violet", Color32::from_rgb(0x7C, 0x6C, 0xF2)),
    ("Green", Color32::from_rgb(0x1E, 0xD7, 0x60)),
    ("Blue", Color32::from_rgb(0x3D, 0x8B, 0xFF)),
    ("Pink", Color32::from_rgb(0xFF, 0x5C, 0xA8)),
    ("Orange", Color32::from_rgb(0xFF, 0x8A, 0x3D)),
    ("Red", Color32::from_rgb(0xF0, 0x4A, 0x4A)),
    ("Teal", Color32::from_rgb(0x2D, 0xD4, 0xBF)),
    ("White", Color32::from_rgb(0xF2, 0xF2, 0xF2)),
    // Replaced by the color of the song that is playing.
    ("From the cover", Color32::from_rgb(0xE6, 0xE6, 0xE8)),
];

/// The accent that follows the cover.
pub const FROM_COVER: usize = ACCENTS.len() - 1;
static COVER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Tells the "From the cover" accent which color the playing song has.
pub fn set_cover(c: Option<Color32>) {
    let v = c.map_or(0, |c| 0xFF00_0000 | (c.r() as u32) << 16 | (c.g() as u32) << 8 | c.b() as u32);
    COVER.store(v, std::sync::atomic::Ordering::Relaxed);
}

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
    let i = ACCENT.load(std::sync::atomic::Ordering::Relaxed).min(ACCENTS.len() - 1);
    let v = COVER.load(std::sync::atomic::Ordering::Relaxed);
    if i == FROM_COVER && v != 0 {
        return Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    }
    ACCENTS[i].1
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

/// Text format with the tight letter spacing of the design; big titles are set tighter.
pub fn format(font: FontId, color: Color32) -> TextFormat {
    let em = if font.size >= 40.0 { -0.055 } else if font.size >= 22.0 { -0.045 } else { -0.02 };
    TextFormat { extra_letter_spacing: em * font.size, font_id: font, color, ..Default::default() }
}

/// Like `Painter::text`, with the design's letter spacing.
pub fn text(p: &egui::Painter, pos: egui::Pos2, align: egui::Align2, text: impl ToString, font: FontId, color: Color32) -> Rect {
    let g = p.layout_job(LayoutJob::single_section(text.to_string(), format(font, color)));
    let r = align.anchor_size(pos, g.size());
    p.galley(r.min, g, color);
    r
}

/// Single-line text cut with "…" at `max_width`.
pub fn line(ui: &egui::Ui, text: &str, font: FontId, color: Color32, max_width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(text.to_owned(), format(font, color));
    job.wrap = TextWrapping {
        max_width: max_width.max(1.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.painter().layout_job(job)
}

/// One line as big as `max_width` allows, from `max` down to `min` points, then cut with "…".
pub fn fit(ui: &egui::Ui, text: &str, weight: fn(f32) -> FontId, max: f32, min: f32, color: Color32, max_width: f32) -> Arc<Galley> {
    let full = line(ui, text, weight(max), color, f32::INFINITY);
    let size = if full.size().x > max_width { (max * max_width / full.size().x * 0.985).floor().max(min) } else { max };
    line(ui, text, weight(size), color, max_width)
}

/// `c` with an opacity of 0..1.
pub fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a * 255.0) as u8)
}

/// Dark or white, whichever reads better on `c`.
pub fn ink_on(c: Color32) -> Color32 {
    let luma = c.r() as f32 * 0.30 + c.g() as f32 * 0.59 + c.b() as f32 * 0.11;
    if luma > 130.0 { INK } else { TEXT }
}

/// Fill of the cards.
pub fn card() -> Color32 {
    glass(surface(CARD, 0))
}

pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    crate::icons::load(ctx);
    crate::art::load(ctx);

    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = Color32::from_rgb(0x1F, 0x1D, 0x23);
    v.extreme_bg_color = Color32::TRANSPARENT;
    v.override_text_color = Some(ON_SURFACE);
    v.selection.bg_fill = white(0.22);
    v.selection.stroke = Stroke::new(1.0, ON_SURFACE);
    v.text_cursor.stroke = Stroke::new(1.5, ON_SURFACE);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(14);
        w.bg_stroke = Stroke::NONE;
    }
    ctx.set_visuals(v);
}

/// Inter in three weights from one variable file; characters it lacks fall back to egui's
/// font and then to a Windows font that eframe loads on demand.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let defaults = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let weights = [
        ("inter", 550.0, FontFamily::Proportional),
        ("inter-semibold", 600.0, FontFamily::Name("semibold".into())),
        ("inter-bold", 700.0, FontFamily::Name("bold".into())),
    ];
    for (name, weight, family) in weights {
        let mut data = FontData::from_static(include_bytes!("../assets/ui/Inter.ttf"));
        data.tweak.coords = VariationCoords::new([(b"wght", weight)]);
        fonts.font_data.insert(name.to_owned(), Arc::new(data));
        fonts.families.insert(family, std::iter::once(name.to_owned()).chain(defaults.iter().cloned()).collect());
    }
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
