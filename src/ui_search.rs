//! The search page: a big field, the source tabs, the top result and the song list.

use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Layout, Rect, RichText, Sense, Ui, UiBuilder, pos2, vec2};

use crate::app::{Action, Repeat, PAGE_BOTTOM, PAGE_X, SearchState, SearchTab, SigilApp};
use crate::art::{self, Side};
use crate::icons::{self, Icon};
use crate::library::Source;
use crate::theme::{self, SOFT, TEXT, white};
use crate::widgets::{self, DIM};

const ROW_H: f32 = 60.0;

impl SigilApp {
    pub fn search_page(&mut self, ui: &mut Ui, full: Rect) {
        let ctx = ui.ctx().clone();
        let q = self.search.trim().to_string();
        let results = if q.is_empty() { Vec::new() } else { self.search_results() };
        let left = full.left() + PAGE_X;
        let right = full.right() - 16.0;

        // Colors of the top result, or of the playing song, glow behind the field.
        if let Some(c) = results.first().copied().or(self.current()).and_then(|s| self.cover(&ctx, s)) {
            let glow = Rect::from_min_size(full.min - vec2(40.0, 200.0), vec2(full.width() + 80.0, 700.0));
            art::masked(&ui.painter().with_clip_rect(full), c.blur.id(), glow, art::crop(glow.size(), 0.5), |_, v| 0.5 * (1.0 - art::ease(0.25, 1.0, v)));
        }

        let field = Rect::from_min_max(pos2(left, full.top() + 76.0), pos2(right, full.top() + 148.0));
        ui.painter().rect_filled(field, 36, white(0.13));
        icons::paint(ui.painter(), Rect::from_center_size(pos2(field.left() + 38.0, field.center().y), vec2(28.0, 28.0)), Icon::Search, TEXT);
        let input = Rect::from_min_max(pos2(field.left() + 66.0, field.top()), pos2(field.right() - 66.0, field.bottom()));
        let mut child = ui.new_child(UiBuilder::new().max_rect(input).layout(Layout::left_to_right(egui::Align::Center)));
        let font = theme::bold(34.0);
        let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, _: f32| {
            let job = egui::text::LayoutJob::single_section(text.as_str().to_owned(), theme::format(theme::bold(34.0), TEXT));
            ui.painter().layout_job(job)
        };
        let edit = child.add(
            egui::TextEdit::singleline(&mut self.search)
                .id(Id::unique("search"))
                .frame(egui::Frame::NONE)
                .font(font.clone())
                .layouter(&mut layouter)
                .hint_text(RichText::new("Songs, artists, albums").font(font).color(white(0.42)))
                .desired_width(input.width()),
        );
        if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !q.is_empty() {
            self.actions.push(Action::SearchNow);
        }
        if !self.search.is_empty() {
            let x = Rect::from_center_size(pos2(field.right() - 36.0, field.center().y), vec2(48.0, 48.0));
            if widgets::icon_button(ui, x, "search_clear", Icon::Close, 0.46, false, true).on_hover_text("Clear the search").clicked() {
                self.search.clear();
                self.focus_search(&ctx);
            }
        }

        // Source tabs.
        let tabs = [
            (SearchTab::Online(Source::YouTube), "YouTube Music"),
            (SearchTab::Online(Source::SoundCloud), "SoundCloud"),
            (SearchTab::Library, "Your library"),
        ];
        let mut x = left;
        for (tab, label) in tabs {
            let w = theme::line(ui, label, theme::semibold(15.0), TEXT, 200.0).size().x + 38.0;
            let r = Rect::from_min_size(pos2(x, field.bottom() + 12.0), vec2(w, 46.0));
            if widgets::pill(ui, r, ("search_tab", label), label, theme::semibold(15.0), self.search_tab == tab).clicked() {
                self.actions.push(Action::SetSearchTab(tab));
            }
            x = r.right() + 8.0;
        }

        let top = field.bottom() + 76.0;
        let bottom = full.bottom() - PAGE_BOTTOM;
        if q.is_empty() {
            theme::text(ui.painter(), pos2(left + 16.0, top + 14.0), Align2::LEFT_CENTER, "Recent", theme::bold(26.0), TEXT);
            if self.store.recent_searches.is_empty() {
                theme::text(ui.painter(), pos2(left + 16.0, top + 52.0), Align2::LEFT_CENTER, "Searches you make show up here.", theme::semibold(15.0), DIM);
            } else {
                self.recent_chips(ui, Rect::from_min_max(pos2(left, top + 42.0), pos2(right, bottom)));
            }
            return;
        }
        let chips = !self.store.recent_searches.is_empty();
        let body = Rect::from_min_max(pos2(left, top), pos2(right, bottom - if chips { 64.0 } else { 0.0 }));
        if chips {
            let row = Rect::from_min_max(pos2(left, bottom - 46.0), pos2(right, bottom));
            theme::text(ui.painter(), pos2(row.left() + 16.0, row.top() + 22.0), Align2::LEFT_CENTER, "Recent", theme::semibold(16.0), TEXT);
            self.recent_chips(ui, row.with_min_x(row.left() + 84.0));
        }

        let status = match self.search_tab {
            SearchTab::Library if results.is_empty() => Some("No songs in your library match.".to_string()),
            SearchTab::Library => None,
            SearchTab::Online(src) => match self.online.get(&src) {
                Some(SearchState::Loading) => Some(format!("Searching {}\u{2026}", src.label())),
                Some(SearchState::Failed(e)) => Some(format!("{} search failed: {e}", src.label())),
                Some(SearchState::Done(l)) if l.is_empty() => Some("No results.".to_string()),
                None => Some("Searching\u{2026}".to_string()),
                _ => None,
            },
        };
        if let Some(st) = status {
            ui.painter().rect_filled(body, 32, theme::alpha(theme::surface(theme::CARD, 0), 0.92));
            let mut job = egui::text::LayoutJob::single_section(st, theme::format(theme::semibold(17.0), SOFT));
            job.wrap.max_width = body.width() - 80.0;
            let g = ui.painter().layout_job(job);
            ui.painter().galley(body.center() - g.size() / 2.0, g, SOFT);
            return;
        }

        let split = body.left() + (body.width() * 0.395).clamp(280.0, 520.0);
        self.top_result(ui, Rect::from_min_max(body.min, pos2(split, body.bottom())), &results);
        let list = Rect::from_min_max(pos2(split + 14.0, body.top()), body.max);
        ui.painter().rect_filled(list, 32, theme::alpha(theme::surface(theme::CARD, 0), 0.92));
        let inner = list.shrink(10.0);
        let mut child = ui.new_child(UiBuilder::new().max_rect(inner));
        child.set_clip_rect(inner);
        egui::ScrollArea::vertical().id_salt(("search_list", &q)).auto_shrink([false, false]).show_viewport(&mut child, |ui, viewport| {
            ui.set_height(results.len() as f32 * ROW_H);
            let o = ui.min_rect().min;
            let first = (viewport.top() / ROW_H).floor().max(0.0) as usize;
            let last = ((viewport.bottom() / ROW_H).ceil().max(0.0) as usize).min(results.len());
            for (i, &song) in results.iter().enumerate().take(last).skip(first) {
                let r = Rect::from_min_size(pos2(o.x, o.y + i as f32 * ROW_H), vec2(inner.width(), ROW_H));
                self.search_row(ui, r, i, song, &results);
            }
        });
    }

