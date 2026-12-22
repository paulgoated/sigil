//! Floating layers, as in Riff: the search overlay, the Audio popup above the player
//! bar, and the Settings dialog.

use eframe::egui::{self, Align, Align2, Color32, CursorIcon, Id, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

use crate::app::{Action, AudioTab, Overlay, SigilApp, SearchState, SearchTab, Sleep};
use crate::fx::{EQ_FREQS, FxSettings, PRESETS};
use crate::icons::{self, Icon};
use crate::library::Source;
use crate::theme::{self, ON_SURFACE, white};
use crate::tools;
use crate::updater::{self, State};
use crate::widgets::{self, DIM};

const CARD: Color32 = Color32::from_rgb(0x16, 0x16, 0x17);
const FIELD: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x1F);
const POPUP: Color32 = Color32::from_rgb(0x19, 0x19, 0x1A);
const ITEM: Color32 = Color32::from_rgb(0x22, 0x22, 0x24);

const SEARCH_ROW: f32 = 52.0;
const RECENT_ROW: f32 = 40.0;

impl SigilApp {
    pub fn overlay_ui(&mut self, ctx: &egui::Context, full: Rect) {
        match self.overlay {
            Overlay::None => {}
            Overlay::Search => self.search_overlay(ctx, full),
            Overlay::Audio => self.audio_popup(ctx, full),
            Overlay::Settings => self.settings_dialog(ctx, full),
        }
    }

    pub fn toggle_overlay(&mut self, o: Overlay) {
        self.overlay = if self.overlay == o { Overlay::None } else { o };
    }

    // ----------------------------------------------------------------- search

