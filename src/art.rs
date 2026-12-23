//! Pictures and gradients of the big-cover look: covers that dissolve into the background,
//! rounded cards with a shaded side, and the curved cover of the lyrics page.

use std::sync::OnceLock;

use eframe::egui::{self, Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, TextureHandle, TextureId, TextureOptions, epaint::RectShape, pos2, vec2};

/// Transparent to white, left to right and top to bottom, eased so no edge shows.
static RAMPS: OnceLock<[TextureHandle; 2]> = OnceLock::new();
/// The Sigil mark, white on transparent.
static MARK: OnceLock<TextureHandle> = OnceLock::new();

pub fn load(ctx: &egui::Context) {
    RAMPS.get_or_init(|| {
        const N: usize = 256;
        let px: Vec<Color32> = (0..N)
            .map(|i| {
                let t = i as f32 / (N - 1) as f32;
                Color32::from_white_alpha((t * t * (3.0 - 2.0 * t) * 255.0).round() as u8)
            })
            .collect();
        let make = |name: &str, size| ctx.load_texture(name, egui::ColorImage::new(size, px.clone()), TextureOptions::LINEAR);
        [make("ramp_x", [N, 1]), make("ramp_y", [1, N])]
    });
    MARK.get_or_init(|| crate::icons::load_png(ctx, "mark", include_bytes!("../assets/ui/mark.png")));
}

pub fn mark(p: &Painter, rect: Rect) {
    if let Some(m) = MARK.get() {
        p.image(m.id(), rect, FULL, Color32::WHITE);
    }
}

const FULL: Rect = Rect { min: Pos2 { x: 0.0, y: 0.0 }, max: Pos2 { x: 1.0, y: 1.0 } };

#[derive(Clone, Copy)]
pub enum Side {
    Left,
    Right,
    Bottom,
}

/// Shades a rounded card: `color` is full at `side` and gone after `reach` (0..1) of the way across.
pub fn shade(p: &Painter, rect: Rect, radius: impl Into<CornerRadius>, color: Color32, side: Side, reach: f32) {
    let Some([x, y]) = RAMPS.get() else { return };
    let r = 1.0 / reach.max(0.01);
    // Outside 0..1 the ramp's edge pixel repeats, so the rest stays clear.
    let (tex, uv) = match side {
        Side::Left => (x, Rect::from_min_max(pos2(1.0, 0.0), pos2(1.0 - r, 1.0))),
        Side::Right => (x, Rect::from_min_max(pos2(1.0 - r, 0.0), pos2(1.0, 1.0))),
        Side::Bottom => (y, Rect::from_min_max(pos2(0.0, 1.0 - r), pos2(1.0, 1.0))),
    };
    p.add(RectShape::filled(rect, radius, color).with_texture(tex.id(), uv));
}

/// The part of a square picture that fills `size` without stretching; `focus` 0..1 picks
/// which part stays when it is cropped (0 left/top, 1 right/bottom).
pub fn crop(size: egui::Vec2, focus: f32) -> Rect {
    if size.x >= size.y {
        let h = size.y / size.x;
        Rect::from_min_size(pos2(0.0, (1.0 - h) * focus), vec2(1.0, h))
    } else {
        let w = size.x / size.y;
        Rect::from_min_size(pos2((1.0 - w) * focus, 0.0), vec2(w, 1.0))
    }
}

/// A picture whose visibility is given by `alpha(u, v)` over the rect.
pub fn masked(p: &Painter, tex: TextureId, rect: Rect, uv: Rect, alpha: impl Fn(f32, f32) -> f32) {
    grid(p, tex, rect, uv, |u, v| Color32::from_white_alpha((alpha(u, v).clamp(0.0, 1.0) * 255.0) as u8));
}

