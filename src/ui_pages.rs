//! Lyrics page, dialogs and toasts.

use eframe::egui::{self, Align2, Color32, Id, Rect, RichText, Sense, Ui, UiBuilder, pos2, vec2};

use crate::app::{Action, LyricsState, Modal, SigilApp};
use crate::icons::{self, Icon};
use crate::theme::{self, white};
use crate::ui_overlays::tools_button;
use crate::widgets::{self, DIM};

impl SigilApp {
    pub fn lyrics_page(&mut self, ui: &mut Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let song = self.current();
        let tint = song.and_then(|s| self.cover(&ctx, s)).map(|c| c.tint).filter(|_| self.store.ambient);
        let bg = tint.map_or(Color32::from_rgb(0x2A, 0x26, 0x40), |c| Color32::from_rgb(c.r() / 2 + 10, c.g() / 2 + 10, c.b() / 2 + 10));
        ui.painter().rect_filled(rect, 10, bg);
        if self.store.visualizer {
            let vis = Rect::from_min_max(pos2(rect.left() + 20.0, rect.bottom() - 90.0), pos2(rect.right() - 20.0, rect.bottom() - 10.0));
            widgets::bars(&ui.painter_at(rect), vis, &self.spectrum.clone(), white(0.12));
        }
        // Toolbar: Line/Word and fullscreen karaoke.
        let k = Rect::from_center_size(pos2(rect.right() - 28.0, rect.top() + 26.0), vec2(30.0, 30.0));
        if widgets::icon_button(ui, k, "lyr_karaoke", Icon::Expand, 0.7, false, true).on_hover_text("Fullscreen karaoke").clicked() {
            self.actions.push(Action::ToggleKaraoke);
        }
        let tr = Rect::from_min_size(pos2(k.left() - 160.0, k.top() + 2.0), vec2(92.0, 26.0));
        if widgets::pill(ui, tr, "lyr_tr", "Translate", theme::semibold(12.5), self.store.prefs.lyrics_translate).on_hover_text("Translate lyrics").clicked() {
            self.store.prefs.lyrics_translate = !self.store.prefs.lyrics_translate;
            self.actions.push(Action::Save);
        }
        let mode = Rect::from_min_size(pos2(k.left() - 62.0, k.top() + 2.0), vec2(56.0, 26.0));
        if widgets::pill(ui, mode, "lyr_mode", self.lyrics_mode_name(), theme::semibold(12.5), false).on_hover_text("Line / Word / Letter").clicked() {
            self.next_lyrics_mode();
        }
        self.lyrics_view(ui, rect.shrink2(vec2(0.0, 10.0)), 1.0, "page");
    }

