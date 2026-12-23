//! Small painted widgets shared by the panels.

use std::time::Duration;

use eframe::egui::{self, Color32, CursorIcon, Id, Mesh, Painter, Rect, Response, Sense, Shape, Ui, pos2, vec2};

use crate::cover::Cover;
use crate::icons::{self, Icon};
use crate::theme::{self, INK, TEXT, white};

pub const DIM: Color32 = Color32::from_rgb(0xA5, 0xA2, 0xAB);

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
    let toggle = matches!(icon, Icon::Shuffle | Icon::Repeat | Icon::RepeatOne | Icon::Queue | Icon::Lyrics);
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

/// Thick rounded bar that is dragged or clicked. Returns the response and the new 0..1
/// value while pressed.
pub fn slider(ui: &mut Ui, bar: Rect, id: impl std::hash::Hash + std::fmt::Debug, value: f32, enabled: bool) -> (Response, Option<f32>) {
    let hit = bar.expand2(vec2(4.0, (22.0 - bar.height() / 2.0).clamp(4.0, 12.0)));
    let resp = ui.interact(hit, Id::unique(("slider", id)), if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let mut new = None;
    if enabled && (resp.dragged() || resp.is_pointer_button_down_on() || resp.clicked()) {
        if let Some(pos) = resp.interact_pointer_pos() {
            new = Some(((pos.x - bar.left()) / bar.width()).clamp(0.0, 1.0));
        }
    }
    let hot = enabled && (resp.hovered() || resp.dragged());
    let fill = if !enabled { white(0.3) } else if hot { Color32::WHITE } else { TEXT };
    level(ui.painter(), bar, new.unwrap_or(value), white(if hot { 0.26 } else { 0.2 }), fill);
    (if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }, new)
}

/// The bar of `slider`: the filled part keeps the round left end at any length.
pub fn level(p: &Painter, bar: Rect, value: f32, track: Color32, fill: Color32) {
    let r = (bar.height() / 2.0) as u8;
    p.rect_filled(bar, r, track);
    let end = bar.left() + bar.width() * value.clamp(0.0, 1.0);
    if end > bar.left() + 0.5 {
        let full = Rect::from_min_max(bar.min, pos2(end.max(bar.left() + bar.height()), bar.bottom()));
        p.with_clip_rect(p.clip_rect().intersect(Rect::from_min_max(bar.min, pos2(end, bar.bottom())))).rect_filled(full, r, fill);
    }
}

/// Round button; `fill` is its color at rest.
pub fn round_button(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug, icon: Icon, size: f32, fill: Color32, ink: Color32) -> Response {
    let resp = ui.interact(rect, Id::unique(id), Sense::click());
    let r = rect.width() / 2.0;
    let light = fill.r() > 200 && fill.a() > 200;
    ui.painter().circle_filled(rect.center(), r, if resp.hovered() && light { Color32::WHITE } else { fill });
    if resp.hovered() && !light {
        ui.painter().circle_filled(rect.center(), r, white(0.10));
    }
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(size, size)), icon, ink);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// The round play button, or a spinner while a song loads.
pub fn play_button(ui: &mut Ui, rect: Rect, id: &str, playing: bool, loading: bool, enabled: bool) -> Response {
    let resp = ui.interact(rect, Id::unique(id), if enabled { Sense::click() } else { Sense::hover() });
    let fill = if !enabled { white(0.35) } else if resp.hovered() { Color32::WHITE } else { TEXT };
    ui.painter().circle_filled(rect.center(), rect.width() / 2.0, fill);
    if loading {
        let t = ui.input(|i| i.time);
        spinner(ui.painter(), rect.center(), rect.width() * 0.26, INK, t);
    } else {
        let icon = if playing { Icon::Pause } else { Icon::Play };
        icons::paint(ui.painter(), Rect::from_center_size(rect.center(), rect.size() * 0.5), icon, INK);
    }
    if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
}

/// Width of a `big_pill` with this label.
pub fn big_pill_width(ui: &Ui, icon: Option<Icon>, label: &str) -> f32 {
    theme::line(ui, label, theme::semibold(17.0), TEXT, 400.0).size().x + 48.0 + if icon.is_some() { 31.0 } else { 0.0 }
}

/// Large button of the page headers; `main` is the light one.
pub fn big_pill(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug, icon: Option<Icon>, label: &str, main: bool, enabled: bool) -> Response {
    let resp = ui.interact(rect, Id::unique(id), if enabled { Sense::click() } else { Sense::hover() });
    let on = resp.hovered() && enabled;
    let (fill, ink) = match (main, enabled) {
        (true, true) => (if on { Color32::WHITE } else { TEXT }, INK),
        (true, false) => (white(0.35), INK),
        (false, _) => (white(if on { 0.24 } else { 0.15 }), if enabled { TEXT } else { DIM }),
    };
    let p = ui.painter();
    p.rect_filled(rect, (rect.height() / 2.0) as u8, fill);
    let g = theme::line(ui, label, theme::semibold(17.0), ink, rect.width() - 20.0);
    let w = g.size().x + if icon.is_some() { 31.0 } else { 0.0 };
    let mut x = rect.center().x - w / 2.0;
    if let Some(icon) = icon {
        icons::paint(p, Rect::from_center_size(pos2(x + 11.0, rect.center().y), vec2(22.0, 22.0)), icon, ink);
        x += 31.0;
    }
    p.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, ink);
    if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
}