    fn search_overlay(&mut self, ctx: &egui::Context, full: Rect) {
        let w = 520.0_f32.min(full.width() - 40.0);
        let field = Rect::from_min_size(pos2(full.center().x - w / 2.0, full.top() + 112.0), vec2(w, 42.0));
        let q = self.search.trim().to_string();

        // What the card lists: recent searches, or results for the selected source.
        let results = if q.is_empty() { Vec::new() } else { self.search_results() };
        let status = match self.search_tab {
            _ if q.is_empty() => None,
            SearchTab::Library if results.is_empty() => Some("No songs in your library match.".to_string()),
            SearchTab::Library => None,
            SearchTab::Online(src) => match self.online.get(&src) {
                Some(SearchState::Loading) => Some(format!("Searching {}\u{2026}", src.label())),
                Some(SearchState::Failed(e)) => Some(format!("{} search failed: {e}", src.label())),
                Some(SearchState::Done(l)) if l.is_empty() => Some("No results.".to_string()),
                None => Some("Press Enter to search".to_string()),
                _ => None,
            },
        };
        let content_h = if q.is_empty() {
            34.0 + self.store.recent_searches.len().max(1) as f32 * RECENT_ROW + 8.0
        } else if let Some(_) = &status {
            44.0 + 60.0
        } else {
            44.0 + 26.0 + results.len() as f32 * SEARCH_ROW + 8.0
        };
        let card_top = field.bottom() + 8.0;
        let max_h = (full.bottom() - 150.0 - card_top).max(160.0);
        let card = Rect::from_min_size(pos2(field.left(), card_top), vec2(w, content_h.min(max_h) + 12.0));

        let mut close = false;
        egui::Area::new(Id::unique("search_overlay")).fixed_pos(full.min).order(egui::Order::Foreground).show(ctx, |ui| {
            let (bg, resp) = ui.allocate_exact_size(full.size(), Sense::click());
            ui.painter().rect_filled(bg, 0, Color32::from_black_alpha(165));
            if resp.clicked() {
                close = true;
            }

            // Search field.
            ui.painter().rect_filled(field, 12, FIELD);
            ui.painter().rect_stroke(field, 12, Stroke::new(1.0, white(0.10)), StrokeKind::Inside);
            icons::paint(ui.painter(), Rect::from_center_size(pos2(field.left() + 21.0, field.center().y), vec2(17.0, 17.0)), Icon::Search, DIM);
            let input = Rect::from_min_max(pos2(field.left() + 40.0, field.top()), pos2(field.right() - 40.0, field.bottom()));
            let mut child = ui.new_child(UiBuilder::new().max_rect(input).layout(Layout::left_to_right(Align::Center)));
            let r = child.add(
                egui::TextEdit::singleline(&mut self.search)
                    .id(Id::unique("search"))
                    .frame(egui::Frame::NONE)
                    .font(theme::regular(16.0))
                    .text_color(ON_SURFACE)
                    .hint_text(RichText::new("Search tracks, artists, or albums...").color(DIM))
                    .desired_width(input.width()),
            );
            if !r.has_focus() {
                r.request_focus();
            }
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) && !q.is_empty() {
                self.actions.push(Action::SearchNow);
            }
            if !self.search.is_empty() {
                let x = Rect::from_center_size(pos2(field.right() - 21.0, field.center().y), vec2(24.0, 24.0));
                if widgets::icon_button(ui, x, "search_clear", Icon::Close, 0.8, false, true).on_hover_text("Clear").clicked() {
                    self.search.clear();
                }
            }

            // Results card.
            ui.painter().rect_filled(card, 14, CARD);
            ui.painter().rect_stroke(card, 14, Stroke::new(1.0, white(0.06)), StrokeKind::Inside);
            let inner = card.shrink2(vec2(8.0, 6.0));
            let mut child = ui.new_child(UiBuilder::new().max_rect(inner));
            child.set_clip_rect(inner);
            egui::ScrollArea::vertical().id_salt("search_card").auto_shrink([false, false]).show_viewport(&mut child, |ui, viewport| {
                ui.set_height(content_h);
                let o = ui.min_rect().min;
                let w = inner.width();
                if q.is_empty() {
                    self.recent_list(ui, o, w);
                } else {
                    self.search_chips(ui, o, w);
                    if let Some(st) = &status {
                        ui.painter().text(pos2(o.x + w / 2.0, o.y + 80.0), Align2::CENTER_CENTER, st, theme::regular(14.0), DIM);
                    } else {
                        let label = if self.search_tab == SearchTab::Library { "IN YOUR LIBRARY" } else { "SONGS" };
                        ui.painter().text(pos2(o.x + 10.0, o.y + 56.0), Align2::LEFT_CENTER, label, theme::semibold(11.5), DIM);
                        let top = o.y + 70.0;
                        for (i, &song) in results.iter().enumerate() {
                            let y = top + i as f32 * SEARCH_ROW;
                            if y + SEARCH_ROW < o.y + viewport.top() || y > o.y + viewport.bottom() {
                                continue;
                            }
                            let r = Rect::from_min_size(pos2(o.x, y), vec2(w, SEARCH_ROW));
                            if self.search_row(ui, r, i, song, &results) {
                                close = true;
                            }
                        }
                    }
                }
            });
        });
        if close {
            self.overlay = crate::app::Overlay::None;
            ctx.memory_mut(|m| m.request_focus(Id::NULL));
        }
    }

    fn recent_list(&mut self, ui: &mut Ui, o: egui::Pos2, w: f32) {
        let p = ui.painter().clone();
        if self.store.recent_searches.is_empty() {
            p.text(pos2(o.x + 10.0, o.y + 18.0), Align2::LEFT_CENTER, "Search YouTube Music, SoundCloud or your library", theme::regular(13.5), DIM);
            return;
        }
        p.text(pos2(o.x + 10.0, o.y + 18.0), Align2::LEFT_CENTER, "Recent searches", theme::semibold(13.0), DIM);
        let clear = Rect::from_min_size(pos2(o.x + w - 52.0, o.y + 6.0), vec2(48.0, 24.0));
        let resp = ui.interact(clear, Id::unique("recent_clear"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        p.text(clear.center(), Align2::CENTER_CENTER, "Clear", theme::regular(12.5), if resp.hovered() { Color32::WHITE } else { DIM });
        if resp.clicked() {
            self.store.recent_searches.clear();
            self.actions.push(Action::Save);
        }
        for (i, q) in self.store.recent_searches.clone().iter().enumerate() {
            let r = Rect::from_min_size(pos2(o.x, o.y + 34.0 + i as f32 * RECENT_ROW), vec2(w, RECENT_ROW));
            let resp = ui.interact(r, Id::unique(("recent_q", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            if resp.hovered() {
                p.rect_filled(r, 8, white(0.05));
            }
            icons::paint(&p, Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), vec2(15.0, 15.0)), Icon::Clock, DIM);
            let g = theme::line(ui, q, theme::regular(14.5), ON_SURFACE, w - 60.0);
            p.galley(pos2(r.left() + 38.0, r.center().y - g.size().y / 2.0), g, ON_SURFACE);
            if resp.clicked() {
                self.search = q.clone();
                self.actions.push(Action::SearchNow);
            }
        }
    }

    fn search_chips(&mut self, ui: &mut Ui, o: egui::Pos2, _w: f32) {
        let tabs = [
            (SearchTab::Online(Source::YouTube), "YouTube Music"),
            (SearchTab::Online(Source::SoundCloud), "SoundCloud"),
            (SearchTab::Library, "Your Library"),
        ];
        let mut x = o.x + 6.0;
        for (tab, label) in tabs {
            let g = theme::line(ui, label, theme::semibold(12.5), Color32::WHITE, 200.0);
            let r = Rect::from_min_size(pos2(x, o.y + 8.0), vec2(g.size().x + 22.0, 26.0));
            if widgets::pill(ui, r, ("search_chip", label), label, theme::semibold(12.5), self.search_tab == tab).clicked() {
                self.actions.push(Action::SetSearchTab(tab));
            }
            x = r.right() + 6.0;
        }
    }

    /// One search result; returns true when it was played (the overlay then closes).
    fn search_row(&mut self, ui: &mut Ui, r: Rect, i: usize, song: usize, list: &[usize]) -> bool {
        let ctx = ui.ctx().clone();
        let resp = ui.interact(r, Id::unique(("search_hit", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        if resp.hovered() {
            ui.painter().rect_filled(r, 8, white(0.05));
        }
        let thumb = Rect::from_min_size(pos2(r.left() + 8.0, r.center().y - 19.0), vec2(38.0, 38.0));
        let cover = self.cover(&ctx, song);
        widgets::paint_cover(ui, thumb, cover.as_ref(), 4);
        let t = self.songs[song].clone();
        let x = thumb.right() + 12.0;
        let tw = r.right() - 64.0 - x;
        let g = theme::line(ui, &t.title, theme::semibold(14.5), Color32::WHITE, tw);
        ui.painter().galley(pos2(x, r.center().y - 18.0), g, Color32::WHITE);
        let sub = format!("Song \u{2022} {}", widgets::display_or(&t.artist, "Unknown artist"));
        let g = theme::line(ui, &sub, theme::regular(12.5), DIM, tw);
        ui.painter().galley(pos2(x, r.center().y + 2.0), g, DIM);
        let dur = t.duration.map(|d| widgets::fmt_time(d.as_secs_f32())).unwrap_or_default();
        ui.painter().text(pos2(r.right() - 14.0, r.center().y), Align2::RIGHT_CENTER, dur, theme::regular(12.5), DIM);

        resp.context_menu(|ui| self.song_menu(ui, song, None));
        if resp.clicked() {
            let q = self.search.trim().to_string();
            self.store.push_search(&q);
            self.actions.push(Action::Save);
            self.actions.push(Action::PlayList(list.to_vec(), i));
            return true;
        }
        false
    }

    // ------------------------------------------------------------------ audio

    fn audio_popup(&mut self, ctx: &egui::Context, full: Rect) {
        let w = 336.0;
        let tab = self.audio_tab;
        let mut s = self.store.fx.clone();
        let before = s.clone();
        let chips = chip_layout(ctx, &self.preset_names(), w - 28.0);
        let content_h = match tab {
            AudioTab::Tempo => 398.0,
            AudioTab::Effects => 4.0 * 72.0 + 34.0 + chips.1,
            AudioTab::Eq => 250.0,
            AudioTab::Enhance => 56.0 + if s.clear { 3.0 * 72.0 } else { 0.0 },
            AudioTab::Sleep => 258.0,
        };
        // Fixed height like Riff, so the tab row stays put; taller tabs scroll.
        let h = (52.0 + 398.0 + 12.0_f32).min(full.height() - crate::app::BOTTOM_BAR_H - 60.0);
        let bottom = full.bottom() - crate::app::BOTTOM_BAR_H - 2.0;
        let rect = Rect::from_min_size(pos2(full.right() - 44.0 - w, bottom - h), vec2(w, h));

        // A press anywhere else closes it (the buttons that toggle it are excluded).
        if let Some(p) = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }) {
            if !rect.contains(p) && !self.audio_toggles.iter().any(|r| r.contains(p)) {
                self.overlay = Overlay::None;
                return;
            }
        }

        let mut commit = false;
        egui::Area::new(Id::unique("audio_popup")).fixed_pos(rect.min).order(egui::Order::Foreground).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(rect.size(), Sense::click());
            let p = ui.painter().clone();
            p.add(egui::epaint::RectShape::filled(rect, 18, POPUP).with_blur_width(0.0));
            p.rect_stroke(rect, 18, Stroke::new(1.0, white(0.08)), StrokeKind::Inside);

            // Tab icons.
            let tabs = [
                (Some(AudioTab::Enhance), Icon::Sparkle, "Enhancer"),
                (Some(AudioTab::Tempo), Icon::Gauge, "Speed & Pitch"),
                (Some(AudioTab::Effects), Icon::Wave, "Audio FX"),
                (Some(AudioTab::Eq), Icon::Sliders, "Equalizer"),
                (Some(AudioTab::Sleep), Icon::Moon, "Sleep timer"),
                (None, Icon::Reset, "Reset audio settings"),
            ];
            let tw = (w - 24.0) / tabs.len() as f32;
            for (i, (t, icon, name)) in tabs.iter().enumerate() {
                let r = Rect::from_center_size(pos2(rect.left() + 12.0 + tw * (i as f32 + 0.5), rect.top() + 26.0), vec2(tw - 8.0, 32.0));
                let on = *t == Some(tab);
                let resp = ui.interact(r, Id::unique(("audio_tab", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(*name);
                if on {
                    p.rect_filled(r, 10, white(0.12));
                } else if resp.hovered() {
                    p.rect_filled(r, 10, white(0.06));
                }
                icons::paint(&p, Rect::from_center_size(r.center(), vec2(18.0, 18.0)), *icon, if on || resp.hovered() { Color32::WHITE } else { DIM });
                if resp.clicked() {
                    match t {
                        Some(t) => self.audio_tab = *t,
                        None => {
                            s = FxSettings::default();
                            commit = true;
                        }
                    }
                }
            }

            let view = Rect::from_min_max(pos2(rect.left() + 14.0, rect.top() + 52.0), pos2(rect.right() - 6.0, rect.bottom() - 10.0));
            let mut child = ui.new_child(UiBuilder::new().max_rect(view));
            child.set_clip_rect(view);
            egui::ScrollArea::vertical().id_salt(("audio_body", tab as u8)).auto_shrink([false, false]).show(&mut child, |ui| {
                let (body, _) = ui.allocate_exact_size(vec2(w - 28.0, content_h), Sense::hover());
                match tab {
                    AudioTab::Tempo => commit |= tempo_tab(ui, body, &mut s),
                    AudioTab::Effects => commit |= self.effects_tab(ui, body, &mut s, &chips),
                    AudioTab::Eq => commit |= eq_tab(ui, body, &mut s),
                    AudioTab::Enhance => commit |= enhance_tab(ui, body, &mut s),
                    AudioTab::Sleep => self.sleep_tab(ui, body),
                }
            });
        });

        if s != before || commit {
            if s != before && !s.preset.starts_with("custom:") && PRESETS.iter().all(|p| FxSettings::preset(p.id) != s) {
                s.preset = String::new();
            }
            self.actions.push(Action::SetFx(s, commit));
        }
    }

    fn preset_names(&self) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = PRESETS.iter().map(|p| (p.id.to_string(), p.name.to_string())).collect();
        v.extend(self.store.custom_presets.iter().map(|(n, _)| (format!("custom:{n}"), n.clone())));
        v
    }

    fn effects_tab(&mut self, ui: &mut Ui, body: Rect, s: &mut FxSettings, chips: &(Vec<Rect>, f32)) -> bool {
        let mut commit = false;
        let mut y = body.top();
        for (name, v) in [("Reverb", &mut s.reverb), ("Distortion", &mut s.distortion), ("Echo", &mut s.echo), ("8D audio", &mut s.spatial)] {
            let card = Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), 64.0));
            commit |= value_card(ui, card, name, v, 0.0, 100.0, |v| format!("{v:.0}%"));
            y += 72.0;
        }
        ui.painter().text(pos2(body.left() + 2.0, y + 12.0), Align2::LEFT_CENTER, "Presets", theme::semibold(13.5), ON_SURFACE);
        let save = Rect::from_min_size(pos2(body.right() - 64.0, y), vec2(64.0, 24.0));
        if widgets::pill(ui, save, "fx_save", "Save", theme::semibold(12.0), false).on_hover_text("Save these settings as a preset").clicked() {
            let name = format!("Custom {}", self.store.custom_presets.len() + 1);
            let mut p = s.clone();
            p.preset = format!("custom:{name}");
            self.store.custom_presets.push((name, p.clone()));
            *s = p;
            commit = true;
        }
        let origin = pos2(body.left(), y + 34.0);
        for ((id, name), r) in self.preset_names().iter().zip(&chips.0) {
            let r = r.translate(origin.to_vec2());
            let resp = widgets::pill(ui, r, ("preset", id.as_str()), name, theme::semibold(12.5), &s.preset == id);
            if resp.clicked() {
                *s = match id.strip_prefix("custom:") {
                    Some(n) => {
                        let mut p = self.store.custom_presets.iter().find(|(m, _)| m == n).map(|(_, p)| p.clone()).unwrap_or_default();
                        p.preset = id.clone();
                        p
                    }
                    None => FxSettings::preset(id),
                };
                commit = true;
            }
            if id.starts_with("custom:") {
                let id = id.clone();
                resp.context_menu(|ui| {
                    if ui.button("Delete preset").clicked() {
                        self.store.custom_presets.retain(|(n, _)| format!("custom:{n}") != id);
                        self.actions.push(Action::Save);
                    }
                });
            }
        }
        commit
    }

    fn sleep_tab(&mut self, ui: &mut Ui, body: Rect) {
        let now = ui.input(|i| i.time);
        let p = ui.painter().clone();
        let card = Rect::from_min_size(body.min, vec2(body.width(), 246.0));
        p.rect_filled(card, 14, ITEM);

        let (left, frac) = match self.sleep {
            Some(sl) if sl.track_end => ("Track end".to_string(), 1.0),
            Some(sl) => {
                let rem = (sl.until - now).max(0.0);
                (format!("{:02}:{:02}", (rem / 60.0) as u32, rem as u32 % 60), (rem / sl.total.max(1.0)) as f32)
            }
            None => ("00:00".to_string(), 0.0),
        };
        p.text(pos2(card.left() + 16.0, card.top() + 30.0), Align2::LEFT_CENTER, left, theme::bold(28.0), Color32::WHITE);
        let bar = Rect::from_min_max(pos2(card.left() + 160.0, card.top() + 28.0), pos2(card.right() - 16.0, card.top() + 33.0));
        p.rect_filled(bar, 3, white(0.12));
        p.rect_filled(Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * frac.clamp(0.0, 1.0), bar.bottom())), 3, Color32::WHITE);

        let opts: [(Option<u32>, &str); 6] = [(Some(15), "15"), (Some(30), "30"), (Some(45), "45"), (Some(60), "60"), (Some(90), "90"), (None, "")];
        let cw = (card.width() - 32.0 - 16.0) / 3.0;
        for (i, (mins, label)) in opts.iter().enumerate() {
            let r = Rect::from_min_size(pos2(card.left() + 16.0 + (i % 3) as f32 * (cw + 8.0), card.top() + 60.0 + (i / 3) as f32 * 62.0), vec2(cw, 54.0));
            let on = match (self.sleep, mins) {
                (Some(sl), None) => sl.track_end,
                (Some(sl), Some(m)) => !sl.track_end && (sl.total - *m as f64 * 60.0).abs() < 1.0,
                _ => false,
            };
            let (fill, text) = if on { (Color32::from_rgb(0xE6, 0xE6, 0xE8), Color32::BLACK) } else { (white(0.06), Color32::WHITE) };
            let resp = widgets::area_button(ui, r, ("sleep", i), 12, fill, if on { fill } else { white(0.11) });
            match mins {
                Some(_) => {
                    p.text(r.center() - vec2(0.0, 7.0), Align2::CENTER_CENTER, *label, theme::bold(18.0), text);
                    p.text(r.center() + vec2(0.0, 13.0), Align2::CENTER_CENTER, "min", theme::regular(11.5), if on { text } else { DIM });
                }
                None => {
                    icons::paint(&p, Rect::from_center_size(r.center() - vec2(0.0, 7.0), vec2(16.0, 16.0)), Icon::Note, text);
                    p.text(r.center() + vec2(0.0, 13.0), Align2::CENTER_CENTER, "Track end", theme::regular(11.5), if on { text } else { DIM });
                }
            }
            if resp.clicked() {
                self.sleep = Some(match mins {
                    Some(m) => Sleep { until: now + *m as f64 * 60.0, total: *m as f64 * 60.0, track_end: false },
                    None => Sleep { until: 0.0, total: 0.0, track_end: true },
                });
            }
        }

        let by = card.bottom() - 30.0;
        let stop = Rect::from_center_size(pos2(card.left() + 36.0, by), vec2(40.0, 40.0));
        let resp = ui.interact(stop, Id::unique("sleep_off"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Turn off timer");
        p.circle_filled(stop.center(), 20.0, if resp.hovered() { white(0.16) } else { white(0.08) });
        p.rect_filled(Rect::from_center_size(stop.center(), vec2(11.0, 11.0)), 2, Color32::WHITE);
        if resp.clicked() {
            self.sleep = None;
        }
        let add = Rect::from_min_size(pos2(stop.right() + 10.0, by - 20.0), vec2(74.0, 40.0));
        let enabled = self.sleep.is_some_and(|s| !s.track_end);
        if widgets::pill(ui, add, "sleep_add", "+ 5m", theme::semibold(14.0), false).on_hover_text("Add 5 minutes").clicked() {
            match &mut self.sleep {
                Some(sl) if enabled => {
                    sl.until += 300.0;
                    sl.total += 300.0;
                }
                _ => self.sleep = Some(Sleep { until: now + 300.0, total: 300.0, track_end: false }),
            }
        }
    }

    // --------------------------------------------------------------- settings

    fn settings_dialog(&mut self, ctx: &egui::Context, full: Rect) {
        let size = vec2((full.width() - 120.0).min(1000.0), (full.height() - 140.0).min(665.0));
        let card = Rect::from_center_size(full.center() - vec2(0.0, 20.0), size);
        let mut close = false;
        let mut changed = false;
        egui::Area::new(Id::unique("settings_dialog")).fixed_pos(full.min).order(egui::Order::Foreground).show(ctx, |ui| {
            let (bg, resp) = ui.allocate_exact_size(full.size(), Sense::click());
            ui.painter().rect_filled(bg, 0, Color32::from_black_alpha(170));
            if resp.clicked() && !ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| card.contains(p)) {
                close = true;
            }
            let p = ui.painter().clone();
            p.rect_filled(card, 18, CARD);
            p.rect_stroke(card, 18, Stroke::new(1.0, white(0.07)), StrokeKind::Inside);
            ui.interact(card, Id::unique("settings_card"), Sense::click());

            // Navigation.
            let nav = Rect::from_min_size(card.min + vec2(12.0, 16.0), vec2(186.0, card.height() - 32.0));
            let sections = [
                (Icon::Settings, "Interface"),
                (Icon::Sparkle, "Theme"),
                (Icon::Note, "Tracks"),
                (Icon::Wave, "Integrations"),
                (Icon::Disk, "Storage"),
                (Icon::Sliders, "Advanced"),
                (Icon::LibraryBox, "About"),
            ];
            for (i, (icon, name)) in sections.iter().enumerate() {
                let r = Rect::from_min_size(pos2(nav.left(), nav.top() + i as f32 * 38.0), vec2(nav.width(), 34.0));
                let on = self.settings_tab == i;
                let resp = ui.interact(r, Id::unique(("settings_nav", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                if on {
                    p.rect_filled(r, 9, white(0.11));
                } else if resp.hovered() {
                    p.rect_filled(r, 9, white(0.05));
                }
                let c = if on { Color32::WHITE } else { ON_SURFACE };
                icons::paint(&p, Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), vec2(16.0, 16.0)), *icon, c);
                p.text(pos2(r.left() + 40.0, r.center().y), Align2::LEFT_CENTER, *name, theme::semibold(14.0), c);
                if *name == "About" && matches!(self.update, State::Available(_) | State::Installed(_)) {
                    p.circle_filled(pos2(r.right() - 16.0, r.center().y), 4.0, theme::accent());
                }
                if resp.clicked() {
                    self.settings_tab = i;
                }
            }

            // Close button with the ESC hint.
            let x = Rect::from_center_size(pos2(card.right() - 32.0, card.top() + 34.0), vec2(34.0, 34.0));
            let resp = ui.interact(x, Id::unique("settings_close"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            p.circle_stroke(x.center(), 16.0, Stroke::new(1.2, if resp.hovered() { Color32::WHITE } else { white(0.4) }));
            icons::paint(&p, x.shrink(8.0), Icon::Close, Color32::WHITE);
            p.text(pos2(x.center().x, x.bottom() + 9.0), Align2::CENTER_CENTER, "ESC", theme::semibold(9.5), DIM);
            if resp.clicked() {
                close = true;
            }

            let content = Rect::from_min_max(pos2(nav.right() + 28.0, card.top() + 20.0), pos2(card.right() - 70.0, card.bottom() - 16.0));
            let mut child = ui.new_child(UiBuilder::new().max_rect(content));
            child.set_clip_rect(content);
            egui::ScrollArea::vertical().id_salt(("settings_body", self.settings_tab)).auto_shrink([false, false]).show(&mut child, |ui| {
                ui.spacing_mut().item_spacing = vec2(10.0, 8.0);
                ui.set_width(content.width() - 12.0);
                changed |= self.settings_section(ui);
                ui.add_space(20.0);
            });
        });
        if close {
            self.overlay = Overlay::None;
        }
        if changed {
            self.actions.push(Action::Save);
        }
    }

    fn settings_section(&mut self, ui: &mut Ui) -> bool {
        let mut changed = false;
        match self.settings_tab {
            0 => {
                let p = &mut self.store.prefs;
                changed |= slider_row(ui, "UI scale", "Makes everything bigger or smaller.", &mut p.ui_scale, 0.75, 1.5, 0.05, |v| format!("{:.0}%", v * 100.0));
                changed |= toggle_row(ui, "Auto-hide timeline timestamps", "Show the current time and duration only while the pointer is over the progress bar.", &mut flip(&mut p.always_show_times));
                changed |= toggle_row(ui, "Home button next to searchbar", "Show the round Home button left of the search bar.", &mut p.home_button);
                changed |= toggle_row(ui, "Play/Pause button background", "Draw the play button as a white circle.", &mut p.play_button_bg);
                changed |= choice_row(ui, "Now Playing title alignment", &["Left", "Center"], &mut p.np_title_center);
                changed |= toggle_row(ui, "No-Hand cursor", "Keep the normal arrow over buttons instead of a pointing hand.", &mut p.no_hand_cursor);
                changed |= toggle_row(ui, "Show wave visualizer in bottom bar", "The wave behind the player bar moves with the music.", &mut p.bar_wave);
                changed |= toggle_row(ui, "Show visualizer in Now Playing panel", "Spectrum bars over the cover in Now Playing and on the lyrics page.", &mut self.store.visualizer);
                changed |= toggle_row(ui, "Show track credits & audio source", "Credits and album under the cover in Now Playing.", &mut self.store.prefs.show_credits);
                changed |= toggle_row(ui, "Reduce motion", "Turn off animations; feels snappier on slow PCs.", &mut self.store.prefs.reduce_motion);
            }
            1 => {
                changed |= choice_row(ui, "Theme mode", &["Black", "Dark"], &mut self.store.dark_bg);
                title(ui, "Accent color", "Used for highlights such as the song that is playing.");
                ui.horizontal_wrapped(|ui| {
                    for (i, (name, color)) in theme::ACCENTS.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
                        ui.painter().circle_filled(r.center(), 13.0, *color);
                        if self.store.accent == i {
                            ui.painter().circle_stroke(r.center(), 16.0, Stroke::new(2.0, Color32::WHITE));
                        }
                        if resp.on_hover_text(*name).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            self.store.accent = i;
                            theme::set_accent(i);
                            changed = true;
                        }
                    }
                });
                changed |= toggle_row(ui, "Blurred cover background", "Tint the lyrics page with the colors of the cover.", &mut self.store.ambient);
                divider(ui);
                changed |= self.custom_themes(ui);
                divider(ui);
                let mut bg = self.store.prefs.background as usize;
                if choice_idx(ui, "App background", &["None", "Mesh gradient", "Picture"], &mut bg) {
                    self.store.prefs.background = bg as u8;
                    if bg == 2 && self.store.prefs.bg_image.is_none() {
                        self.store.prefs.bg_image = pick_picture();
                    }
                    changed = true;
                }
                if bg == 2 {
                    let name = self.store.prefs.bg_image.as_ref().and_then(|p| p.file_name()).map_or("No picture chosen".to_string(), |n| n.to_string_lossy().into_owned());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(name).color(DIM));
                        if ui.button("Choose picture\u{2026}").clicked() {
                            if let Some(p) = pick_picture() {
                                self.store.prefs.bg_image = Some(p);
                                changed = true;
                            }
                        }
                    });
                    ui.add_space(8.0);
                }
                if bg != 0 {
                    changed |= slider_row(ui, "Background dim", "Darken the background so text stays readable.", &mut self.store.prefs.bg_dim, 0.0, 0.9, 0.05, |v| format!("{:.0}%", v * 100.0));
                }
            }
            2 => {
                let p = &mut self.store.prefs;
                changed |= toggle_row(ui, "Show table columns (Album) in Playlists & Liked Songs", "Album column in wide song lists.", &mut p.album_column);
                changed |= toggle_row(ui, "Show track source logo next to artist", "YouTube or SoundCloud mark before the artist name.", &mut p.source_logo);
                changed |= toggle_row(ui, "Show track numbers in lists", "Number the rows of playlists and Liked songs.", &mut p.track_numbers);
                changed |= toggle_row(ui, "Close to tray", "Closing the window keeps Sigil playing in the system tray.", &mut p.close_to_tray);
                if toggle_row(ui, "Global shortcuts", "Media keys and Ctrl+Alt+Space / \u{2190} / \u{2192} work when Sigil is in the background.", &mut p.global_shortcuts) {
                    if let Some(d) = &mut self.desktop {
                        d.set_shortcuts(p.global_shortcuts);
                    }
                    changed = true;
                }
                changed |= toggle_row(ui, "Save sound settings", "Keep speed, pitch, effects and EQ after a restart.", &mut p.save_sound);
                if slider_row(ui, "Crossfade", "Fade one song into the next; 0 turns it off.", &mut p.crossfade, 0.0, 12.0, 1.0, |v| if v < 0.5 { "Off".into() } else { format!("{v:.0} s") }) {
                    if let Some(e) = &self.engine {
                        e.set_crossfade(p.crossfade);
                    }
                    changed = true;
                }
                divider(ui);
                changed |= toggle_row(ui, "Online lyrics lookup", "Find synced lyrics on LRCLIB for every song.", &mut p.lyrics_online);
                changed |= toggle_row(ui, "Translate lyrics", "Show a translation under every lyric line.", &mut p.lyrics_translate);
                let names: Vec<&str> = crate::lyrics::LANGS.iter().map(|l| l.1).collect();
                changed |= choice_wrap(ui, "Translate to", &names, &mut p.translate_to);
                changed |= toggle_row(ui, "Auto-scroll synced lyrics", "Keep the current line in view; off lets you scroll freely.", &mut p.lyrics_autoscroll);
                divider(ui);
                changed |= toggle_row(ui, "Jump back in", "The carousel of recent songs on Home.", &mut p.jump_back_in);
                let was = p.daily_mix;
                changed |= toggle_row(ui, "Daily Mix", "Mixes made every day from the artists you play and like, like on Spotify.", &mut p.daily_mix);
                if !was && self.store.prefs.daily_mix {
                    self.actions.push(Action::RefreshMixes);
                }
                ui.horizontal(|ui| {
                    let label = if self.mix_loading { "Making mixes\u{2026}" } else { "Remake Daily Mixes" };
                    if ui.add_enabled(!self.mix_loading && self.store.prefs.daily_mix, egui::Button::new(label)).clicked() {
                        self.actions.push(Action::RefreshMixes);
                    }
                });
            }
            3 => {
                let mut on = self.store.discord;
                if toggle_row(ui, "Discord RPC", "Show the song you are listening to on your Discord profile.", &mut on) {
                    self.set_discord(on);
                }
                changed |= toggle_row(ui, "Show artist in Discord status", "Off shows only the song title.", &mut self.store.prefs.discord_artist);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Application ID").color(DIM));
                    let r = ui.add(egui::TextEdit::singleline(&mut self.store.discord_client_id).desired_width(240.0));
                    if r.lost_focus() {
                        self.set_discord_client();
                    }
                });
                divider(ui);
                title(ui, "Last.fm Scrobbling", "Create an API account at last.fm/api to get a key and a shared secret.");
                let field = |ui: &mut Ui, label: &str, v: &mut String, pass: bool| {
                    ui.horizontal(|ui| {
                        ui.add_sized([110.0, 22.0], egui::Label::new(RichText::new(label).color(DIM)));
                        ui.add(egui::TextEdit::singleline(v).password(pass).desired_width(300.0)).lost_focus()
                    })
                    .inner
                };
                changed |= field(ui, "API key", &mut self.store.lastfm.api_key, false);
                changed |= field(ui, "Shared secret", &mut self.store.lastfm.secret, true);
                if self.store.lastfm.session.is_empty() {
                    let user_id = Id::unique("lfm_user");
                    let pass_id = Id::unique("lfm_pass");
                    let mut user = ui.data_mut(|d| d.get_temp::<String>(user_id).unwrap_or_default());
                    let mut pass = ui.data_mut(|d| d.get_temp::<String>(pass_id).unwrap_or_default());
                    field(ui, "Username", &mut user, false);
                    field(ui, "Password", &mut pass, true);
                    if ui.add_enabled(!self.lastfm_busy, egui::Button::new(if self.lastfm_busy { "Connecting\u{2026}" } else { "Connect" })).clicked() {
                        self.actions.push(Action::LastfmLogin(user.clone(), std::mem::take(&mut pass)));
                    }
                    ui.data_mut(|d| {
                        d.insert_temp(user_id, user);
                        d.insert_temp(pass_id, pass);
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.label(format!("Connected as {}", self.store.lastfm.user));
                        if ui.button("Disconnect").clicked() {
                            self.actions.push(Action::LastfmLogout);
                        }
                    });
                    changed |= toggle_row(ui, "Scrobble", "Send the songs you listen to to Last.fm.", &mut self.store.lastfm.enabled);
                }
                if let Some(st) = &self.lastfm_status {
                    ui.label(RichText::new(st).color(DIM));
                }
            }
            4 => {
                let mb = crate::stream::cache_size() as f64 / 1_048_576.0;
                title(ui, "Storage usage", &format!("{mb:.0} MB of streamed audio cached."));
                let mut limit = self.store.prefs.cache_mb as f32;
                if slider_row(ui, "Cache limit", "Oldest songs are removed past this size.", &mut limit, 100.0, 5000.0, 100.0, |v| format!("{v:.0} MB")) {
                    self.store.prefs.cache_mb = limit as u32;
                    crate::stream::CACHE_MB.store(limit as u32, std::sync::atomic::Ordering::Relaxed);
                    std::thread::spawn(crate::stream::trim_cache);
                    changed = true;
                }
                if ui.button("Clear cache").clicked() {
                    self.actions.push(Action::ClearCache);
                }
                divider(ui);
                let t = crate::net::tools();
                let found = |p: &Option<std::path::PathBuf>| p.as_ref().map_or("Not found".to_string(), |p| p.display().to_string());
                title(ui, "Required tools", &format!("Songs from YouTube and SoundCloud need these free programs.\nyt-dlp: {}\nffmpeg: {}\nnode: {}", found(&t.yt_dlp), found(&t.ffmpeg), found(&t.node)));
                let action = tools_button(ui, &self.tools);
                self.actions.extend(action);
                divider(ui);
                title(ui, "Music folder", "Folders scanned for FLAC, WAV, MP3, OGG and M4A files.");
                for folder in self.store.folders.clone() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(folder.display().to_string()).color(ON_SURFACE));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("Remove").clicked() {
                                self.actions.push(Action::RemoveFolder(folder.clone()));
                            }
                        });
                    });
                }
                if ui.button("Add a music folder").clicked() {
                    self.actions.push(Action::AddFolder);
                }
                divider(ui);
                title(ui, "Playlists", "Back up your playlists or move them to another PC.");
                ui.horizontal(|ui| {
                    if ui.button("Export all playlists (JSON)").clicked() {
                        self.actions.push(Action::ExportPlaylists);
                    }
                    if ui.button("Import playlists (JSON)").clicked() {
                        self.actions.push(Action::ImportPlaylists);
                    }
                });
            }
            5 => {
                let mut q = self.store.prefs.quality as usize;
                if choice_idx(ui, "Song quality", &["Best", "Normal", "Data saver"], &mut q) {
                    self.store.prefs.quality = q as u8;
                    crate::stream::QUALITY.store(q as u8, std::sync::atomic::Ordering::Relaxed);
                    changed = true;
                }
                ui.label(RichText::new("Applies to songs that are not cached yet.").font(theme::regular(12.5)).color(DIM));
            }
            _ => {
                ui.label(RichText::new("Sigil").font(theme::bold(28.0)).color(Color32::WHITE));
                ui.label(RichText::new("Local files, YouTube Music and SoundCloud").color(DIM));
                divider(ui);
                self.update_ui(ui);
                changed |= toggle_row(ui, "Check for updates at start", "Asks GitHub whether a newer version is out.", &mut self.store.prefs.update_check);
                divider(ui);
                title(ui, "Keyboard shortcuts", "Space play/pause \u{2022} Ctrl+\u{2190}/\u{2192} previous/next \u{2022} Alt+\u{2190}/\u{2192} back/forward \u{2022} Ctrl+K search \u{2022} Esc close");
                divider(ui);
                title(ui, "Credits", "An unofficial Rust rebuild of Riff by rootscripts. Not affiliated with the original project.");
                ui.hyperlink_to("github.com/rootscripts/riff", "https://github.com/rootscripts/riff");
                ui.collapsing("License (MIT)", |ui| ui.label(RichText::new(include_str!("../LICENSE")).font(theme::regular(12.0)).color(DIM)));
            }
        }
        changed
    }

    fn update_ui(&mut self, ui: &mut Ui) {
        let mut action = None;
        let desc = match &self.update {
            State::Idle => String::new(),
            State::Checking => "Checking for updates\u{2026}".into(),
            State::UpToDate => "You have the newest version.".into(),
            State::Available(r) => format!("Version {} is available ({:.0} MB).", r.version, r.size as f64 / 1_048_576.0),
            State::Downloading(r) => {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
                format!("Downloading {}: {}%", r.version, updater::PROGRESS.percent().unwrap_or(0))
            }
            State::Installed(v) => format!("Version {v} is installed. Restart Sigil to use it."),
            State::Failed(e) => format!("Update failed: {e}"),
        };
        title(ui, &format!("Version {}", updater::VERSION), &desc);
        match &self.update {
            State::Checking | State::Downloading(_) => {}
            State::Available(r) => {
                if !r.notes.is_empty() {
                    ui.label(RichText::new(&r.notes).font(theme::regular(13.0)).color(ON_SURFACE));
                }
                if ui.button("Update now").clicked() {
                    action = Some(Action::InstallUpdate(r.clone()));
                }
            }
            State::Installed(_) => {
                if ui.button("Restart Sigil").clicked() {
                    action = Some(Action::RestartForUpdate);
                }
            }
            State::Idle | State::UpToDate | State::Failed(_) => {
                if ui.button("Check for updates").clicked() {
                    action = Some(Action::CheckUpdate);
                }
            }
        }
        self.actions.extend(action);
    }
}

