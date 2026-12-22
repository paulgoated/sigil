//! Small painted widgets shared by the panels.

use std::time::Duration;

use eframe::egui::{self, Color32, CursorIcon, Id, Mesh, Painter, Rect, Response, Sense, Shape, Ui, pos2, vec2};

use crate::cover::Cover;
use crate::icons::{self, Icon};
use crate::theme::white;

pub const DIM: Color32 = Color32::from_rgb(0xA7, 0xA7, 0xAA);

/// Icon-only button. `active` draws it white with a dot under it.
pub fn icon_button(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug, icon: Icon, scale: f32, active: bool, enabled: bool) -> Response {
    let resp = ui.interact(rect, Id::unique(id), if enabled { Sense::click() } else { Sense::hover() });
    let color = if !enabled {
        white(0.25)
    } else if active || resp.hovered() {
        Color32::WHITE
    } else {
        DIM
    };
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), rect.size() * scale), icon, color);
    // Toggle buttons (shuffle, repeat, panels) show a dot when on; hearts do not.
    let toggle = matches!(icon, Icon::Shuffle | Icon::Repeat | Icon::RepeatOne | Icon::Queue | Icon::Sidebar | Icon::Mic | Icon::Sliders | Icon::Settings);
    if active && enabled && toggle {
        ui.painter().circle_filled(pos2(rect.center().x, rect.bottom() + 1.0), 2.0, Color32::WHITE);
    }
    if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
}

/// Rounded clickable area with a hover fill.
pub fn area_button(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug, radius: u8, fill: Color32, hover: Color32) -> Response {
    let resp = ui.interact(rect, Id::unique(id), Sense::click());
    ui.painter().rect_filled(rect, radius, if resp.hovered() { hover } else { fill });
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Thin bar slider. Returns the response and the new 0..1 value while pressed.
pub fn thin_slider(ui: &mut Ui, bar: Rect, id: &str, value: f32, enabled: bool) -> (Response, Option<f32>) {
    let hit = bar.expand2(vec2(6.0, 9.0));
    let resp = ui.interact(hit, Id::unique(("slider", id)), if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let mut new = None;
    if enabled && (resp.dragged() || resp.is_pointer_button_down_on() || resp.clicked()) {
        if let Some(pos) = resp.interact_pointer_pos() {
            new = Some(((pos.x - bar.left()) / bar.width()).clamp(0.0, 1.0));
        }
    }
    let v = new.unwrap_or(value).clamp(0.0, 1.0);
    let hot = enabled && (resp.hovered() || resp.dragged());
    let p = ui.painter();
    let r = (bar.height() / 2.0) as u8;
    p.rect_filled(bar, r, white(0.22));
    let fill = Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * v, bar.bottom()));
    p.rect_filled(fill, r, if enabled { Color32::WHITE } else { white(0.3) });
    if hot {
        p.circle_filled(pos2(fill.right(), bar.center().y), 6.0, Color32::WHITE);
    }
    (resp, new)
}

pub fn paint_cover(ui: &Ui, rect: Rect, cover: Option<&Cover>, radius: u8) {
    match cover {
        Some(c) => {
            egui::Image::new(&c.texture).corner_radius(radius).paint_at(ui, rect);
        }
        None => placeholder(ui.painter(), rect, radius),
    }
}

/// Blurred cover for carousel neighbors.
pub fn paint_cover_blurred(ui: &Ui, rect: Rect, cover: Option<&Cover>, radius: u8) {
    match cover {
        Some(c) => {
            egui::Image::new(&c.blur).corner_radius(radius).paint_at(ui, rect);
        }
        None => placeholder(ui.painter(), rect, radius),
    }
}

fn placeholder(p: &Painter, rect: Rect, radius: u8) {
    p.rect_filled(rect, radius, Color32::from_rgb(0x28, 0x28, 0x2B));
    icons::paint(p, Rect::from_center_size(rect.center(), rect.size() * 0.4), Icon::Note, Color32::from_rgb(0x70, 0x70, 0x74));
}

/// Liked-songs tile: grey square with a white heart, like Riff.
pub fn liked_tile(p: &Painter, rect: Rect, radius: u8) {
    p.rect_filled(rect, radius, Color32::from_rgb(0x3A, 0x3A, 0x3D));
    icons::paint(p, Rect::from_center_size(rect.center(), rect.size() * 0.55), Icon::HeartFilled, Color32::WHITE);
}

