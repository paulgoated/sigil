//! Lyrics page, dialogs and toasts.

use eframe::egui::{self, Align2, Color32, Id, Rect, RichText, Sense, Ui, UiBuilder, pos2, vec2};

use crate::app::{Action, LyricsState, Modal, SigilApp};
use crate::art;
use crate::icons::{self, Icon};
use crate::theme::{self, TEXT, white};
use crate::ui_player::SOFT_ON_COLOR;
use crate::ui_settings::tools_button;
use crate::widgets::{self, DIM};

impl SigilApp {
    /// The cover with a curved edge that is also the progress bar; the current line as a poster.
    pub fn lyrics_page(&mut self, ui: &mut Ui, full: Rect) {
        let ctx = ui.ctx().clone();
        self.color_backdrop(ui, full);
        let k = full.width() / 1360.0;
        let pic = Rect::from_min_size(full.min, vec2(780.0 * k, full.height()));
        let song = self.current();
        if let Some(s) = song {
            let uv = art::crop(pic.size(), 0.4);
            match self.cover(&ctx, s) {
                Some(c) => art::curved(ui.painter(), c.texture.id(), pic, uv, Color32::WHITE),
                None => art::no_cover(ui.painter(), pic),
            }
            if let Some((tex, fade)) = self.big_cover(&ctx, s) {
                art::curved(ui.painter(), tex.id(), pic, uv, Color32::from_white_alpha((fade * 255.0) as u8));
            }
        }
        if let Some(t) = self.current_track().cloned() {
            // The song's name stays readable on light covers.
            let foot = Rect::from_min_max(pos2(pic.left(), pic.bottom() - 220.0), pos2(pic.left() + 592.0 * k, pic.bottom()));
            art::darken(ui.painter(), foot, |u, v| 0.55 * (1.0 - art::ease(0.35, 1.0, u)) * art::ease(0.0, 0.8, v));
            if self.store.visualizer {
                let vis = Rect::from_min_max(pos2(full.left() + 32.0, full.bottom() - 190.0), pos2(full.left() + 540.0 * k, full.bottom() - 108.0));
                widgets::bars(ui.painter(), vis, &self.spectrum.clone(), white(0.4));
            }
            let g = theme::line(ui, &t.title, theme::bold(32.0), TEXT, 540.0 * k);
            ui.painter().galley(pos2(full.left() + 32.0, full.bottom() - 92.0), g, TEXT);
            let g = theme::line(ui, widgets::display_or(&t.artist, "Unknown artist"), theme::semibold(17.0), SOFT_ON_COLOR, 540.0 * k);
            ui.painter().galley(pos2(full.left() + 32.0, full.bottom() - 53.0), g, SOFT_ON_COLOR);
        }
        let (pos, dur) = self.curve_seek(ui, pic);

        let col = Rect::from_min_max(pos2(full.left() + 826.0 * k, full.top() + 84.0), pos2(full.right() - 32.0, full.bottom() - 164.0));
        self.poster(ui, col);

        // Translate, Line / Word / Letter, karaoke.
        let y = full.bottom() - 146.0;
        let on = self.store.prefs.lyrics_translate;
        let tr = Rect::from_min_size(pos2(col.left(), y), vec2(106.0, 46.0));
        let resp = widgets::area_button(ui, tr, "lyr_tr", 23, if on { TEXT } else { white(0.12) }, if on { Color32::WHITE } else { white(0.2) });
        theme::text(ui.painter(), tr.center(), Align2::CENTER_CENTER, "Translate", theme::semibold(15.0), if on { theme::INK } else { TEXT });
        if resp.clicked() {
            self.store.prefs.lyrics_translate = !on;
            self.actions.push(Action::Save);
        }
        let seg = Rect::from_min_size(pos2(tr.right() + 8.0, y), vec2((col.width() - 106.0 - 62.0).min(222.0), 46.0));
        let mode = self.store.prefs.lyrics_mode as usize;
        if let Some(i) = widgets::segments(ui, seg, "lyr_mode", &crate::app::LYRIC_MODES, mode, white(0.12)) {
            self.store.prefs.lyrics_mode = i as u8;
            self.actions.push(Action::Save);
        }
        let k_btn = Rect::from_min_size(pos2(seg.right() + 8.0, y), vec2(46.0, 46.0));
        if widgets::round_button(ui, k_btn, "lyr_karaoke", Icon::Expand, 20.0, white(0.12), TEXT).on_hover_text("Fullscreen karaoke").clicked() {
            self.actions.push(Action::ToggleKaraoke);
        }

        // Transport.
        let slot = |i: f32| Rect::from_min_size(pos2(col.left() + i * 62.0, full.bottom() - 82.0), vec2(54.0, 54.0));
        if let Some(s) = song {
            ui.painter().circle_filled(slot(0.0).center(), 27.0, white(0.14));
            self.heart_button(ui, slot(0.0), "lyr_like", s);
        }
        if widgets::round_button(ui, slot(1.0), "lyr_prev", Icon::Previous, 28.0, white(0.14), TEXT).clicked() {
            self.actions.push(Action::Previous);
        }
        if widgets::play_button(ui, slot(2.0), "lyr_play", self.is_playing(), self.is_loading(), song.is_some()).clicked() {
            self.actions.push(Action::TogglePlay);
        }
        if widgets::round_button(ui, slot(3.0), "lyr_next", Icon::Next, 28.0, white(0.14), TEXT).clicked() {
            self.actions.push(Action::Next);
        }
        let time = format!("{} / {}", widgets::fmt_time(pos), widgets::fmt_time(dur));
        theme::text(ui.painter(), pos2(slot(3.0).right() + 14.0, slot(3.0).center().y), Align2::LEFT_CENTER, time, theme::semibold(14.0), SOFT_ON_COLOR);
        self.leave_button(ui, full);
        if self.is_playing() {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
    }

    /// Progress along the cover's curved edge; pressing the curve seeks. Returns position and length.
    fn curve_seek(&mut self, ui: &mut Ui, pic: Rect) -> (f32, f32) {
        let dur = self.current_track().and_then(|t| t.duration).map_or(0.0, |d| d.as_secs_f32());
        let at = self.seek_drag.unwrap_or(self.position()).min(dur);
        let frac = if dur > 0.0 { at / dur } else { 0.0 };
        const N: usize = 96;
        let points: Vec<egui::Pos2> = (0..=N).map(|i| art::curve(pic, i as f32 / N as f32)).collect();
        let near = |p: egui::Pos2| points.iter().enumerate().map(|(i, c)| (c.distance(p), i)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((f32::MAX, 0));

        let band = Rect::from_min_max(pos2(points[N].x - 24.0, pic.top()), pos2(pic.right() + 20.0, pic.bottom()));
        // Only presses close to the curve count; the rest of the band belongs to the cover.
        let mut hot = self.seek_drag.is_some();
        if dur > 0.0 {
            let mut resp = ui.interact(band, Id::unique("curve_seek"), Sense::click_and_drag());
            hot |= resp.hover_pos().is_some_and(|p| near(p).0 < 22.0);
            if hot {
                resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            }
            let started = ui.input(|i| i.pointer.press_origin()).is_some_and(|p| near(p).0 < 22.0);
            let clicked = resp.clicked() && resp.interact_pointer_pos().is_some_and(|p| near(p).0 < 22.0);
            if clicked || (started && (resp.is_pointer_button_down_on() || resp.dragged())) {
                if let Some(p) = resp.interact_pointer_pos() {
                    self.seek_drag = Some(near(p).1 as f32 / N as f32 * dur);
                }
            }
            if clicked || (resp.drag_stopped() && self.seek_drag.is_some()) {
                self.actions.push(Action::Seek(self.seek_drag.unwrap_or(at)));
            }
        }
        let p = ui.painter();
        p.add(egui::Shape::line(points.clone(), egui::Stroke::new(4.0, white(0.26))));
        let full = (frac * N as f32).floor() as usize;
        let mut done = points[..=full.min(N)].to_vec();
        let end = art::curve(pic, frac);
        done.push(end);
        p.add(egui::Shape::line(done, egui::Stroke::new(if hot { 9.0 } else { 7.0 }, TEXT)));
        p.circle_filled(end, if hot { 8.0 } else { 3.5 }, TEXT);
        (at, dur)
    }

    /// The current line in large words of mixed sizes, with the lines around it.
    fn poster(&mut self, ui: &mut Ui, col: Rect) {
        let lines = match (&self.lyrics, self.current()) {
            (Some((k, LyricsState::Ready(l))), Some(s)) if *k == self.songs[s].path && !l.instrumental && !l.synced.is_empty() => l.synced.clone(),
            _ => Vec::new(),
        };
        if lines.is_empty() || !self.store.prefs.lyrics_autoscroll {
            // Unsynced lyrics, messages, and free scrolling use the plain list.
            self.lyrics_view(ui, col.expand2(vec2(40.0, 0.0)), 0.95, "page");
            return;
        }
        let pos = self.position();
        let cur = lines.iter().rposition(|(t, _)| *t <= pos);
        let small = |text: &str, color: Color32, size: f32| {
            let mut job = egui::text::LayoutJob::single_section(if text.is_empty() { "\u{266A}".into() } else { text.to_owned() }, theme::format(theme::semibold(size), color));
            job.wrap.max_width = col.width();
            job.wrap.max_rows = 2;
            ui.painter().layout_job(job)
        };
        let faded = white(0.62);
        let before = cur.and_then(|i| i.checked_sub(1)).map(|i| (i, small(&lines[i].1, faded, 24.0)));
        let next = lines.get(cur.map_or(0, |i| i + 1)).map(|l| (cur.map_or(0, |i| i + 1), small(&l.1, faded, 24.0)));
        let tr = cur.and_then(|i| self.translated(i)).map(|t| small(t, TEXT, 26.0));

        let used = before.as_ref().map_or(0.0, |g| g.1.size().y + 12.0) + next.as_ref().map_or(0.0, |g| g.1.size().y + 18.0) + tr.as_ref().map_or(0.0, |g| g.size().y + 14.0);
        let text = cur.map_or("\u{266A}", |i| if lines[i].1.is_empty() { "\u{266A}" } else { lines[i].1.as_str() });
        let words = poster_layout(ui, text, col.width(), (col.height() - used).max(80.0));
        // A new line rises into place.
        let age = cur.map_or(1.0, |i| pos - lines[i].0);
        let show = if self.store.prefs.reduce_motion { 1.0 } else { art::ease(-0.05, 0.3, age) };

        let mut y = col.top() + ((col.height() - used - words.height) * 0.3).max(0.0);
        let seek = |ui: &mut Ui, actions: &mut Vec<Action>, r: Rect, i: usize| {
            if ui.interact(r, Id::unique(("poster", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                actions.push(Action::Seek(lines[i].0));
            }
        };
        if let Some((i, g)) = before {
            let r = Rect::from_min_size(pos2(col.left(), y), g.size());
            y = r.bottom() + 12.0;
            ui.painter().galley(r.min, g, faded);
            seek(ui, &mut self.actions, r, i);
        }
        let top = y + (1.0 - show) * 16.0;
        let mode = self.store.prefs.lyrics_mode;
        let letters: usize = words.words.iter().map(|w| w.text.chars().count()).sum();
        let frac = cur.map_or(1.0, |i| sweep(&lines, i, pos, text.split_whitespace().count()));
        let lit = frac * letters as f32;
        let mut done = 0;
        for w in &words.words {
            let mut job = egui::text::LayoutJob::default();
            let n = w.text.chars().count();
            // Letters before `full` are sung, those after `none` are not; the rest is the edge.
            let edge = if mode == 1 { 3.0 } else { 1.0 };
            let shade = |k: usize| if mode == 0 { 1.0 } else { ((lit * (1.0 + edge / letters.max(1) as f32) - (done + k) as f32) / edge).clamp(0.0, 1.0) };
            let color = |f: f32| white((0.5 + 0.5 * f) * show);
            let font = theme::bold(w.size);
            if shade(0) == shade(n.saturating_sub(1)) {
                job.append(&w.text, 0.0, theme::format(font, color(shade(0))));
            } else {
                let mut buf = [0u8; 4];
                for (k, ch) in w.text.chars().enumerate() {
                    job.append(ch.encode_utf8(&mut buf), 0.0, theme::format(font.clone(), color(shade(k))));
                }
            }
            done += n;
            let g = ui.painter().layout_job(job);
            ui.painter().galley(pos2(col.left() - 4.0 + w.x, top + w.y), g, TEXT);
        }
        y += words.height;
        if let Some(g) = tr {
            y += 14.0;
            let h = g.size().y;
            ui.painter().galley(pos2(col.left(), y), g, TEXT);
            y += h;
        }
        if let Some((i, g)) = next {
            y += 18.0;
            let r = Rect::from_min_size(pos2(col.left(), y), g.size());
            ui.painter().galley(r.min, g, faded);
            seek(ui, &mut self.actions, r, i);
        }
    }

    /// Synced (or plain) lyrics for the current song; `scale` enlarges the text.
    pub fn lyrics_view(&mut self, ui: &mut Ui, rect: Rect, scale: f32, id: &str) {
        let ctx = ui.ctx().clone();
        let p = ui.painter_at(rect);
        let Some(song) = self.current() else {
            theme::text(&p, rect.center(), Align2::CENTER_CENTER, "Play a song to see its lyrics.", theme::semibold(22.0 * scale), Color32::WHITE);
            return;
        };
        let key = self.songs[song].path.clone();
        let pos = self.position();
        let msg = match &self.lyrics {
            Some((k, LyricsState::Loading)) if *k == key => Some("Looking for lyrics\u{2026}".to_string()),
            Some((k, LyricsState::Failed(e))) if *k == key => Some(e.clone()),
            Some((k, LyricsState::Ready(l))) if *k == key && l.instrumental => Some("\u{266A} Instrumental \u{266A}".to_string()),
            Some((k, LyricsState::Ready(_))) if *k == key => None,
            _ => Some("Looking for lyrics\u{2026}".to_string()),
        };
        if let Some(m) = msg {
            let mut job = egui::text::LayoutJob::single_section(m, theme::format(theme::semibold(24.0 * scale), Color32::WHITE));
            job.wrap.max_width = rect.width() - 80.0;
            let g = p.layout_job(job);
            p.galley(rect.center() - g.size() / 2.0, g, Color32::WHITE);
            return;
        }
        let Some((_, LyricsState::Ready(lyr))) = &self.lyrics else { return };
        let lyr = lyr.clone();
        let width = rect.width() - 80.0;
        if lyr.synced.is_empty() {
            let mut child = ui.new_child(UiBuilder::new().max_rect(rect.shrink2(vec2(40.0, 30.0))));
            egui::ScrollArea::vertical().id_salt(("plain_lyrics", id)).show(&mut child, |ui| {
                for (i, l) in lyr.plain.iter().enumerate() {
                    ui.label(RichText::new(l).font(theme::bold(26.0 * scale)).color(Color32::WHITE));
                    if let Some(tr) = self.translated(i) {
                        ui.label(RichText::new(tr).font(theme::regular(17.0 * scale)).color(white(0.6)));
                        ui.add_space(6.0);
                    }
                }
            });
            return;
        }
        let cur = lyr.line_at(pos);
        let mode = self.store.prefs.lyrics_mode;
        let gap = 14.0 * scale;

        // Lay out every line first: long lines wrap, so heights differ.
        let mut lines = Vec::with_capacity(lyr.synced.len());
        for (i, (t, text)) in lyr.synced.iter().enumerate() {
            let active = Some(i) == cur;
            let past = cur.is_some_and(|c| i < c);
            let text = if text.is_empty() { "\u{266A}" } else { text.as_str() };
            // The current line grows and brightens smoothly instead of jumping.
            let act = ctx.animate_bool_with_time(Id::unique(("lyr_act", id, i)), active, self.anim(0.3));
            let font = theme::bold((28.0 + 4.0 * act) * scale);
            let mut job = egui::text::LayoutJob::default();
            if active && mode == 1 {
                // Words light up across the line's time (LRCLIB only has line timings).
                let frac = sweep(&lyr.synced, i, pos, text.split_whitespace().count());
                let words: Vec<&str> = text.split_inclusive(' ').collect();
                let total: usize = words.iter().map(|w| w.chars().count()).sum::<usize>().max(1);
                let mut done = 0usize;
                for w in &words {
                    let n = w.chars().count();
                    // Each word fades in while the sweep passes over its letters.
                    let f = ((frac * total as f32 - done as f32) / n.max(1) as f32).clamp(0.0, 1.0);
                    let color = white(0.4).lerp_to_gamma(Color32::WHITE, f * f * (3.0 - 2.0 * f));
                    job.append(w, 0.0, theme::format(font.clone(), color));
                    done += n;
                }
            } else if active && mode == 2 {
                // Letters fill in one after another, each fading from dim to white.
                let chars: Vec<char> = text.chars().collect();
                let frac = sweep(&lyr.synced, i, pos, text.split_whitespace().count());
                let lit = frac * chars.len() as f32;
                for (k, ch) in chars.iter().enumerate() {
                    let f = (lit - k as f32).clamp(0.0, 1.0);
                    let a = 0.4 + 0.6 * f;
                    let color = Color32::from_white_alpha((a * 255.0) as u8);
                    let mut buf = [0u8; 4];
                    job.append(ch.encode_utf8(&mut buf), 0.0, theme::format(font.clone(), color));
                }
            } else {
                let rest = white(if past { 0.6 } else { 0.38 });
                let color = rest.lerp_to_gamma(Color32::WHITE, act);
                job.append(text, 0.0, theme::format(font, color));
            }
            job.wrap.max_width = width;
            let g = ui.painter().layout_job(job);
            let tr = self.translated(i).map(|tr| {
                let c = if active { white(0.75) } else { white(0.35) };
                let mut job = egui::text::LayoutJob::single_section(tr.to_owned(), theme::format(theme::regular(17.0 * scale), c));
                job.wrap.max_width = width;
                ui.painter().layout_job(job)
            });
            let h = g.size().y + tr.as_ref().map_or(0.0, |t| t.size().y + 2.0);
            lines.push((*t, g, tr, h));
        }
        // Top of each line in the column.
        let mut tops = Vec::with_capacity(lines.len());
        let mut y = 0.0;
        for l in &lines {
            tops.push(y);
            y += l.3 + gap;
        }
        let total_h = y;

        let target = cur.map_or(0.0, |i| tops[i] + lines[i].3 / 2.0);
        let scroll = if self.store.prefs.lyrics_autoscroll {
            ctx.animate_value_with_time(Id::unique(("lyr_scroll", id)), target, self.anim(0.35))
        } else {
            // Free scrolling with the wheel instead of following the song.
            let sid = Id::unique(("lyr_manual", id));
            let wheel = if ui.rect_contains_pointer(rect) { ui.input(|i| i.smooth_scroll_delta.y) } else { 0.0 };
            let v = (ui.data_mut(|d| d.get_temp::<f32>(sid).unwrap_or(0.0)) - wheel).clamp(0.0, total_h);
            ui.data_mut(|d| d.insert_temp(sid, v));
            v
        };
        let center_y = rect.top() + rect.height() * 0.38;
        for (i, (t, g, tr, h)) in lines.into_iter().enumerate() {
            let top = center_y + tops[i] - scroll;
            if top + h < rect.top() || top > rect.bottom() {
                continue;
            }
            let mut r = Rect::from_min_size(pos2(rect.left() + 40.0, top), g.size());
            p.galley(r.min, g, Color32::WHITE);
            if let Some(tg) = tr {
                let at = pos2(r.left(), r.bottom() + 2.0);
                r = r.union(Rect::from_min_size(at, tg.size()));
                p.galley(at, tg, Color32::WHITE);
            }
            let resp = ui.interact(r, Id::unique(("lyr", id, i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                self.actions.push(Action::Seek(t));
            }
        }
    }

    /// Fullscreen karaoke: blurred cover behind, the song on the left, big lyrics on the right.
    pub fn karaoke_ui(&mut self, ui: &mut Ui, full: Rect) {
        let ctx = ui.ctx().clone();
        let song = self.current();
        let cover = song.and_then(|s| self.cover(&ctx, s));
        ui.painter().rect_filled(full, 0, Color32::BLACK);
        if let Some(c) = &cover {
            ui.painter().image(c.blur.id(), full, art::crop(full.size(), 0.5), Color32::WHITE);
        }
        ui.painter().rect_filled(full, 0, Color32::from_black_alpha(150));
        // The view covers the title bar, so dragging the top strip moves the window.
        self.window_drag(ui, Rect::from_min_size(full.min, vec2(full.width(), 60.0)), "k_drag");

        let pad = 56.0;
        let side = (full.height() * 0.42).min(full.width() * 0.3);
        let art = Rect::from_min_size(pos2(full.left() + pad, full.center().y - side / 2.0 - 60.0), vec2(side, side));
        widgets::paint_cover(ui, art, cover.as_ref(), 32);
        if let Some((tex, fade)) = song.and_then(|s| self.big_cover(&ctx, s)) {
            egui::Image::new(&tex).corner_radius(32).tint(Color32::from_white_alpha((fade * 255.0) as u8)).paint_at(ui, art);
        }
        if let Some(t) = self.current_track().cloned() {
            let g = theme::line(ui, &t.title, theme::bold(30.0), Color32::WHITE, side);
            ui.painter().galley(pos2(art.left(), art.bottom() + 20.0), g, Color32::WHITE);
            let g = theme::line(ui, widgets::display_or(&t.artist, "Unknown artist"), theme::regular(19.0), white(0.7), side);
            ui.painter().galley(pos2(art.left(), art.bottom() + 60.0), g, white(0.7));
            let bar = Rect::from_min_size(pos2(art.left(), art.bottom() + 106.0), vec2(side, 12.0));
            let (pos, dur, _) = self.seek_bar(ui, bar, "karaoke_seek");
            theme::text(ui.painter(), pos2(bar.left(), bar.bottom() + 17.0), Align2::LEFT_CENTER, widgets::fmt_time(pos), theme::semibold(13.5), white(0.75));
            theme::text(ui.painter(), pos2(bar.right(), bar.bottom() + 17.0), Align2::RIGHT_CENTER, widgets::fmt_time(dur), theme::semibold(13.5), white(0.75));
            self.transport(ui, pos2(bar.center().x, bar.bottom() + 66.0), 64.0, (side / 4.6).min(76.0), "k");
        }

        let lyr = Rect::from_min_max(pos2(art.right() + pad, full.top() + 40.0), pos2(full.right() - pad, full.bottom() - 40.0));
        self.lyrics_view(ui, lyr, 1.45, "karaoke");

        // Exit, Line / Word / Letter and Translate in the corner.
        let x = Rect::from_min_size(pos2(full.right() - 64.0, full.top() + 16.0), vec2(48.0, 48.0));
        if widgets::round_button(ui, x, "k_exit", Icon::Close, 20.0, white(0.14), TEXT).on_hover_text("Exit karaoke (Esc)").clicked() {
            self.actions.push(Action::ToggleKaraoke);
        }
        let mode = Rect::from_min_size(pos2(x.left() - 230.0, x.top() + 1.0), vec2(222.0, 46.0));
        if let Some(i) = widgets::segments(ui, mode, "k_mode", &crate::app::LYRIC_MODES, self.store.prefs.lyrics_mode as usize, white(0.12)) {
            self.store.prefs.lyrics_mode = i as u8;
            self.actions.push(Action::Save);
        }
        let on = self.store.prefs.lyrics_translate;
        let tr = Rect::from_min_size(pos2(mode.left() - 114.0, mode.top()), vec2(106.0, 46.0));
        let resp = widgets::area_button(ui, tr, "k_tr", 23, if on { TEXT } else { white(0.12) }, if on { Color32::WHITE } else { white(0.2) });
        theme::text(ui.painter(), tr.center(), Align2::CENTER_CENTER, "Translate", theme::semibold(15.0), if on { theme::INK } else { TEXT });
        if resp.clicked() {
            self.store.prefs.lyrics_translate = !on;
            self.actions.push(Action::Save);
        }
    }

    pub fn toast_ui(&mut self, ui: &mut Ui, center: Rect) {
        let Some((msg, shown)) = &mut self.toast else { return };
        let now = ui.input(|i| i.time);
        if now - *shown.get_or_insert(now) > (msg.len() as f64 * 0.055).max(2.5) {
            self.toast = None;
            return;
        }
        // In a layer above the dialogs, which would hide it.
        let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("toast")));
        let g = p.layout(msg.clone(), theme::semibold(15.0), theme::INK, 500.0);
        let r = Rect::from_center_size(pos2(center.center().x, center.bottom() - crate::app::PAGE_BOTTOM - 34.0), g.size() + vec2(44.0, 26.0));
        p.rect_filled(r, 23, TEXT);
        p.galley(r.center() - g.size() / 2.0, g, theme::INK);
    }

    pub fn modal_ui(&mut self, ctx: &egui::Context, full: Rect) {
        let Some(modal) = &mut self.modal else { return };
        let mut action = None;
        egui::Area::new(Id::unique("modal_bg")).fixed_pos(full.min).order(egui::Order::Foreground).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(full.size(), Sense::click());
            ui.painter().rect_filled(r, 0, Color32::from_black_alpha(170));
            if resp.clicked() {
                action = Some(Action::CloseModal);
            }
        });
        egui::Window::new("modal")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .fixed_size(vec2(400.0, 0.0))
            .frame(egui::Frame::new().fill(Color32::from_rgb(0x1F, 0x1D, 0x23)).corner_radius(30).inner_margin(24).stroke(egui::Stroke::new(1.0, white(0.06))))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(10.0, 12.0);
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                match modal {
                    Modal::Import { .. } | Modal::NewPlaylist { .. } => {
                        if let Some(a) = playlist_dialog(ui, modal, &self.tools, enter) {
                            action = Some(a);
                        }
                    }
                    Modal::Tools { .. } => {
                        ui.label(RichText::new("Set up streaming").font(theme::bold(22.0)).color(Color32::WHITE));
                        ui.label("Songs from YouTube and SoundCloud need free programs that are not on this PC yet. Sigil downloads them once.");
                        action = tools_button(ui, &self.tools);
                        let installing = matches!(self.tools, crate::tools::State::Installing(_));
                        if ui.button(if installing { "Hide" } else { "Not now" }).clicked() {
                            action = Some(Action::CloseModal);
                        }
                    }
                    Modal::Rename { id, name } => {
                        ui.label(RichText::new("Rename playlist").font(theme::bold(22.0)).color(Color32::WHITE));
                        ui.add(egui::TextEdit::singleline(name).frame(egui::Frame::new().fill(theme::TRACK).corner_radius(20).inner_margin(egui::Margin::symmetric(16, 11))).desired_width(f32::INFINITY)).request_focus();
                        ui.horizontal(|ui| {
                            if ui.button("Save").clicked() || enter {
                                action = Some(Action::RenamePlaylist(*id, name.clone()));
                            }
                            if ui.button("Cancel").clicked() {
                                action = Some(Action::CloseModal);
                            }
                        });
                    }
                }
            });
        if let Some(a) = action {
            self.actions.push(a);
        }
    }
}