// --------------------------------------------------------------- helpers

/// The button that downloads the tools this PC does not have, or how far that is.
pub fn tools_button(ui: &mut Ui, state: &tools::State) -> Option<Action> {
    if let tools::State::Installing(what) = state {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        let percent = tools::PROGRESS.percent().unwrap_or(0);
        ui.label(format!("Installing {what}: {percent}%"));
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
        ui.painter().rect_filled(bar, 2, white(0.12));
        ui.painter().rect_filled(bar.with_max_x(egui::lerp(bar.x_range(), percent as f32 / 100.0)), 2, theme::accent());
        return None;
    }
    if let tools::State::Failed(e) = state {
        ui.label(RichText::new(format!("The download failed. {e}")).color(theme::ERROR));
    }
    let missing = tools::missing();
    if !missing.is_empty() {
        let label = RichText::new(format!("Download {}", tools::describe(&missing))).font(theme::semibold(14.0)).color(Color32::from_rgb(0x1A, 0x12, 0x3A));
        return ui.add(egui::Button::new(label).fill(theme::accent())).clicked().then_some(Action::InstallTools(missing));
    }
    if tools::own_yt_dlp() {
        ui.label(RichText::new("YouTube changes often. When songs stop loading, update yt-dlp.").font(theme::regular(12.5)).color(DIM));
        let list = vec![&tools::YT_DLP];
        return ui.button(format!("Update {}", tools::describe(&list))).clicked().then_some(Action::InstallTools(list));
    }
    None
}