/// Black over `rect`, as strong as `alpha(u, v)` says.
pub fn darken(p: &Painter, rect: Rect, alpha: impl Fn(f32, f32) -> f32) {
    let at = Rect::from_min_max(egui::epaint::WHITE_UV, egui::epaint::WHITE_UV);
    grid(p, TextureId::default(), rect, at, |u, v| Color32::from_black_alpha((alpha(u, v).clamp(0.0, 1.0) * 255.0) as u8));
}

/// Keeps text over the lower left of a hero picture readable; nothing is left at its bottom edge.
pub fn hero_shade(p: &Painter, rect: Rect) {
    darken(p, rect, |u, v| {
        let (side, low) = (0.58 * (1.0 - ease(0.0, 0.85, u)), 0.62 * ease(0.08, 0.55, v));
        (side + low - side * low) * (1.0 - ease(0.78, 1.0, v))
    });
}

/// Stands in for a large cover that a song does not have.
pub fn no_cover(p: &Painter, rect: Rect) {
    let side = rect.width().min(rect.height()) * 0.34;
    crate::icons::paint(p, Rect::from_center_size(rect.center(), vec2(side, side)), crate::icons::Icon::Note, Color32::from_white_alpha(20));
}

fn grid(p: &Painter, tex: TextureId, rect: Rect, uv: Rect, color: impl Fn(f32, f32) -> Color32) {
    let (nx, ny) = (24u32, 24u32);
    let mut mesh = Mesh::with_texture(tex);
    for j in 0..=ny {
        for i in 0..=nx {
            let (u, v) = (i as f32 / nx as f32, j as f32 / ny as f32);
            mesh.vertices.push(egui::epaint::Vertex {
                pos: rect.min + vec2(u * rect.width(), v * rect.height()),
                uv: uv.min + vec2(u * uv.width(), v * uv.height()),
                color: color(u, v),
            });
        }
    }
    let row = nx + 1;
    for j in 0..ny {
        for i in 0..nx {
            let a = j * row + i;
            mesh.add_triangle(a, a + 1, a + row);
            mesh.add_triangle(a + 1, a + row + 1, a + row);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// 0 below `a`, 1 above `b`, eased in between. Works in both directions.
pub fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Diagonal gradient from the top left to the bottom right corner.
pub fn diagonal(p: &Painter, rect: Rect, from: Color32, to: Color32) {
    let mid = from.lerp_to_gamma(to, 0.45);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), from);
    mesh.colored_vertex(rect.right_top(), mid);
    mesh.colored_vertex(rect.left_bottom(), mid);
    mesh.colored_vertex(rect.right_bottom(), to);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    p.add(Shape::mesh(mesh));
}

/// Point on the curved right edge of the lyrics page's cover, `t` 0..1 from top to bottom.
pub fn curve(rect: Rect, t: f32) -> Pos2 {
    // The design's bezier on a 780 x 860 cover.
    let k = [(690.0, 0.0), (790.0, 270.0), (760.0, 610.0), (590.0, 860.0)];
    let s = 1.0 - t;
    let w = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
    let (mut x, mut y) = (0.0, 0.0);
    for (w, (kx, ky)) in w.iter().zip(k) {
        x += w * kx;
        y += w * ky;
    }
    rect.min + vec2(x / 780.0 * rect.width(), y / 860.0 * rect.height())
}

/// The cover cut along `curve`.
pub fn curved(p: &Painter, tex: TextureId, rect: Rect, uv: Rect, tint: Color32) {
    const N: u32 = 64;
    let mut mesh = Mesh::with_texture(tex);
    let mut push = |pos: Pos2| {
        let f = (pos - rect.min) / rect.size();
        mesh.vertices.push(egui::epaint::Vertex { pos, uv: uv.min + vec2(f.x * uv.width(), f.y * uv.height()), color: tint });
    };
    for i in 0..=N {
        let e = curve(rect, i as f32 / N as f32);
        push(pos2(rect.left(), e.y));
        push(e);
    }
    for i in 0..N {
        let a = i * 2;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
    p.add(Shape::mesh(mesh));
}