    /// Synced (or plain) lyrics for the current song; `scale` enlarges the text.
    pub fn lyrics_view(&mut self, ui: &mut Ui, rect: Rect, scale: f32, id: &str) {
        let ctx = ui.ctx().clone();
        let p = ui.painter_at(rect);
        let Some(song) = self.current() else {
            p.text(rect.center(), Align2::CENTER_CENTER, "Play a song to see its lyrics.", theme::semibold(22.0 * scale), Color32::WHITE);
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
            p.text(rect.center(), Align2::CENTER_CENTER, m, theme::semibold(22.0 * scale), Color32::WHITE);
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
                    job.append(w, 0.0, egui::TextFormat { font_id: font.clone(), color, ..Default::default() });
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
                    job.append(ch.encode_utf8(&mut buf), 0.0, egui::TextFormat { font_id: font.clone(), color, ..Default::default() });
                }
            } else {
                let rest = if past { white(0.55) } else { Color32::from_black_alpha(140) };
                let color = rest.lerp_to_gamma(Color32::WHITE, act);
                job.append(text, 0.0, egui::TextFormat { font_id: font, color, ..Default::default() });
            }
            job.wrap.max_width = width;
            let g = ui.painter().layout_job(job);
            let tr = self.translated(i).map(|tr| {
                let c = if active { white(0.75) } else { white(0.35) };
                let mut job = egui::text::LayoutJob::single_section(tr.to_owned(), egui::TextFormat { font_id: theme::regular(17.0 * scale), color: c, ..Default::default() });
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
        widgets::paint_cover_blurred(ui, full.expand(60.0), cover.as_ref(), 0);
        ui.painter().rect_filled(full, 0, Color32::from_black_alpha(150));
        // The view covers the title bar, so dragging the top strip moves the window.
        let strip = Rect::from_min_size(full.min, vec2(full.width(), 60.0));
        if ui.interact(strip, Id::unique("k_drag"), Sense::drag()).drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }

        let pad = 56.0;
        let side = (full.height() * 0.42).min(full.width() * 0.3);
        let art = Rect::from_min_size(pos2(full.left() + pad, full.center().y - side / 2.0 - 60.0), vec2(side, side));
        widgets::paint_cover(ui, art, cover.as_ref(), 14);
        if let Some(t) = self.current_track().cloned() {
            let g = theme::line(ui, &t.title, theme::bold(30.0), Color32::WHITE, side);
            ui.painter().galley(pos2(art.left(), art.bottom() + 20.0), g, Color32::WHITE);
            let g = theme::line(ui, widgets::display_or(&t.artist, "Unknown artist"), theme::regular(19.0), white(0.7), side);
            ui.painter().galley(pos2(art.left(), art.bottom() + 60.0), g, white(0.7));
            // Progress and transport.
            let dur = t.duration.map_or(0.0, |d| d.as_secs_f32());
            let pos = self.position().min(dur);
            let bar = Rect::from_min_size(pos2(art.left(), art.bottom() + 104.0), vec2(side, 4.0));
            let (resp, v) = widgets::range(ui, bar, "karaoke_seek", if dur > 0.0 { pos / dur } else { 0.0 });
            if (resp.drag_stopped() || resp.clicked()) && dur > 0.0 {
                self.actions.push(Action::Seek(v.unwrap_or(0.0) * dur));
            }
            ui.painter().text(pos2(bar.left(), bar.bottom() + 16.0), Align2::LEFT_CENTER, widgets::fmt_time(pos), theme::regular(12.5), white(0.7));
            ui.painter().text(pos2(bar.right(), bar.bottom() + 16.0), Align2::RIGHT_CENTER, widgets::fmt_time(dur), theme::regular(12.5), white(0.7));
            let cy = bar.bottom() + 54.0;
            let cx = bar.center().x;
            let buttons = [(-56.0, Icon::Previous, Action::Previous), (56.0, Icon::Next, Action::Next)];
            for (dx, icon, action) in buttons {
                if widgets::icon_button(ui, Rect::from_center_size(pos2(cx + dx, cy), vec2(36.0, 36.0)), ("k_btn", dx as i32), icon, 0.75, false, true).clicked() {
                    self.actions.push(action);
                }
            }
            let play = Rect::from_center_size(pos2(cx, cy), vec2(52.0, 52.0));
            let resp = ui.interact(play, Id::unique("k_play"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            ui.painter().circle_filled(play.center(), 26.0, if resp.hovered() { white(0.88) } else { Color32::WHITE });
            icons::paint(ui.painter(), play.shrink(16.0), if self.is_playing() { Icon::Pause } else { Icon::Play }, Color32::BLACK);
            if resp.clicked() {
                self.actions.push(Action::TogglePlay);
            }
        }

        let lyr = Rect::from_min_max(pos2(art.right() + pad, full.top() + 40.0), pos2(full.right() - pad, full.bottom() - 40.0));
        self.lyrics_view(ui, lyr, 1.45, "karaoke");

        // Exit and Line/Word in the corner.
        let x = Rect::from_center_size(pos2(full.right() - 36.0, full.top() + 36.0), vec2(36.0, 36.0));
        if widgets::icon_button(ui, x, "k_exit", Icon::Close, 0.8, false, true).on_hover_text("Exit karaoke (Esc)").clicked() {
            self.actions.push(Action::ToggleKaraoke);
        }
        let tr = Rect::from_min_size(pos2(x.left() - 170.0, x.top() + 5.0), vec2(92.0, 26.0));
        if widgets::pill(ui, tr, "k_tr", "Translate", theme::semibold(12.5), self.store.prefs.lyrics_translate).clicked() {
            self.store.prefs.lyrics_translate = !self.store.prefs.lyrics_translate;
            self.actions.push(Action::Save);
        }
        let mode = Rect::from_min_size(pos2(x.left() - 68.0, x.top() + 5.0), vec2(58.0, 26.0));
        if widgets::pill(ui, mode, "k_mode", self.lyrics_mode_name(), theme::semibold(12.5), false).clicked() {
            self.next_lyrics_mode();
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
        let g = p.layout(msg.clone(), theme::semibold(15.0), Color32::BLACK, 500.0);
        let r = Rect::from_center_size(pos2(center.center().x, center.bottom() - 40.0), g.size() + vec2(36.0, 20.0));
        p.rect_filled(r, 10, Color32::WHITE);
        p.galley(r.center() - g.size() / 2.0, g, Color32::BLACK);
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
            .frame(egui::Frame::new().fill(Color32::from_rgb(0x1C, 0x1C, 0x1E)).corner_radius(16).inner_margin(20).stroke(egui::Stroke::new(1.0, white(0.06))))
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
                        ui.add(egui::TextEdit::singleline(name).desired_width(f32::INFINITY)).request_focus();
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

/// How far (0..1) through synced line `i` the song is, for word and letter
/// highlighting. LRCLIB only times whole lines, so the sweep assumes about
/// 0.7 s a word and never runs past the next line's start.
fn sweep(synced: &[(f32, String)], i: usize, pos: f32, words: usize) -> f32 {
    let t = synced[i].0;
    let end = synced.get(i + 1).map_or(t + 5.0, |n| n.0);
    let dur = (end - t).min(words as f32 * 0.7 + 0.8).max(0.3);
    ((pos - t) / dur).clamp(0.0, 1.0)
}

/// Riff's playlist dialog: "New playlist | Import" tabs, a name or link field,
/// then Cancel and an accent Create / Import button.
fn playlist_dialog(ui: &mut Ui, modal: &mut Modal, tools: &crate::tools::State, enter: bool) -> Option<Action> {
    let mut action = None;
    let importing = matches!(modal, Modal::Import { .. });

    // Segmented tabs.
    let tabs = ["New playlist", "Import"];
    let widths: Vec<f32> = tabs.iter().map(|t| theme::line(ui, t, theme::semibold(14.0), Color32::WHITE, 200.0).size().x + 26.0).collect();
    let (bar, _) = ui.allocate_exact_size(vec2(widths.iter().sum::<f32>() + 8.0, 38.0), Sense::hover());
    ui.painter().rect_filled(bar, 10, white(0.06));
    let mut x = bar.left() + 4.0;
    for (i, (t, w)) in tabs.iter().zip(&widths).enumerate() {
        let r = Rect::from_min_size(pos2(x, bar.top() + 4.0), vec2(*w, 30.0));
        let on = importing == (i == 1);
        let resp = ui.interact(r, Id::unique(("pl_tab", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if on {
            ui.painter().rect_filled(r, 7, white(0.13));
        }
        let c = if on || resp.hovered() { Color32::WHITE } else { white(0.6) };
        ui.painter().text(r.center(), Align2::CENTER_CENTER, *t, theme::semibold(14.0), c);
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
        egui::Frame::new().fill(Color32::from_rgb(0x23, 0x23, 0x25)).corner_radius(8).inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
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
    ui.painter().rect_filled(ok, 10, fill);
    let ink = Color32::from_rgb(0x1A, 0x12, 0x3A);
    let icon_r = Rect::from_center_size(pos2(ok.left() + 20.0, ok.center().y), vec2(12.0, 12.0));
    if !busy {
        icons::paint(ui.painter(), icon_r, if importing { Icon::Download } else { Icon::Plus }, ink);
    }
    ui.painter().text(pos2(ok.left() + 32.0, ok.center().y), Align2::LEFT_CENTER, ok_label, theme::semibold(15.0), ink);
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
    ui.painter().text(pos2(cancel.left() + 34.0, cancel.center().y), Align2::LEFT_CENTER, "Cancel", theme::semibold(15.0), c);
    if resp.clicked() {
        action = Some(Action::CloseModal);
    }
    action
}