fn title(ui: &mut Ui, name: &str, desc: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(name).font(theme::semibold(14.5)).color(Color32::WHITE));
    ui.label(RichText::new(desc).font(theme::regular(12.5)).color(DIM));
    ui.add_space(4.0);
}

fn divider(ui: &mut Ui) {
    ui.add_space(6.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0, white(0.07));
    ui.add_space(6.0);
}

/// Title, description and a switch on the right. Returns true when toggled.
fn toggle_row(ui: &mut Ui, name: &str, desc: &str, value: &mut bool) -> bool {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 54.0), Sense::hover());
    let p = ui.painter();
    p.text(pos2(r.left(), r.top() + 17.0), Align2::LEFT_CENTER, name, theme::semibold(14.5), Color32::WHITE);
    let g = theme::line(ui, desc, theme::regular(12.5), DIM, w - 80.0);
    p.galley(pos2(r.left(), r.top() + 28.0), g, DIM);
    let sw = Rect::from_center_size(pos2(r.right() - 24.0, r.center().y), vec2(44.0, 24.0));
    if widgets::switch(ui, sw, ("setting", name), *value) {
        *value = !*value;
        return true;
    }
    false
}

/// Card with a name, its value on the right and a range slider. Returns true on release.
fn value_card(ui: &mut Ui, card: Rect, name: &str, v: &mut f32, min: f32, max: f32, fmt: impl Fn(f32) -> String) -> bool {
    let p = ui.painter().clone();
    p.rect_filled(card, 12, ITEM);
    p.text(pos2(card.left() + 14.0, card.top() + 20.0), Align2::LEFT_CENTER, name, theme::semibold(13.5), Color32::WHITE);
    p.text(pos2(card.right() - 14.0, card.top() + 20.0), Align2::RIGHT_CENTER, fmt(*v), theme::regular(13.0), DIM);
    let bar = Rect::from_min_max(pos2(card.left() + 16.0, card.top() + 42.0), pos2(card.right() - 16.0, card.top() + 46.0));
    let (resp, new) = widgets::range(ui, bar, ("value_card", name), (*v - min) / (max - min));
    if let Some(n) = new {
        *v = (min + n * (max - min)).round();
    }
    resp.drag_stopped() || resp.clicked()
}