    fn play_result(&mut self, list: &[usize], i: usize) {
        if self.current() == Some(list[i]) {
            self.actions.push(Action::TogglePlay);
            return;
        }
        let q = self.search.trim().to_string();
        self.store.push_search(&q);
        // Other results only share a word with the search. Autoplay follows with songs like this one.
        let alone = self.search_tab != SearchTab::Library && self.store.prefs.autoplay && self.repeat == Repeat::Off;
        self.actions.push(if alone { Action::PlayList(vec![list[i]], 0) } else { Action::PlayList(list.to_vec(), i) });
    }

    fn top_result(&mut self, ui: &mut Ui, r: Rect, results: &[usize]) {
        let ctx = ui.ctx().clone();
        let song = results[0];
        let resp = ui.interact(r, Id::unique("top_result"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let p = ui.painter().clone();
        p.rect_filled(r, 32, theme::TRACK);
        let uv = art::crop(r.size(), 0.3);
        let image = |tex: egui::TextureId, a: f32| {
            p.add(egui::epaint::RectShape::filled(r, 32, Color32::from_white_alpha((a * 255.0) as u8)).with_texture(tex, uv));
        };
        if let Some(c) = self.cover(&ctx, song) {
            image(c.texture.id(), 1.0);
        }
        if let Some((tex, fade)) = self.big_cover(&ctx, song) {
            image(tex.id(), fade);
        }
        art::shade(&p, r, 32, Color32::from_rgba_unmultiplied(8, 7, 10, 240), Side::Bottom, 0.72);

        let t = self.songs[song].clone();
        let x = r.left() + 24.0;
        let w = r.width() - 24.0 - 20.0 - 64.0 - 16.0;
        let soft = Color32::from_rgb(0xDC, 0xD8, 0xE0);
        let g = theme::line(ui, widgets::display_or(&t.artist, "Unknown artist"), theme::semibold(16.0), soft, w);
        p.galley(pos2(x, r.bottom() - 42.0), g, soft);
        let g = theme::fit(ui, &t.title, theme::bold, 54.0, 24.0, TEXT, w);
        let title_top = r.bottom() - 44.0 - g.size().y;
        p.galley(pos2(x - 2.0, title_top), g, TEXT);
        theme::text(&p, pos2(x, title_top - 8.0), Align2::LEFT_CENTER, "Top result", theme::semibold(14.0), soft);
        let play = Rect::from_min_size(r.right_bottom() - vec2(84.0, 84.0), vec2(64.0, 64.0));
        let here = self.current() == Some(song);
        let clicked = widgets::play_button(ui, play, "top_play", here && self.is_playing(), here && self.is_loading(), true).clicked();
        resp.context_menu(|ui| self.song_menu(ui, song, None));
        if clicked || resp.clicked() {
            self.play_result(results, 0);
        }
    }

    fn search_row(&mut self, ui: &mut Ui, r: Rect, i: usize, song: usize, list: &[usize]) {
        let ctx = ui.ctx().clone();
        let resp = widgets::area_button(ui, r.shrink2(vec2(0.0, 1.0)), ("search_hit", i), 20, Color32::TRANSPARENT, white(0.06));
        let cy = r.center().y;
        let thumb = Rect::from_min_size(pos2(r.left() + 8.0, cy - 23.0), vec2(46.0, 46.0));
        let cover = self.cover(&ctx, song);
        widgets::paint_cover(ui, thumb, cover.as_ref(), 14);
        let t = &self.songs[song];
        let x = thumb.right() + 13.0;
        let w = r.right() - 150.0 - x;
        let color = if self.current() == Some(song) { theme::accent() } else { TEXT };
        let g = theme::line(ui, &t.title, theme::semibold(16.0), color, w);
        ui.painter().galley(pos2(x, cy - 20.0), g, color);
        let g = theme::line(ui, widgets::display_or(&t.artist, "Unknown artist"), theme::semibold(13.0), DIM, w);
        ui.painter().galley(pos2(x, cy + 2.0), g, DIM);
        let dur = t.duration.map(|d| widgets::fmt_time(d.as_secs_f32())).unwrap_or_default();
        theme::text(ui.painter(), pos2(r.right() - 10.0, cy), Align2::RIGHT_CENTER, dur, theme::semibold(13.0), DIM);
        self.heart_button(ui, Rect::from_center_size(pos2(r.right() - 118.0, cy), vec2(40.0, 40.0)), &format!("search_heart{i}"), song);
        let more = Rect::from_center_size(pos2(r.right() - 76.0, cy), vec2(40.0, 40.0));
        let more = widgets::icon_button(ui, more, ("search_more", i), Icon::More, 0.48, false, true).on_hover_text("More");
        egui::Popup::menu(&more).frame(widgets::menu_frame()).show(|ui| self.song_menu(ui, song, None));
        resp.context_menu(|ui| self.song_menu(ui, song, None));
        if resp.clicked() {
            self.play_result(list, i);
        }
    }

    /// Earlier searches as pills, as many as fit in `area`, then Clear.
    fn recent_chips(&mut self, ui: &mut Ui, area: Rect) {
        let font = theme::semibold(15.0);
        let clear_w = 66.0;
        let (mut x, mut y) = (area.left(), area.top());
        for (i, q) in self.store.recent_searches.clone().iter().enumerate() {
            let g = theme::line(ui, q, font.clone(), TEXT, 260.0);
            let w = g.size().x + 34.0;
            if x + w + clear_w > area.right() {
                if y + 2.0 * 44.0 + 8.0 > area.bottom() {
                    break;
                }
                x = area.left();
                y += 52.0;
            }
            let r = Rect::from_min_size(pos2(x, y), vec2(w, 44.0));
            let resp = widgets::area_button(ui, r, ("recent_q", i), 22, theme::card(), theme::TRACK);
            ui.painter().galley(r.center() - g.size() / 2.0, g, TEXT);
            if resp.clicked() {
                self.search = q.clone();
                self.actions.push(Action::SearchNow);
            }
            x = r.right() + 8.0;
        }
        let r = Rect::from_min_size(pos2(x, y), vec2(clear_w, 44.0));
        let resp = ui.interact(r, Id::unique("recent_clear"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        theme::text(ui.painter(), r.center(), Align2::CENTER_CENTER, "Clear", font, if resp.hovered() { TEXT } else { DIM });
        if resp.clicked() {
            self.store.recent_searches.clear();
            self.actions.push(Action::Save);
        }
    }
}