struct PosterWord {
    text: String,
    size: f32,
    x: f32,
    y: f32,
}

struct Poster {
    words: Vec<PosterWord>,
    height: f32,
}

/// Places the words of a line as large as `width` x `height` allows. Short words such as
/// "the" are set smaller, on the baseline of the big ones.
fn poster_layout(ui: &Ui, text: &str, width: f32, height: f32) -> Poster {
    // Chinese and Japanese have no spaces: every character may start a new row.
    let cjk = |c: char| matches!(c as u32, 0x3040..=0x30FF | 0x3400..=0x9FFF | 0xF900..=0xFAFF);
    let mut parts: Vec<(String, bool)> = Vec::new();
    for w in text.split_whitespace() {
        let mut gap = true;
        for c in w.chars() {
            match parts.last_mut() {
                Some((p, _)) if !gap && !(cjk(c) && p.chars().next_back().is_some_and(cjk)) => p.push(c),
                _ => parts.push((c.to_string(), gap)),
            }
            gap = false;
        }
    }
    let long = parts.iter().any(|(w, _)| w.chars().count() > 3);
    let scale = |w: &str| {
        let n = w.trim_matches(|c: char| !c.is_alphanumeric()).chars().count();
        if long && n <= 3 && w.is_ascii() { 0.58 } else { 1.0 }
    };
    // Widths grow in step with the size, so measuring once is enough.
    let measured: Vec<(f32, f32)> = parts
        .iter()
        .map(|(w, _)| {
            let g = theme::line(ui, w, theme::bold(100.0), Color32::WHITE, f32::INFINITY);
            (g.size().x / 100.0, scale(w))
        })
        .collect();
    let mut size = 132.0;
    loop {
        let (mut x, mut row) = (0.0, 0usize);
        let mut fits = true;
        let mut words = Vec::with_capacity(parts.len());
        for ((w, gap), (unit, k)) in parts.iter().zip(&measured) {
            let s = (size * k).round();
            let ww = unit * s;
            let space = if *gap && x > 0.0 { size * 0.2 } else { 0.0 };
            if x > 0.0 && x + space + ww > width {
                row += 1;
                x = 0.0;
            } else {
                x += space;
            }
            fits &= ww <= width;
            // `y` is the row until every row is known.
            words.push(PosterWord { text: w.clone(), size: s, x, y: row as f32 });
            x += ww;
        }
        // A row is as high as its largest word.
        let mut tall = vec![0.0f32; row + 1];
        for w in &words {
            tall[w.y as usize] = tall[w.y as usize].max(w.size);
        }
        for w in &mut words {
            let row = w.y as usize;
            let above: f32 = tall[..row].iter().sum();
            // Inter's baseline is 0.97 of the size below the top of its line.
            w.y = above * 0.98 + (tall[row] - w.size) * 0.97 - tall[row] * 0.1;
        }
        let total = tall.iter().sum::<f32>() * 0.98 + size * 0.1;
        if (fits && total <= height) || size <= 26.0 {
            return Poster { words, height: total };
        }
        size -= 4.0;
    }
}