/// Wraps preset chips into rows; returns their rects (relative to the origin) and total height.
fn chip_layout(ctx: &egui::Context, names: &[(String, String)], width: f32) -> (Vec<Rect>, f32) {
    let mut out = Vec::new();
    let (mut x, mut y) = (0.0, 0.0);
    for (_, name) in names {
        let w = ctx.fonts_mut(|f| f.layout_no_wrap(name.clone(), theme::semibold(12.5), Color32::WHITE).size().x) + 22.0;
        if x + w > width && x > 0.0 {
            x = 0.0;
            y += 32.0;
        }
        out.push(Rect::from_min_size(pos2(x, y), vec2(w, 26.0)));
        x += w + 6.0;
    }
    (out, y + 30.0)
}

/// Speed & Pitch, laid out like Riff's tempo panel.
fn tempo_tab(ui: &mut Ui, body: Rect, s: &mut FxSettings) -> bool {
    let mut commit = false;
    let p = ui.painter().clone();
    // Linked when the speed is the record-style one.
    let link = if s.speed != 1.0 { false } else if s.speed_pitch != 1.0 { true } else { s.link };
    let rate = s.speed * s.speed_pitch;
    let set_rate = |s: &mut FxSettings, v: f32| {
        let v = (v * 100.0).round() / 100.0;
        if link {
            s.speed_pitch = v.clamp(0.5, 2.0);
            s.speed = 1.0;
        } else {
            s.speed = v.clamp(0.5, 2.0);
            s.speed_pitch = 1.0;
        }
        s.link = link;
    };

    let pills = [(0.8, "x0.8"), (0.9, "x0.9"), (1.0, "x1.0"), (1.15, "x1.15"), (1.25, "x1.25"), (1.35, "x1.35")];
    let pw = (body.width() - 5.0 * 5.0) / 6.0;
    for (i, (v, label)) in pills.iter().enumerate() {
        let r = Rect::from_min_size(pos2(body.left() + i as f32 * (pw + 5.0), body.top()), vec2(pw, 30.0));
        if widgets::pill(ui, r, ("speed_pill", i), label, theme::semibold(12.0), (rate - v).abs() < 0.005).clicked() {
            set_rate(s, *v);
            commit = true;
        }
    }

    let mut y = body.top() + 40.0;
    for kind in 0..2 {
        let card = Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), 104.0));
        p.rect_filled(card, 12, ITEM);
        let (name, min, max, step, cur) = if kind == 0 { ("Speed", 0.5, 2.0, 0.05, rate) } else { ("Pitch", -12.0, 12.0, 0.5, s.pitch) };
        p.text(pos2(card.left() + 14.0, card.top() + 20.0), Align2::LEFT_CENTER, name, theme::semibold(13.5), Color32::WHITE);
        let bar = Rect::from_min_max(pos2(card.left() + 16.0, card.top() + 42.0), pos2(card.right() - 16.0, card.top() + 46.0));
        let (resp, new) = widgets::range(ui, bar, ("tempo", kind), (cur - min) / (max - min));
        let mut value = new.map(|n| min + n * (max - min));
        commit |= resp.drag_stopped() || resp.clicked();

        let sy = card.top() + 78.0;
        let dec = Rect::from_center_size(pos2(card.left() + 36.0, sy), vec2(46.0, 30.0));
        let inc = Rect::from_center_size(pos2(card.right() - 36.0, sy), vec2(46.0, 30.0));
        if widgets::pill(ui, dec, ("tempo_dec", kind), "\u{2212}", theme::semibold(16.0), false).clicked() {
            value = Some(cur - step);
            commit = true;
        }
        if widgets::pill(ui, inc, ("tempo_inc", kind), "+", theme::semibold(16.0), false).clicked() {
            value = Some(cur + step);
            commit = true;
        }
        let shown = value.unwrap_or(cur);
        let label = if kind == 0 { format!("x{shown:.2}") } else { format!("{shown:.1} st") };
        let mid = Rect::from_center_size(pos2(card.center().x, sy), vec2(86.0, 30.0));
        p.rect_filled(mid, 9, white(0.05));
        p.text(mid.center(), Align2::CENTER_CENTER, label, theme::regular(13.0), Color32::WHITE);
        if let Some(v) = value {
            let v = v.clamp(min, max);
            if kind == 0 {
                set_rate(s, v);
            } else {
                s.pitch = (v * 10.0).round() / 10.0;
            }
        }
        y += 112.0;
    }

    let card = Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), 44.0));
    p.rect_filled(card, 12, ITEM);
    p.text(pos2(card.left() + 14.0, card.center().y), Align2::LEFT_CENTER, "Link speed to pitch", theme::semibold(13.5), Color32::WHITE);
    let sw = Rect::from_center_size(pos2(card.right() - 32.0, card.center().y), vec2(40.0, 22.0));
    if widgets::switch(ui, sw, "link_speed_pitch", link) {
        let r = rate;
        s.link = !link;
        let link = s.link;
        if link {
            s.speed_pitch = r;
            s.speed = 1.0;
        } else {
            s.speed = r;
            s.speed_pitch = 1.0;
        }
        commit = true;
    }
    y += 52.0;

    let card = Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), 64.0));
    let mut pct = s.volume * 100.0;
    commit |= value_card(ui, card, "Volume gain", &mut pct, 0.0, 200.0, |v| format!("{v:.0}%"));
    s.volume = pct / 100.0;
    commit
}

