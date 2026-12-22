//! App background: an animated mesh gradient from the cover's colors, or a picture.

use std::path::PathBuf;

use eframe::egui::{self, Color32, Mesh, Rect, Shape, TextureHandle, Ui, pos2};

use crate::app::SigilApp;

/// The custom background picture, loaded once.
#[derive(Default)]
pub struct BgImage {
    pub path: Option<PathBuf>,
    pub texture: Option<TextureHandle>,
}

/// Rotates the hue of `c` by `deg` degrees (cheap RGB rotation).
fn hue(c: Color32, deg: f32) -> Color32 {
    let (s, co) = deg.to_radians().sin_cos();
    let k: f32 = 1.0 / 3.0;
    let sq = k.sqrt();
    let m = [
        [co + (1.0 - co) * k, k * (1.0 - co) - sq * s, k * (1.0 - co) + sq * s],
        [k * (1.0 - co) + sq * s, co + k * (1.0 - co), k * (1.0 - co) - sq * s],
        [k * (1.0 - co) - sq * s, k * (1.0 - co) + sq * s, co + k * (1.0 - co)],
    ];
    let v = [c.r() as f32, c.g() as f32, c.b() as f32];
    let ch = |r: [f32; 3]| (r[0] * v[0] + r[1] * v[1] + r[2] * v[2]).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(ch(m[0]), ch(m[1]), ch(m[2]))
}

impl SigilApp {
    /// Paints the chosen background over the whole window. Returns true when one is shown.
    pub fn paint_background(&mut self, ui: &mut Ui, full: Rect) -> bool {
        let ctx = ui.ctx().clone();
        let mode = self.store.prefs.background;
        let dim = self.store.prefs.bg_dim.clamp(0.0, 0.95);
        let shown = match mode {
            1 => {
                let tint = self.current().and_then(|s| self.cover(&ctx, s)).map_or(Color32::from_rgb(0x4A, 0x3A, 0x8C), |c| c.tint);
                let t = if self.store.prefs.reduce_motion { 0.0 } else { ctx.input(|i| i.time) as f32 * 0.12 };
                mesh_gradient(ui, full, tint, t);
                if self.is_playing() && !self.store.prefs.reduce_motion {
                    ctx.request_repaint_after(std::time::Duration::from_millis(50));
                }
                true
            }
            2 => {
                let want = self.store.prefs.bg_image.clone();
                if self.bg.path != want {
                    self.bg.path = want.clone();
                    self.bg.texture = want.and_then(|p| load_texture(&ctx, &p));
                }
                match &self.bg.texture {
                    Some(tex) => {
                        // Cover-fit: crop the picture to the window's shape.
                        let [w, h] = tex.resolution().map(|v| v as f32);
                        let (fa, ia) = (full.width() / full.height(), w / h);
                        let uv = if ia > fa {
                            let f = fa / ia;
                            Rect::from_min_max(pos2((1.0 - f) / 2.0, 0.0), pos2((1.0 + f) / 2.0, 1.0))
                        } else {
                            let f = ia / fa;
                            Rect::from_min_max(pos2(0.0, (1.0 - f) / 2.0), pos2(1.0, (1.0 + f) / 2.0))
                        };
                        ui.painter().image(tex.id(), full, uv, Color32::WHITE);
                        true
                    }
                    None => false,
                }
            }
            _ => false,
        };
        if shown {
            ui.painter().rect_filled(full, 0, Color32::from_black_alpha((dim * 255.0) as u8));
        }
        crate::theme::GLASS.store(shown, std::sync::atomic::Ordering::Relaxed);
        shown
    }
}

fn load_texture(ctx: &egui::Context, path: &std::path::Path) -> Option<TextureHandle> {
    let img = image::open(path).ok()?;
    // Big enough for a 4K window, small enough to stay light on memory.
    let img = img.resize(2560, 1600, image::imageops::FilterType::Triangle).to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("sigil_bg", color, egui::TextureOptions::LINEAR))
}

/// Soft colored blobs drifting over a dark base, drawn as one vertex-colored grid.
fn mesh_gradient(ui: &Ui, rect: Rect, tint: Color32, t: f32) {
    let colors = [tint, hue(tint, 45.0), hue(tint, -50.0), hue(tint, 160.0)];
    let blobs: Vec<(f32, f32, Color32)> = colors
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let p = i as f32 * 1.7;
            let x = 0.5 + 0.38 * (t * (0.7 + i as f32 * 0.13) + p).sin();
            let y = 0.5 + 0.36 * (t * (0.5 + i as f32 * 0.17) + p * 1.3).cos();
            (x, y, *c)
        })
        .collect();
    let (nx, ny) = (28, 18);
    let mut mesh = Mesh::default();
    for j in 0..=ny {
        for i in 0..=nx {
            let (u, v) = (i as f32 / nx as f32, j as f32 / ny as f32);
            let (mut r, mut g, mut b, mut wsum) = (8.0f32, 8.0f32, 10.0f32, 0.25f32);
            for (bx, by, c) in &blobs {
                let d2 = (u - bx).powi(2) * 1.6 + (v - by).powi(2);
                let w = (-d2 * 7.0).exp();
                r += c.r() as f32 * w;
                g += c.g() as f32 * w;
                b += c.b() as f32 * w;
                wsum += w;
            }
            let k = 0.75 / wsum.max(0.75);
            let col = Color32::from_rgb((r * k).min(255.0) as u8, (g * k).min(255.0) as u8, (b * k).min(255.0) as u8);
            mesh.colored_vertex(pos2(rect.left() + u * rect.width(), rect.top() + v * rect.height()), col);
        }
    }
    let row = nx + 1;
    for j in 0..ny {
        for i in 0..nx {
            let a = (j * row + i) as u32;
            let b = a + 1;
            let c = a + row as u32;
            let d = c + 1;
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(b, d, c);
        }
    }
    ui.painter().add(Shape::mesh(mesh));
}