/// Wave whose height swells with `level` (0..1) from the music.
pub fn wave_amp(p: &Painter, rect: Rect, color: Color32, seed: f32, level: f32) {
    let n = 64;
    let mut mesh = Mesh::default();
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let x = rect.left() + rect.width() * t;
        let h = (0.45 + level * 0.35)
            + (0.30 + level * 0.2) * (t * 7.0 + seed).sin()
            + 0.18 * (t * 13.0 + seed * 2.3).sin()
            + 0.07 * (t * 29.0 + seed * 0.7).sin();
        let y = rect.bottom() - rect.height() * h.clamp(0.05, 1.0);
        mesh.colored_vertex(pos2(x, y), color);
        mesh.colored_vertex(pos2(x, rect.bottom()), color);
    }
    for i in 0..n as u32 {
        let a = i * 2;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
    p.add(Shape::mesh(mesh));
}

/// Small colored mark for the song's source: red play (YouTube Music), orange cloud (SoundCloud).
pub fn source_badge(p: &Painter, rect: Rect, source: crate::library::Source) {
    match source {
        crate::library::Source::YouTube => {
            p.circle_filled(rect.center(), rect.width() / 2.0, Color32::from_rgb(0xFF, 0x2D, 0x2D));
            icons::paint(p, rect.shrink(rect.width() * 0.28), Icon::Play, Color32::WHITE);
        }
        crate::library::Source::SoundCloud => {
            let c = Color32::from_rgb(0xFF, 0x77, 0x00);
            let r = rect.width();
            p.circle_filled(pos2(rect.left() + r * 0.35, rect.center().y + r * 0.08), r * 0.25, c);
            p.circle_filled(pos2(rect.left() + r * 0.62, rect.center().y - r * 0.02), r * 0.33, c);
            p.rect_filled(Rect::from_min_max(pos2(rect.left() + r * 0.1, rect.center().y + r * 0.05), pos2(rect.right() - r * 0.05, rect.center().y + r * 0.33)), 2, c);
        }
    }
}

