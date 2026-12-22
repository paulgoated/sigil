//! Vector icons painted with egui shapes, so they look the same on every system
//! (the default font renders media symbols as colored emoji).

use std::f32::consts::{PI, TAU};

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

#[derive(Clone, Copy)]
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
    Home,
    Note,
    Heart,
    HeartFilled,
    Plus,
    Check,
    Back,
    Forward,
    More,
    Person,
    Settings,
    Sliders,
    Queue,
    Mic,
    Sidebar,
    Pin,
    Sort,
    LibraryBox,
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

/// Paints `icon` centered in `rect` (drawn on a 24×24 grid scaled to the rect).
pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height()) / 24.0;
    let o = rect.center() - vec2(12.0 * s, 12.0 * s);
    let at = |x: f32, y: f32| o + vec2(x * s, y * s);
    let stroke = Stroke::new(2.0 * s, color);
    let thin = Stroke::new(1.6 * s, color);
    let tri = |pts: [Pos2; 3]| Shape::convex_polygon(pts.to_vec(), color, Stroke::NONE);

    match icon {
        Icon::Play => {
            p.add(Shape::convex_polygon(
                vec![at(7.0, 4.5), at(20.0, 12.0), at(7.0, 19.5)],
                color,
                Stroke::new(1.5 * s, color),
            ));
        }
        Icon::Pause => {
            let r = (1.2 * s) as u8;
            p.rect_filled(Rect::from_min_max(at(6.0, 4.0), at(10.0, 20.0)), r, color);
            p.rect_filled(Rect::from_min_max(at(14.0, 4.0), at(18.0, 20.0)), r, color);
        }
        Icon::Previous => {
            p.add(tri([at(12.0, 6.0), at(12.0, 18.0), at(3.0, 12.0)]));
            p.add(tri([at(21.0, 6.0), at(21.0, 18.0), at(12.0, 12.0)]));
        }
        Icon::Next => {
            p.add(tri([at(3.0, 6.0), at(3.0, 18.0), at(12.0, 12.0)]));
            p.add(tri([at(12.0, 6.0), at(12.0, 18.0), at(21.0, 12.0)]));
        }
        Icon::Shuffle => {
            p.add(Shape::line(vec![at(3.0, 7.0), at(7.0, 7.0), at(15.0, 17.0), at(19.5, 17.0)], thin));
            p.add(Shape::line(vec![at(3.0, 17.0), at(7.0, 17.0), at(9.5, 13.8)], thin));
            p.add(Shape::line(vec![at(12.5, 10.2), at(15.0, 7.0), at(19.5, 7.0)], thin));
            p.add(tri([at(18.0, 4.0), at(22.0, 7.0), at(18.0, 10.0)]));
            p.add(tri([at(18.0, 14.0), at(22.0, 17.0), at(18.0, 20.0)]));
        }
        Icon::Repeat | Icon::RepeatOne => {
            // Circular arrow, open at the top right, with an arrow head.
            let c = at(12.0, 12.0);
            let r = 7.5 * s;
            let pts: Vec<Pos2> = (0..=40)
                .map(|i| {
                    let a = -PI / 2.0 + 0.5 + (TAU - 1.1) * i as f32 / 40.0;
                    c + vec2(a.cos(), a.sin()) * r
                })
                .collect();
            p.add(Shape::line(pts, thin));
            p.add(tri([at(12.5, 1.5), at(12.5, 7.5), at(16.5, 4.5)]));
            if matches!(icon, Icon::RepeatOne) {
                p.circle_filled(at(12.0, 23.0), 1.4 * s, color);
            }
        }
        Icon::Volume | Icon::VolumeMuted => {
            p.add(Shape::convex_polygon(
                vec![at(3.0, 9.0), at(7.0, 9.0), at(12.0, 4.5), at(12.0, 19.5), at(7.0, 15.0), at(3.0, 15.0)],
                color,
                Stroke::NONE,
            ));
            if matches!(icon, Icon::Volume) {
                arc(p, at(12.0, 12.0), 4.0 * s, -0.9, 0.9, thin);
                arc(p, at(12.0, 12.0), 7.5 * s, -0.9, 0.9, thin);
            } else {
                p.line_segment([at(15.0, 9.0), at(21.0, 15.0)], thin);
                p.line_segment([at(21.0, 9.0), at(15.0, 15.0)], thin);
            }
        }
        Icon::Search => {
            p.circle_stroke(at(10.5, 10.5), 6.0 * s, stroke);
            p.line_segment([at(15.0, 15.0), at(20.5, 20.5)], stroke);
        }
        Icon::Home => {
            p.add(Shape::convex_polygon(
                vec![at(12.0, 3.5), at(21.0, 11.0), at(19.0, 11.0), at(19.0, 20.0), at(5.0, 20.0), at(5.0, 11.0), at(3.0, 11.0)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Note => {
            p.circle_filled(at(9.0, 17.0), 3.6 * s, color);
            p.rect_filled(Rect::from_min_max(at(11.0, 4.0), at(12.8, 17.0)), 0, color);
            p.add(Shape::line(vec![at(12.0, 4.5), at(15.5, 5.5), at(17.5, 8.5), at(17.0, 11.0)], stroke));
        }
        Icon::Heart | Icon::HeartFilled => {
            let c = at(12.0, 12.5);
            let pts: Vec<Pos2> = (0..48)
                .map(|i| {
                    let t = i as f32 / 48.0 * TAU;
                    let x = 16.0 * t.sin().powi(3);
                    let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
                    c + vec2(x, -y) * (0.52 * s)
                })
                .collect();
            if matches!(icon, Icon::HeartFilled) {
                fill_star(p, c, &pts, color);
            } else {
                p.add(Shape::closed_line(pts, thin));
            }
        }
        Icon::Plus => {
            p.line_segment([at(12.0, 5.0), at(12.0, 19.0)], stroke);
            p.line_segment([at(5.0, 12.0), at(19.0, 12.0)], stroke);
        }
        Icon::Check => {
            p.add(Shape::line(vec![at(5.5, 12.5), at(10.0, 17.0), at(18.5, 7.5)], stroke));
        }
        Icon::Back => {
            p.add(tri([at(15.0, 6.0), at(15.0, 18.0), at(8.0, 12.0)]));
        }
        Icon::Forward => {
            p.add(tri([at(9.0, 6.0), at(9.0, 18.0), at(16.0, 12.0)]));
        }
        Icon::More => {
            for x in [6.0, 12.0, 18.0] {
                p.circle_filled(at(x, 12.0), 1.6 * s, color);
            }
        }
        Icon::Person => {
            p.circle_filled(at(12.0, 8.5), 4.2 * s, color);
            p.add(Shape::convex_polygon(
                (0..=16)
                    .map(|i| {
                        let a = PI + PI * i as f32 / 16.0;
                        at(12.0, 21.0) + vec2(a.cos() * 8.0, a.sin() * 7.0) * s
                    })
                    .collect(),
                color,
                Stroke::NONE,
            ));
        }
        Icon::Settings => {
            let c = at(12.0, 12.0);
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                let (d, n) = (vec2(a.cos(), a.sin()), vec2(-a.sin(), a.cos()));
                p.add(Shape::convex_polygon(
                    vec![c + d * 6.0 * s - n * 1.8 * s, c + d * 10.0 * s - n * 1.6 * s, c + d * 10.0 * s + n * 1.6 * s, c + d * 6.0 * s + n * 1.8 * s],
                    color,
                    Stroke::NONE,
                ));
            }
            p.circle_filled(c, 7.2 * s, color);
            p.circle_filled(c, 3.0 * s, Color32::BLACK);
        }
        Icon::Sliders => {
            for (y, x) in [(6.0, 15.0), (12.0, 8.0), (18.0, 13.0)] {
                p.line_segment([at(3.0, y), at(21.0, y)], thin);
                p.circle_filled(at(x, y), 2.4 * s, color);
            }
        }
        Icon::Queue => {
            p.line_segment([at(3.0, 6.0), at(18.0, 6.0)], thin);
            p.line_segment([at(3.0, 11.0), at(13.0, 11.0)], thin);
            p.line_segment([at(3.0, 16.0), at(10.0, 16.0)], thin);
            p.add(tri([at(15.0, 12.5), at(15.0, 19.5), at(21.0, 16.0)]));
        }
        Icon::Mic => {
            p.rect_filled(Rect::from_min_max(at(9.0, 3.0), at(15.0, 14.0)), (3.0 * s) as u8, color);
            arc(p, at(12.0, 10.0), 6.5 * s, 0.15, PI - 0.15, thin);
            p.line_segment([at(12.0, 16.5), at(12.0, 21.0)], thin);
        }
        Icon::Sidebar => {
            let st = Stroke::new(1.6 * s, color);
            p.rect_stroke(Rect::from_min_max(at(3.5, 5.0), at(20.5, 19.0)), (2.0 * s) as u8, st, eframe::egui::StrokeKind::Middle);
            p.rect_filled(Rect::from_min_max(at(13.0, 5.0), at(20.5, 19.0)), 0, color);
        }
        Icon::Pin => {
            p.add(Shape::convex_polygon(vec![at(8.0, 3.0), at(16.0, 3.0), at(15.0, 10.0), at(18.0, 14.0), at(6.0, 14.0), at(9.0, 10.0)], color, Stroke::NONE));
            p.line_segment([at(12.0, 14.0), at(12.0, 21.0)], thin);
        }
        Icon::Sort => {
            p.line_segment([at(4.0, 7.0), at(14.0, 7.0)], thin);
            p.line_segment([at(4.0, 12.0), at(11.0, 12.0)], thin);
            p.line_segment([at(4.0, 17.0), at(8.0, 17.0)], thin);
            p.line_segment([at(18.0, 5.0), at(18.0, 19.0)], thin);
            p.add(tri([at(15.0, 16.0), at(21.0, 16.0), at(18.0, 20.0)]));
        }
        Icon::LibraryBox => {
            let r = (3.0 * s) as u8;
            p.rect_filled(Rect::from_min_max(at(3.0, 3.0), at(21.0, 21.0)), r, color);
            p.rect_filled(Rect::from_min_max(at(6.0, 6.0), at(9.0, 18.0)), 1, Color32::BLACK);
            p.add(Shape::convex_polygon(vec![at(12.0, 7.0), at(18.0, 12.0), at(12.0, 17.0)], Color32::BLACK, Stroke::NONE));
        }
        Icon::Disk => {
            p.circle_filled(at(12.0, 12.0), 9.0 * s, color);
            p.circle_filled(at(12.0, 12.0), 2.5 * s, Color32::BLACK);
        }
        Icon::Minimize => {
            p.line_segment([at(6.0, 12.0), at(18.0, 12.0)], Stroke::new(1.2 * s, color));
        }
        Icon::Maximize => {
            p.rect_stroke(Rect::from_min_max(at(6.5, 6.5), at(17.5, 17.5)), 1, Stroke::new(1.2 * s, color), eframe::egui::StrokeKind::Middle);
        }
        Icon::Restore => {
            let st = Stroke::new(1.2 * s, color);
            p.rect_stroke(Rect::from_min_max(at(6.5, 9.0), at(15.0, 17.5)), 1, st, eframe::egui::StrokeKind::Middle);
            p.add(Shape::line(vec![at(9.0, 9.0), at(9.0, 6.5), at(17.5, 6.5), at(17.5, 15.0), at(15.0, 15.0)], st));
        }
        Icon::Close => {
            let st = Stroke::new(1.2 * s, color);
            p.line_segment([at(6.5, 6.5), at(17.5, 17.5)], st);
            p.line_segment([at(17.5, 6.5), at(6.5, 17.5)], st);
        }
        Icon::Clock => {
            p.circle_stroke(at(12.0, 12.0), 8.5 * s, thin);
            p.line_segment([at(12.0, 7.5), at(12.0, 12.0)], thin);
            p.line_segment([at(12.0, 12.0), at(15.0, 14.0)], thin);
        }
        Icon::Moon => {
            // Crescent: outer arc, then the inner arc back.
            let c = at(12.0, 12.0);
            let mut pts: Vec<Pos2> = (0..=20).map(|i| {
                let a = 0.9 + (TAU - 1.8) * i as f32 / 20.0;
                c + vec2(a.cos(), a.sin()) * 8.5 * s
            }).collect();
            let c2 = at(16.5, 9.5);
            pts.extend((0..=14).rev().map(|i| {
                let a = 1.75 + 2.35 * i as f32 / 14.0;
                c2 + vec2(a.cos(), a.sin()) * 7.0 * s
            }));
            p.add(Shape::closed_line(pts, thin));
        }
        Icon::Reset => {
            arc(p, at(12.0, 12.0), 7.5 * s, -PI * 0.45, PI * 1.35, thin);
            let tip = at(12.0, 12.0) + vec2((-PI * 0.45).cos(), (-PI * 0.45).sin()) * 7.5 * s;
            p.add(tri([tip + vec2(-3.5, -2.5) * s, tip + vec2(2.5, -3.0) * s, tip + vec2(0.5, 2.5) * s]));
        }
        Icon::Sparkle => {
            let c = at(12.0, 12.0);
            let pts: Vec<Pos2> = (0..8).map(|i| {
                let a = -PI / 2.0 + i as f32 * TAU / 8.0;
                let r = if i % 2 == 0 { 9.0 } else { 2.6 } * s;
                c + vec2(a.cos(), a.sin()) * r
            }).collect();
            fill_star(p, c, &pts, color);
        }
        Icon::Gauge => {
            arc(p, at(12.0, 14.0), 8.5 * s, PI * 0.85, PI * 2.15, thin);
            p.line_segment([at(12.0, 14.0), at(16.0, 9.0)], thin);
            p.circle_filled(at(12.0, 14.0), 1.6 * s, color);
        }
        Icon::Download => {
            p.line_segment([at(12.0, 3.5), at(12.0, 14.5)], thin);
            p.line_segment([at(7.5, 10.0), at(12.0, 14.5)], thin);
            p.line_segment([at(16.5, 10.0), at(12.0, 14.5)], thin);
            p.line_segment([at(4.5, 15.0), at(4.5, 19.5)], thin);
            p.line_segment([at(4.5, 19.5), at(19.5, 19.5)], thin);
            p.line_segment([at(19.5, 19.5), at(19.5, 15.0)], thin);
        }
        Icon::Expand => {
            for (cx, cy, dx, dy) in [(4.0, 4.0, 1.0, 1.0), (20.0, 4.0, -1.0, 1.0), (4.0, 20.0, 1.0, -1.0), (20.0, 20.0, -1.0, -1.0)] {
                p.line_segment([at(cx, cy), at(cx + 5.0 * dx, cy)], thin);
                p.line_segment([at(cx, cy), at(cx, cy + 5.0 * dy)], thin);
            }
        }
        Icon::Wave => {
            for (x, h) in [(4.0, 3.0), (8.0, 7.0), (12.0, 10.0), (16.0, 6.0), (20.0, 3.5)] {
                p.line_segment([at(x, 12.0 - h), at(x, 12.0 + h)], thin);
            }
        }
    }
}

/// Fills a shape that every edge can "see" from `center` (true for the heart).
fn fill_star(p: &Painter, center: Pos2, pts: &[Pos2], color: Color32) {
    let mut mesh = eframe::egui::Mesh::default();
    mesh.colored_vertex(center, color);
    for &pt in pts {
        mesh.colored_vertex(pt, color);
    }
    let n = pts.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(Shape::mesh(mesh));
}

fn arc(p: &Painter, center: Pos2, r: f32, from: f32, to: f32, stroke: Stroke) {
    let pts = (0..=16)
        .map(|i| {
            let a = from + (to - from) * i as f32 / 16.0;
            center + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    p.add(Shape::line(pts, stroke));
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