/// One switch with pills as wide as `rect` allows. Returns the option that was clicked.
pub fn segments(ui: &mut Ui, rect: Rect, id: &str, options: &[&str], selected: usize, track: Color32) -> Option<usize> {
    let r = (rect.height() / 2.0) as u8;
    ui.painter().rect_filled(rect, r, track);
    let w = rect.width() / options.len() as f32;
    let mut picked = None;
    for (i, name) in options.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(rect.left() + i as f32 * w, rect.top()), vec2(w, rect.height()));
        let resp = ui.interact(cell, Id::unique((id, i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let on = i == selected;
        if on {
            ui.painter().rect_filled(cell, r, TEXT);
        } else if resp.hovered() {
            ui.painter().rect_filled(cell, r, white(0.08));
        }
        let c = if on { INK } else { TEXT };
        let g = theme::fit(ui, name, theme::semibold, 14.5, 10.0, c, w - 8.0);
        ui.painter().galley(cell.center() - g.size() / 2.0, g, c);
        if resp.clicked() && !on {
            picked = Some(i);
        }
    }
    picked
}

pub fn paint_cover(ui: &Ui, rect: Rect, cover: Option<&Cover>, radius: u8) {
    match cover {
        Some(c) => {
            egui::Image::new(&c.texture).corner_radius(radius).paint_at(ui, rect);
        }
        None => placeholder(ui.painter(), rect, radius),
    }
}

fn placeholder(p: &Painter, rect: Rect, radius: u8) {
    p.rect_filled(rect, radius, theme::TRACK);
    icons::paint(p, Rect::from_center_size(rect.center(), rect.size() * 0.4), Icon::Note, Color32::from_rgb(0x70, 0x70, 0x74));
}

/// Light tile with a dark heart for Liked songs.
pub fn liked_tile(p: &Painter, rect: Rect, radius: u8) {
    p.rect_filled(rect, radius, Color32::from_rgb(0xF0, 0xEE, 0xF3));
    icons::paint(p, Rect::from_center_size(rect.center(), rect.size() * 0.5), Icon::HeartFilled, theme::CARD);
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
        // Fades out towards the ends.
        let c = color.gamma_multiply((t.min(1.0 - t) * 6.0).min(1.0));
        mesh.colored_vertex(pos2(x, y), c);
        mesh.colored_vertex(pos2(x, rect.bottom()), c);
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

/// On/off switch. Returns true when clicked.
pub fn switch(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug, on: bool) -> bool {
    let resp = ui.interact(rect, Id::unique(("switch", id)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let t = ui.ctx().animate_bool_with_time(resp.id, on, 0.15);
    let r = (rect.height() / 2.0) as u8;
    let track = egui::lerp(egui::Rgba::from(Color32::from_rgb(0x4A, 0x48, 0x50))..=egui::Rgba::from(Color32::from_rgb(0xF0, 0xEE, 0xF3)), t);
    ui.painter().rect_filled(rect, r, Color32::from(track));
    let knob_r = rect.height() / 2.0 - 4.0;
    let x = egui::lerp(rect.left() + 4.0 + knob_r..=rect.right() - 4.0 - knob_r, t);
    let knob = if on { theme::CARD } else { Color32::from_rgb(0xD5, 0xD2, 0xDA) };
    ui.painter().circle_filled(pos2(x, rect.center().y), knob_r, knob);
    resp.clicked()
}

/// Pill-shaped text button; `on` draws it filled.
pub fn pill(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug, label: &str, font: egui::FontId, on: bool) -> Response {
    let (fill, hover, text) = if on {
        (TEXT, Color32::WHITE, INK)
    } else {
        (theme::TRACK, Color32::from_rgb(0x3A, 0x37, 0x41), TEXT)
    };
    let r = (rect.height() / 2.0).min(255.0) as u8;
    let resp = area_button(ui, rect, id, r, fill, hover);
    theme::text(ui.painter(), rect.center(), egui::Align2::CENTER_CENTER, label, font, text);
    resp
}

/// Dark rounded frame for dropdown menus.
pub fn menu_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgb(0x1F, 0x1D, 0x23))
        .corner_radius(20)
        .inner_margin(8)
        .stroke(egui::Stroke::new(1.0, theme::white(0.06)))
        .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(140) })
}

/// One menu row: icon and label; returns true when clicked (the menu closes).
pub fn menu_item(ui: &mut Ui, icon: crate::icons::Icon, label: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(214.0, 40.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_filled(r, 14, theme::white(0.08));
    }
    let ic = Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), vec2(19.0, 19.0));
    crate::icons::paint(ui.painter(), ic, icon, theme::white(0.85));
    theme::text(ui.painter(), pos2(r.left() + 40.0, r.center().y), egui::Align2::LEFT_CENTER, label, theme::semibold(15.5), Color32::WHITE);
    if resp.clicked() {
        ui.close();
    }
    resp.clicked()
}