fn enhance_tab(ui: &mut Ui, body: Rect, s: &mut FxSettings) -> bool {
    let mut commit = false;
    let card = Rect::from_min_size(body.min, vec2(body.width(), 48.0));
    ui.painter().rect_filled(card, 12, ITEM);
    ui.painter().text(pos2(card.left() + 14.0, card.center().y), Align2::LEFT_CENTER, "Clear sound", theme::semibold(13.5), Color32::WHITE);
    let sw = Rect::from_center_size(pos2(card.right() - 32.0, card.center().y), vec2(40.0, 22.0));
    if widgets::switch(ui, sw, "clear_sound", s.clear) {
        s.clear = !s.clear;
        commit = true;
    }
    if s.clear {
        let mut y = card.bottom() + 8.0;
        for (name, v) in [("Vocals", &mut s.vocal), ("Treble", &mut s.treble), ("Bass", &mut s.bass)] {
            let r = Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), 64.0));
            commit |= value_card(ui, r, name, v, -50.0, 50.0, |v| format!("{v:.0}%"));
            y += 72.0;
        }
    }
    commit
}

fn eq_tab(ui: &mut Ui, body: Rect, s: &mut FxSettings) -> bool {
    let mut commit = false;
    let p = ui.painter().clone();
    p.text(pos2(body.left() + 2.0, body.top() + 13.0), Align2::LEFT_CENTER, "10-band Equalizer", theme::semibold(13.5), Color32::WHITE);
    let reset = Rect::from_min_size(pos2(body.right() - 64.0, body.top()), vec2(64.0, 26.0));
    if widgets::pill(ui, reset, "eq_reset", "Reset", theme::semibold(12.0), false).clicked() {
        s.eq = [0.0; 10];
        commit = true;
    }
    let card = Rect::from_min_max(pos2(body.left(), body.top() + 38.0), pos2(body.right(), body.top() + 246.0));
    p.rect_filled(card, 12, ITEM);
    let cw = (card.width() - 12.0) / 10.0;
    let (top, bottom) = (card.top() + 30.0, card.bottom() - 30.0);
    p.hline(card.left() + 8.0..=card.right() - 8.0, (top + bottom) / 2.0, Stroke::new(1.0, white(0.06)));
    for (i, f) in EQ_FREQS.iter().enumerate() {
        let cx = card.left() + 6.0 + cw * (i as f32 + 0.5);
        let track = Rect::from_min_max(pos2(cx - 2.0, top), pos2(cx + 2.0, bottom));
        let resp = ui.interact(track.expand2(vec2(cw / 2.0 - 3.0, 8.0)), Id::unique(("eq_band", i)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
        if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on()) {
            let t = ((bottom - pos.y) / (bottom - top)).clamp(0.0, 1.0);
            s.eq[i] = ((t * 24.0 - 12.0) * 2.0).round() / 2.0;
        }
        if resp.double_clicked() {
            s.eq[i] = 0.0;
        }
        commit |= resp.drag_stopped() || resp.clicked();
        p.rect_filled(track, 2, white(0.12));
        let y = bottom - (s.eq[i] + 12.0) / 24.0 * (bottom - top);
        let mid = (top + bottom) / 2.0;
        p.rect_filled(Rect::from_min_max(pos2(cx - 2.0, y.min(mid)), pos2(cx + 2.0, y.max(mid))), 2, white(0.85));
        p.circle_filled(pos2(cx, y), if resp.hovered() || resp.dragged() { 7.0 } else { 6.0 }, Color32::WHITE);
        p.text(pos2(cx, card.top() + 15.0), Align2::CENTER_CENTER, format!("{:+.0}", s.eq[i]), theme::regular(10.5), DIM);
        let label = if *f >= 1000.0 { format!("{}k", f / 1000.0) } else { format!("{f}") };
        p.text(pos2(cx, card.bottom() - 14.0), Align2::CENTER_CENTER, label, theme::regular(10.5), DIM);
    }
    commit
}

/// Inverts a bool for a switch whose label says the opposite of the stored flag.
fn flip(v: &mut bool) -> Flip<'_> {
    Flip { inner: !*v, target: v }
}