/// How far (0..1) through synced line `i` the song is, for word and letter
/// highlighting. LRCLIB only times whole lines, so the sweep assumes about
/// 0.7 s a word and never runs past the next line's start.
fn sweep(synced: &[(f32, String)], i: usize, pos: f32, words: usize) -> f32 {
    let t = synced[i].0;
    let end = synced.get(i + 1).map_or(t + 5.0, |n| n.0);
    let dur = (end - t).min(words as f32 * 0.7 + 0.8).max(0.3);
    ((pos - t) / dur).clamp(0.0, 1.0)
}

/// The playlist dialog: "New playlist | Import" tabs, a name or link field,
/// then Cancel and an accent Create / Import button.
fn playlist_dialog(ui: &mut Ui, modal: &mut Modal, tools: &crate::tools::State, enter: bool) -> Option<Action> {
    let mut action = None;
    let importing = matches!(modal, Modal::Import { .. });

    // Segmented tabs.
    let tabs = ["New playlist", "Import"];
    let widths: Vec<f32> = tabs.iter().map(|t| theme::line(ui, t, theme::semibold(14.0), Color32::WHITE, 200.0).size().x + 26.0).collect();
    let (bar, _) = ui.allocate_exact_size(vec2(widths.iter().sum::<f32>() + 8.0, 38.0), Sense::hover());
    ui.painter().rect_filled(bar, 19, white(0.06));
    let mut x = bar.left() + 4.0;
    for (i, (t, w)) in tabs.iter().zip(&widths).enumerate() {
        let r = Rect::from_min_size(pos2(x, bar.top() + 4.0), vec2(*w, 30.0));
        let on = importing == (i == 1);
        let resp = ui.interact(r, Id::unique(("pl_tab", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if on {
            ui.painter().rect_filled(r, 15, white(0.13));
        }
        let c = if on || resp.hovered() { Color32::WHITE } else { white(0.6) };
        theme::text(ui.painter(), r.center(), Align2::CENTER_CENTER, *t, theme::semibold(14.0), c);
        if resp.clicked() && !on {
            *modal = if i == 1 {
                Modal::Import { url: String::new(), busy: false, error: None }
            } else {
                Modal::NewPlaylist { name: String::new(), add: None }
            };
        }
        x = r.right();
    }
    ui.add_space(14.0);

    let field = |ui: &mut Ui, text: &mut String, hint: &str| {
        egui::Frame::new().fill(theme::TRACK).corner_radius(20).inner_margin(egui::Margin::symmetric(16, 11)).show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(text)
                    .hint_text(RichText::new(hint).color(white(0.35)))
                    .font(theme::regular(15.0))
                    .frame(egui::Frame::NONE)
                    .desired_width(f32::INFINITY),
            )
            .request_focus();
        });
    };
    let (ok_label, ready, busy) = match modal {
        Modal::NewPlaylist { name, .. } => {
            field(ui, name, "Playlist name...");
            ("Create", !name.trim().is_empty(), false)
        }
        Modal::Import { url, busy, error } => {
            field(ui, url, "Paste a playlist or album link...");
            ui.label(RichText::new("YouTube, YouTube Music, SoundCloud, Spotify, Deezer or Apple Music.").font(theme::regular(12.5)).color(DIM));
            ui.label(RichText::new("Spotify links stop at 100 songs. For longer playlists, open a CSV export.").font(theme::regular(12.5)).color(DIM));
            if !*busy && ui.button("Open a CSV file\u{2026}").clicked() {
                action = Some(Action::ImportCsv);
            }
            if let Some(e) = error {
                ui.label(RichText::new(e.as_str()).color(theme::ERROR));
                if e == crate::net::TOOLS_MISSING {
                    action = tools_button(ui, tools).or(action);
                }
            }
            (if *busy { "Importing\u{2026}" } else { "Import" }, !url.trim().is_empty() && !*busy, *busy)
        }
        _ => return None,
    };
    ui.add_space(14.0);

    // Buttons, right-aligned.
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    let ok_w = theme::line(ui, ok_label, theme::semibold(15.0), Color32::WHITE, 200.0).size().x + 50.0;
    let ok = Rect::from_min_max(pos2(row.right() - ok_w, row.top()), row.max);
    let resp = ui.interact(ok, Id::unique("pl_ok"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let accent = theme::accent();
    let fill = if !ready { accent.gamma_multiply(0.45) } else if resp.hovered() { accent.gamma_multiply(1.1) } else { accent };
    ui.painter().rect_filled(ok, 20, fill);
    let ink = theme::ink_on(accent);
    let icon_r = Rect::from_center_size(pos2(ok.left() + 20.0, ok.center().y), vec2(12.0, 12.0));
    if !busy {
        icons::paint(ui.painter(), icon_r, if importing { Icon::Download } else { Icon::Plus }, ink);
    }
    theme::text(ui.painter(), pos2(ok.left() + 32.0, ok.center().y), Align2::LEFT_CENTER, ok_label, theme::semibold(15.0), ink);
    if ready && (resp.clicked() || enter) {
        action = Some(match modal {
            Modal::NewPlaylist { name, add } => Action::CreatePlaylist(name.trim().to_string(), *add),
            Modal::Import { url, .. } => Action::Import(url.trim().to_string()),
            _ => unreachable!(),
        });
    }

    let cancel = Rect::from_min_max(pos2(ok.left() - 100.0, row.top()), pos2(ok.left() - 8.0, row.bottom()));
    let resp = ui.interact(cancel, Id::unique("pl_cancel"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let c = if resp.hovered() { Color32::WHITE } else { white(0.75) };
    icons::paint(ui.painter(), Rect::from_center_size(pos2(cancel.left() + 22.0, cancel.center().y), vec2(10.0, 10.0)), Icon::Close, c);
    theme::text(ui.painter(), pos2(cancel.left() + 34.0, cancel.center().y), Align2::LEFT_CENTER, "Cancel", theme::semibold(15.0), c);
    if resp.clicked() {
        action = Some(Action::CloseModal);
    }
    action
}