/// Spinning arc for "loading".
pub fn spinner(p: &Painter, center: egui::Pos2, radius: f32, color: Color32, time: f64) {
    let start = (time * 6.0) as f32;
    let pts: Vec<egui::Pos2> = (0..=20)
        .map(|i| {
            let a = start + i as f32 / 20.0 * 4.4;
            pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    p.add(Shape::line(pts, egui::Stroke::new(2.5, color)));
}

/// Spectrum bars rising from the bottom of `rect`.
pub fn bars(p: &Painter, rect: Rect, spectrum: &[f32], color: Color32) {
    if spectrum.is_empty() {
        return;
    }
    let n = spectrum.len() as f32;
    let w = rect.width() / n;
    for (i, v) in spectrum.iter().enumerate() {
        let h = (rect.height() * v).max(2.0);
        let x = rect.left() + i as f32 * w;
        p.rect_filled(Rect::from_min_max(pos2(x + w * 0.18, rect.bottom() - h), pos2(x + w * 0.82, rect.bottom())), 2, color);
    }
}

pub fn fmt_time(secs: f32) -> String {
    let s = secs.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

pub fn fmt_total(d: Duration) -> String {
    let m = d.as_secs() / 60;
    if m >= 60 { format!("{} hr {} min", m / 60, m % 60) } else { format!("{} min", m.max(1)) }
}

pub fn display_or<'a>(s: &'a str, fallback: &'a str) -> &'a str {
    if s.trim().is_empty() { fallback } else { s }
}

/// On/off switch like Riff's `effect-switch-btn`. Returns true when clicked.
pub fn switch(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug, on: bool) -> bool {
    let resp = ui.interact(rect, Id::unique(("switch", id)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let t = ui.ctx().animate_bool_with_time(resp.id, on, 0.15);
    let r = (rect.height() / 2.0) as u8;
    let track = egui::lerp(egui::Rgba::from(white(0.18))..=egui::Rgba::from(Color32::WHITE), t);
    ui.painter().rect_filled(rect, r, Color32::from(track));
    let knob_r = rect.height() / 2.0 - 3.0;
    let x = egui::lerp(rect.left() + 3.0 + knob_r..=rect.right() - 3.0 - knob_r, t);
    let knob = if on { Color32::BLACK } else { Color32::from_rgb(0xD0, 0xD0, 0xD2) };
    ui.painter().circle_filled(pos2(x, rect.center().y), knob_r, knob);
    resp.clicked()
}

/// Horizontal range slider with a round thumb; `value` is 0..1.
pub fn range(ui: &mut Ui, bar: Rect, id: impl std::hash::Hash + std::fmt::Debug, value: f32) -> (Response, Option<f32>) {
    let hit = bar.expand2(vec2(8.0, 10.0));
    let resp = ui.interact(hit, Id::unique(("range", id)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
    let mut new = None;
    if resp.dragged() || resp.is_pointer_button_down_on() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            new = Some(((pos.x - bar.left()) / bar.width()).clamp(0.0, 1.0));
        }
    }
    let v = new.unwrap_or(value).clamp(0.0, 1.0);
    let p = ui.painter();
    let r = (bar.height() / 2.0) as u8;
    p.rect_filled(bar, r, white(0.16));
    let fill = Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * v, bar.bottom()));
    p.rect_filled(fill, r, white(0.85));
    let knob = if resp.hovered() || resp.dragged() { 7.5 } else { 6.5 };
    p.circle_filled(pos2(fill.right(), bar.center().y), knob, Color32::WHITE);
    (resp, new)
}

/// Pill-shaped text button; `on` draws it filled.
pub fn pill(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug, label: &str, font: egui::FontId, on: bool) -> Response {
    let (fill, hover, text) = if on {
        (Color32::from_rgb(0xE6, 0xE6, 0xE8), Color32::WHITE, Color32::BLACK)
    } else {
        (white(0.07), white(0.13), Color32::WHITE)
    };
    let r = (rect.height() / 2.0).min(255.0) as u8;
    let resp = area_button(ui, rect, id, r, fill, hover);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, font, text);
    resp
}

/// Colors of the Daily Mix tiles, one per mix.
pub const MIX_COLORS: [Color32; 6] = [
    Color32::from_rgb(0xE9, 0x1E, 0x63),
    Color32::from_rgb(0x1E, 0xB9, 0x54),
    Color32::from_rgb(0x50, 0x9B, 0xF5),
    Color32::from_rgb(0xF5, 0x9B, 0x23),
    Color32::from_rgb(0xAF, 0x5C, 0xF5),
    Color32::from_rgb(0x1C, 0xC8, 0xC8),
];

/// Daily Mix cover: the first song's art with a colored band and the mix name.
pub fn mix_tile(ui: &Ui, rect: Rect, cover: Option<&Cover>, index: usize, name: &str, radius: u8) {
    paint_cover(ui, rect, cover, radius);
    let color = MIX_COLORS[index % MIX_COLORS.len()];
    let p = ui.painter();
    let band_h = (rect.height() * 0.24).max(14.0);
    let band = Rect::from_min_max(pos2(rect.left(), rect.bottom() - band_h), rect.max);
    p.rect_filled(band, egui::CornerRadius { nw: 0, ne: 0, sw: radius, se: radius }, color);
    let edge = Rect::from_min_max(rect.min, pos2(rect.left() + (rect.width() * 0.035).max(3.0), band.top()));
    p.rect_filled(edge, egui::CornerRadius { nw: radius, ne: 0, sw: 0, se: 0 }, color);
    if rect.width() >= 60.0 {
        let size = (band_h * 0.5).clamp(9.0, 22.0);
        p.text(pos2(band.left() + band_h * 0.35, band.center().y), egui::Align2::LEFT_CENTER, name, crate::theme::bold(size), Color32::WHITE);
    }
}

/// Dark rounded frame for dropdown menus, like Riff's.
pub fn menu_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgb(0x1C, 0x1C, 0x1E))
        .corner_radius(10)
        .inner_margin(6)
        .stroke(egui::Stroke::new(1.0, crate::theme::white(0.06)))
        .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(140) })
}

/// One menu row: icon and label; returns true when clicked (the menu closes).
pub fn menu_item(ui: &mut Ui, icon: crate::icons::Icon, label: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(214.0, 40.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_filled(r, 7, crate::theme::white(0.07));
    }
    let ic = Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), vec2(16.0, 16.0));
    crate::icons::paint(ui.painter(), ic, icon, crate::theme::white(0.85));
    ui.painter().text(pos2(r.left() + 40.0, r.center().y), egui::Align2::LEFT_CENTER, label, crate::theme::semibold(15.5), Color32::WHITE);
    if resp.clicked() {
        ui.close();
    }
    resp.clicked()
}