struct Flip<'a> {
    inner: bool,
    target: &'a mut bool,
}

impl std::ops::Deref for Flip<'_> {
    type Target = bool;
    fn deref(&self) -> &bool {
        &self.inner
    }
}

impl std::ops::DerefMut for Flip<'_> {
    fn deref_mut(&mut self) -> &mut bool {
        &mut self.inner
    }
}

impl Drop for Flip<'_> {
    fn drop(&mut self) {
        *self.target = !self.inner;
    }
}

/// Title with a value and a range slider. Returns true when released.
#[allow(clippy::too_many_arguments)]
fn slider_row(ui: &mut Ui, name: &str, desc: &str, v: &mut f32, min: f32, max: f32, step: f32, fmt: impl Fn(f32) -> String) -> bool {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 70.0), Sense::hover());
    let p = ui.painter().clone();
    p.text(pos2(r.left(), r.top() + 14.0), Align2::LEFT_CENTER, name, theme::semibold(14.5), Color32::WHITE);
    p.text(pos2(r.right(), r.top() + 14.0), Align2::RIGHT_CENTER, fmt(*v), theme::regular(13.0), DIM);
    let g = theme::line(ui, desc, theme::regular(12.5), DIM, w);
    p.galley(pos2(r.left(), r.top() + 26.0), g, DIM);
    let bar = Rect::from_min_max(pos2(r.left() + 2.0, r.top() + 56.0), pos2(r.right() - 8.0, r.top() + 60.0));
    let id = Id::unique(("slider_row", name));
    // The value is applied when released, so a scale slider doesn't move under the pointer.
    let mut shown = ui.data_mut(|d| d.get_temp::<f32>(id)).unwrap_or(*v);
    let (resp, new) = widgets::range(ui, bar, ("slider_row", name), (shown - min) / (max - min));
    if let Some(n) = new {
        shown = ((min + n * (max - min)) / step).round() * step;
        ui.data_mut(|d| d.insert_temp(id, shown));
    }
    if resp.drag_stopped() || resp.clicked() {
        ui.data_mut(|d| d.remove::<f32>(id));
        *v = shown;
        return true;
    }
    false
}

/// Title with pill choices; `value` false/true picks the first/second option.
fn choice_row(ui: &mut Ui, name: &str, options: &[&str; 2], value: &mut bool) -> bool {
    let mut i = *value as usize;
    let changed = choice_idx(ui, name, options, &mut i);
    *value = i == 1;
    changed
}

impl SigilApp {
    /// Theme presets, the user's saved themes, and color pickers for the active one.
    fn custom_themes(&mut self, ui: &mut Ui) -> bool {
        use crate::store::CustomTheme;
        let mut changed = false;
        title(ui, "Custom themes", "Pick a theme or make your own: accent, background and panel colors.");
        let p = &mut self.store.prefs;
        let mut pick: Option<Option<CustomTheme>> = None;
        let mut delete = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            if ui.selectable_label(p.theme.is_none(), "Default").clicked() {
                pick = Some(None);
            }
            let presets = CustomTheme::presets();
            for (i, t) in presets.iter().chain(p.saved_themes.iter()).enumerate() {
                let on = p.theme.as_ref().is_some_and(|a| a == t);
                let swatch = RichText::new(format!("\u{25CF} {}", t.name)).color(Color32::from_rgb(t.accent[0], t.accent[1], t.accent[2]));
                let resp = ui.selectable_label(on, swatch);
                if resp.clicked() {
                    pick = Some(Some(t.clone()));
                }
                if i >= presets.len() {
                    resp.context_menu(|ui| {
                        if ui.button("Delete theme").clicked() {
                            delete = Some(i - presets.len());
                        }
                    });
                }
            }
        });
        if let Some(i) = delete {
            p.saved_themes.remove(i);
            changed = true;
        }
        if let Some(t) = pick {
            p.theme = t;
            changed = true;
        }
        ui.add_space(8.0);
        if let Some(t) = &mut p.theme {
            ui.horizontal(|ui| {
                for (label, c) in [("Accent", &mut t.accent), ("Background", &mut t.base), ("Panels", &mut t.surface)] {
                    ui.label(label);
                    changed |= ui.color_edit_button_srgb(c).changed();
                    ui.add_space(10.0);
                }
            });
            ui.add_space(6.0);
            if ui.button("Save as my theme").clicked() {
                let mut t = t.clone();
                t.name = format!("My theme {}", p.saved_themes.len() + 1);
                p.theme = Some(t.clone());
                p.saved_themes.push(t);
                changed = true;
            }
            ui.add_space(8.0);
        }
        if changed {
            theme::set_custom(p.theme.as_ref().map(|t| t.colors()));
        }
        changed
    }
}

fn pick_picture() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new().set_title("Choose a background picture").add_filter("Pictures", &["jpg", "jpeg", "png", "webp"]).pick_file()
}

/// Like `choice_idx`, but the pills wrap onto more rows.
fn choice_wrap(ui: &mut Ui, name: &str, options: &[&str], value: &mut usize) -> bool {
    let w = ui.available_width();
    let widths: Vec<f32> = options.iter().map(|o| theme::line(ui, o, theme::semibold(13.0), Color32::WHITE, 200.0).size().x + 26.0).collect();
    let mut rows = 1;
    let mut x = 0.0;
    for pw in &widths {
        if x + pw > w && x > 0.0 {
            rows += 1;
            x = 0.0;
        }
        x += pw + 6.0;
    }
    let (r, _) = ui.allocate_exact_size(vec2(w, 30.0 + rows as f32 * 34.0), Sense::hover());
    ui.painter().text(pos2(r.left(), r.top() + 14.0), Align2::LEFT_CENTER, name, theme::semibold(14.5), Color32::WHITE);
    let (mut x, mut y) = (r.left(), r.top() + 30.0);
    let mut changed = false;
    for (i, (o, pw)) in options.iter().zip(&widths).enumerate() {
        if x + pw > r.right() && x > r.left() {
            x = r.left();
            y += 34.0;
        }
        let pill = Rect::from_min_size(pos2(x, y), vec2(*pw, 28.0));
        if widgets::pill(ui, pill, ("choice", name, i), o, theme::semibold(13.0), *value == i).clicked() && *value != i {
            *value = i;
            changed = true;
        }
        x = pill.right() + 6.0;
    }
    changed
}

fn choice_idx(ui: &mut Ui, name: &str, options: &[&str], value: &mut usize) -> bool {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 62.0), Sense::hover());
    ui.painter().text(pos2(r.left(), r.top() + 14.0), Align2::LEFT_CENTER, name, theme::semibold(14.5), Color32::WHITE);
    let mut x = r.left();
    let mut changed = false;
    for (i, o) in options.iter().enumerate() {
        let g = theme::line(ui, o, theme::semibold(13.0), Color32::WHITE, 200.0);
        let pill = Rect::from_min_size(pos2(x, r.top() + 30.0), vec2(g.size().x + 26.0, 28.0));
        if widgets::pill(ui, pill, ("choice", name, i), o, theme::semibold(13.0), *value == i).clicked() && *value != i {
            *value = i;
            changed = true;
        }
        x = pill.right() + 6.0;
    }
    changed
}
