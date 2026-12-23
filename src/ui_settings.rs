//! The "Sound and settings" page: an overview of cards, the audio controls, and a tab
//! for every group of settings.

use eframe::egui::{self, Align, Align2, Color32, CursorIcon, Id, Layout, Rect, RichText, Sense, Stroke, Ui, UiBuilder, pos2, vec2};

use crate::app::{Action, PAGE_BOTTOM, PAGE_X, SigilApp, Sleep};
use crate::fx::{EQ_FREQS, FxSettings, PRESETS};
use crate::icons::{self, Icon};
use crate::theme::{self, ON_SURFACE, TEXT, white};
use crate::tools;
use crate::updater::{self, State};
use crate::widgets::{self, DIM};

const ITEM: Color32 = Color32::from_rgb(0x21, 0x1F, 0x26);

const TABS: [&str; 8] = ["Overview", "Audio", "Interface", "Theme", "Tracks", "Integrations", "Storage", "About"];
const INTEGRATIONS: usize = 5;
const STORAGE: usize = 6;
const ABOUT: usize = 7;

impl SigilApp {
    // ------------------------------------------------------------------- page

    pub fn settings_page(&mut self, ui: &mut Ui, full: Rect) {
        let rect = Rect::from_min_max(pos2(full.left() + PAGE_X, full.top()), pos2(full.right() - 6.0, full.bottom()));
        let w = rect.width() - 10.0;
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        child.set_clip_rect(rect);
        let mut changed = false;
        self.settings_tab = self.settings_tab.min(TABS.len() - 1);
        let tab = self.settings_tab;
        egui::ScrollArea::vertical().id_salt(("settings", tab)).auto_shrink([false, false]).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 0.0);
            let (head, _) = ui.allocate_exact_size(vec2(w, 86.0), Sense::hover());
            theme::text(ui.painter(), pos2(head.left() + 13.0, head.top() + 50.0), Align2::LEFT_CENTER, "Sound and settings", theme::bold(60.0), TEXT);

            // Tabs, on a second row in a narrow window.
            let widths: Vec<f32> = TABS.iter().map(|t| theme::line(ui, t, theme::semibold(15.0), TEXT, 200.0).size().x + 34.0).collect();
            let mut spots = Vec::new();
            let (mut x, mut y) = (0.0, 6.0);
            for pw in &widths {
                if x + pw > w {
                    x = 0.0;
                    y += 50.0;
                }
                spots.push(Rect::from_min_size(pos2(x, y), vec2(*pw, 44.0)));
                x += pw + 6.0;
            }
            let (bar, _) = ui.allocate_exact_size(vec2(w, y + 44.0 + 12.0), Sense::hover());
            for (i, spot) in spots.iter().enumerate() {
                let r = spot.translate(bar.min.to_vec2());
                if widgets::pill(ui, r, ("settings_nav", i), TABS[i], theme::semibold(15.0), tab == i).clicked() {
                    self.settings_tab = i;
                }
                if i == ABOUT && matches!(self.update, State::Available(_) | State::Installed(_)) {
                    ui.painter().circle_filled(r.right_top() + vec2(-10.0, 9.0), 4.5, theme::accent());
                }
            }

            match tab {
                0 => changed |= self.overview(ui, w),
                1 => self.audio_tab(ui, w),
                _ => {
                    egui::Frame::new().fill(theme::card()).corner_radius(28).inner_margin(24).show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(10.0, 8.0);
                        ui.spacing_mut().button_padding = vec2(16.0, 9.0);
                        ui.set_width(w - 48.0);
                        changed |= self.settings_section(ui, tab);
                    });
                }
            }
            ui.add_space(PAGE_BOTTOM);
        });
        if changed {
            self.actions.push(Action::Save);
        }
    }

    // --------------------------------------------------------------- overview

    /// The cards of the first tab. Bigger controls live on the other tabs.
    fn overview(&mut self, ui: &mut Ui, w: f32) -> bool {
        let gap = 10.0;
        let unit = (w - 11.0 * gap) / 12.0;
        let (all, _) = ui.allocate_exact_size(vec2(w, 240.0 + 180.0 + 148.0 + 2.0 * gap), Sense::hover());
        let cell = |col: usize, span: usize, y: f32, h: f32| Rect::from_min_size(all.min + vec2(col as f32 * (unit + gap), y), vec2(span as f32 * unit + (span - 1) as f32 * gap, h));
        let mut s = self.store.fx.clone();
        let before = s.clone();
        let mut commit = false;
        let mut changed = false;
        let p = ui.painter().clone();

        // Equalizer.
        let r = cell(0, 7, 0.0, 240.0);
        let flat = s.eq.iter().all(|v| *v == 0.0);
        let preset = self.preset_names().into_iter().find(|(id, _)| *id == s.preset).map(|(_, n)| n);
        card(ui, r, "Equalizer", if flat { "Flat. Drag a bar to change it." } else { "10 bands, up to 12 dB each way" });
        let reset = Rect::from_min_size(pos2(r.right() - 90.0, r.top() + 18.0), vec2(72.0, 34.0));
        if !flat && widgets::pill(ui, reset, "eq_reset", "Reset", theme::semibold(13.5), false).clicked() {
            s.eq = [0.0; 10];
            commit = true;
        }
        commit |= eq_bars(ui, Rect::from_min_max(pos2(r.left() + 20.0, r.top() + 70.0), pos2(r.right() - 20.0, r.bottom() - 14.0)), &mut s);

        // Appearance.
        let r = cell(7, 5, 0.0, 240.0);
        let mode = if self.store.dark_bg { "Dark" } else { "Black" };
        let accent = match &self.store.prefs.theme {
            Some(t) => t.name.clone(),
            None => format!("{mode}, {}", theme::ACCENTS[self.store.accent.min(theme::ACCENTS.len() - 1)].0.to_lowercase()),
        };
        card(ui, r, "Appearance", &accent);
        let step = ((r.width() - 32.0) / theme::ACCENTS.len() as f32).min(48.0);
        for i in 0..theme::ACCENTS.len() {
            let at = pos2(r.left() + 16.0 + step * (i as f32 + 0.5), r.top() + 82.0);
            changed |= self.accent_dot(ui, at, step, i);
        }
        let row = |i: f32| Rect::from_min_size(pos2(r.left() + 20.0, r.top() + 108.0 + i * 41.0), vec2(r.width() - 40.0, 44.0));
        changed |= switch_line(ui, row(0.0), "Color the player from the cover", &mut self.store.ambient);
        let mut mesh = self.store.prefs.background == 1;
        if switch_line(ui, row(1.0), "Mesh gradient background", &mut mesh) {
            self.store.prefs.background = mesh as u8;
            changed = true;
        }
        changed |= switch_line(ui, row(2.0), "Reduce motion", &mut self.store.prefs.reduce_motion);

        // Effects.
        let r = cell(0, 5, 250.0, 180.0);
        card(ui, r, "Effects", preset.as_deref().unwrap_or("Your own settings"));
        let area = Rect::from_min_max(pos2(r.left() + 16.0, r.top() + 70.0), pos2(r.right() - 16.0, r.bottom() - 6.0));
        let (mut x, mut y) = (area.left(), area.top());
        for (id, name) in self.preset_names() {
            let pw = theme::line(ui, &name, theme::semibold(13.5), TEXT, 240.0).size().x + 28.0;
            if x + pw > area.right() {
                x = area.left();
                y += 35.0;
            }
            if y + 32.0 > area.bottom() {
                break;
            }
            if widgets::pill(ui, Rect::from_min_size(pos2(x, y), vec2(pw, 32.0)), ("fx_chip", &id), &name, theme::semibold(13.5), s.preset == id).clicked() {
                s = self.preset(&id);
                commit = true;
            }
            x += pw + 6.0;
        }

        // Speed.
        let r = cell(5, 2, 250.0, 180.0);
        let resp = card_button(ui, r, "card_speed");
        card(ui, r, "Speed", if s.link { "Pitch follows" } else { "Pitch stays" });
        big(ui, r, &format!("{:.2}", s.rate()), s.rate() != 1.0);
        if resp.on_hover_text("Speed and pitch").clicked() {
            self.settings_tab = 1;
        }

        // Clear sound.
        let r = cell(7, 3, 250.0, 180.0);
        card_beside(ui, r, "Clear sound", if s.clear { "On" } else { "Off" }, 58.0);
        if widgets::switch(ui, Rect::from_min_size(pos2(r.right() - 68.0, r.top() + 18.0), vec2(50.0, 30.0)), "clear_card", s.clear) {
            s.clear = !s.clear;
            commit = true;
        }
        for (i, (name, v)) in [("Vocals", &mut s.vocal), ("Treble", &mut s.treble), ("Bass", &mut s.bass)].into_iter().enumerate() {
            let cy = r.top() + 84.0 + i as f32 * 31.0;
            theme::text(&p, pos2(r.left() + 20.0, cy), Align2::LEFT_CENTER, name, theme::semibold(13.0), if s.clear { TEXT } else { DIM });
            let bar = Rect::from_min_max(pos2(r.left() + 76.0, cy - 7.0), pos2(r.right() - 20.0, cy + 7.0));
            let (resp, new) = widgets::slider(ui, bar, ("clear", name), (*v + 50.0) / 100.0, s.clear);
            if let Some(n) = new {
                *v = (n * 100.0 - 50.0).round();
            }
            commit |= resp.drag_stopped() || resp.clicked();
        }

        // Sleep timer.
        let r = cell(10, 2, 250.0, 180.0);
        let resp = card_button(ui, r, "card_sleep");
        let (sub, value) = match self.sleep {
            None => ("Minutes", "Off".to_string()),
            Some(sl) if sl.track_end => ("Then it stops", "End".to_string()),
            Some(sl) => ("Minutes left", format!("{:.0}", ((sl.until - self.now()) / 60.0).ceil().max(0.0))),
        };
        card(ui, r, "Sleep timer", sub);
        big(ui, r, &value, self.sleep.is_some());
        if resp.on_hover_text("Set the sleep timer").clicked() {
            self.settings_tab = 1;
        }

        // Song quality.
        let r = cell(0, 3, 440.0, 148.0);
        card(ui, r, "Song quality", "For songs not saved yet");
        let seg = Rect::from_min_size(pos2(r.left() + 16.0, r.bottom() - 62.0), vec2(r.width() - 32.0, 44.0));
        if let Some(i) = widgets::segments(ui, seg, "quality", &["Best", "Normal", "Saver"], self.store.prefs.quality as usize, theme::TRACK) {
            self.set_quality(i as u8);
            changed = true;
        }

        // Storage.
        let r = cell(3, 3, 440.0, 148.0);
        let resp = card_button(ui, r, "card_storage");
        card(ui, r, "Storage", "MB of songs kept");
        big(ui, r, &format!("{:.0}", cache_mb(ui)), true);
        if resp.on_hover_text("Storage and folders").clicked() {
            self.settings_tab = STORAGE;
        }

        // Discord and Last.fm.
        let r = cell(6, 3, 440.0, 148.0);
        card(ui, r, "Connected", "Shows what you play");
        let row = |i: f32| Rect::from_min_size(pos2(r.left() + 20.0, r.top() + 62.0 + i * 39.0), vec2(r.width() - 40.0, 44.0));
        let mut on = self.store.discord;
        if switch_line(ui, row(0.0), "Discord", &mut on) {
            self.set_discord(on);
        }
        let linked = !self.store.lastfm.session.is_empty();
        let mut on = linked && self.store.lastfm.enabled;
        if switch_line(ui, row(1.0), "Last.fm", &mut on) {
            if linked {
                self.store.lastfm.enabled = on;
                changed = true;
            } else {
                self.settings_tab = INTEGRATIONS;
            }
        }

        // Version.
        let r = cell(9, 3, 440.0, 148.0);
        let resp = card_button(ui, r, "card_version");
        let sub = match &self.update {
            State::Available(v) => format!("Version {} is out", v.version),
            State::Installed(_) => "Restart to use the new one".into(),
            State::Downloading(_) => "Downloading\u{2026}".into(),
            State::Checking => "Checking\u{2026}".into(),
            State::Failed(_) => "Could not check".into(),
            State::Idle | State::UpToDate => "You have the newest one".into(),
        };
        let sub = if matches!(self.update, State::Idle) { "Not checked yet" } else { &sub };
        card(ui, r, "Version", sub);
        big(ui, r, updater::VERSION, true);
        if matches!(self.update, State::Available(_) | State::Installed(_)) {
            p.circle_filled(pos2(r.right() - 24.0, r.top() + 28.0), 5.0, theme::accent());
        }
        if resp.on_hover_text("About and updates").clicked() {
            self.settings_tab = ABOUT;
        }

        self.commit_fx(s, &before, commit);
        changed
    }

    fn accent_dot(&mut self, ui: &mut Ui, at: egui::Pos2, cell: f32, i: usize) -> bool {
        let (name, color) = theme::ACCENTS[i];
        let radius = (cell * 0.34).min(16.0);
        let resp = ui.interact(Rect::from_center_size(at, vec2(cell, 44.0)), Id::unique(("accent", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(name);
        let ctx = ui.ctx().clone();
        let cover = (i == theme::FROM_COVER).then(|| self.current().and_then(|s| self.cover(&ctx, s))).flatten();
        match &cover {
            Some(c) => widgets::paint_cover(ui, Rect::from_center_size(at, vec2(radius * 2.0, radius * 2.0)), Some(c), radius as u8),
            None => {
                ui.painter().circle_filled(at, radius, color);
            }
        }
        if i == theme::FROM_COVER && cover.is_none() {
            icons::paint(ui.painter(), Rect::from_center_size(at, vec2(radius, radius)), Icon::Note, theme::INK);
        }
        // A custom theme brings its own accent.
        if self.store.accent == i && self.store.prefs.theme.is_none() {
            ui.painter().circle_stroke(at, radius + 3.5, Stroke::new(2.0, TEXT));
        }
        if !resp.clicked() {
            return false;
        }
        self.store.accent = i;
        self.store.prefs.theme = None;
        theme::set_accent(i);
        theme::set_custom(None);
        true
    }

    fn set_quality(&mut self, q: u8) {
        self.store.prefs.quality = q;
        crate::stream::QUALITY.store(q, std::sync::atomic::Ordering::Relaxed);
    }

    /// Plays with the changed sound settings, and saves them when `commit` is set.
    fn commit_fx(&mut self, mut s: FxSettings, before: &FxSettings, commit: bool) {
        if s == *before && !commit {
            return;
        }
        if s != *before && !s.preset.starts_with("custom:") && PRESETS.iter().all(|p| FxSettings::preset(p.id) != s) {
            s.preset = String::new();
        }
        self.actions.push(Action::SetFx(s, commit));
    }

    fn preset(&self, id: &str) -> FxSettings {
        match id.strip_prefix("custom:") {
            Some(n) => {
                let mut p = self.store.custom_presets.iter().find(|(m, _)| m == n).map(|(_, p)| p.clone()).unwrap_or_default();
                p.preset = id.to_string();
                p
            }
            None => FxSettings::preset(id),
        }
    }

    // ------------------------------------------------------------------ audio

    /// Speed and pitch, effects, clear sound and the sleep timer side by side.
    fn audio_tab(&mut self, ui: &mut Ui, w: f32) {
        let mut s = self.store.fx.clone();
        let before = s.clone();
        let mut commit = false;
        let gap = 10.0;
        let cols = if w > 960.0 { 3 } else { 2 };
        let cw = (w - (cols - 1) as f32 * gap) / cols as f32;
        let inner = cw - 32.0;
        let chips = chip_layout(ui, &self.preset_names(), inner);
        let tempo_h = 70.0 + 398.0;
        let fx_h = 70.0 + 4.0 * 72.0 + 44.0 + chips.1 + 6.0;
        let enhance_h = 70.0 + 56.0 + if s.clear { 3.0 * 72.0 } else { 0.0 };
        let sleep_h = 70.0 + 258.0;
        // Every column stacks its cards; the third one is there when it fits.
        let (at_enhance, at_sleep) = if cols == 3 { ((2, 0.0), (2, enhance_h + gap)) } else { ((0, tempo_h + gap), (1, fx_h + gap)) };
        let total = if cols == 3 { tempo_h.max(fx_h).max(enhance_h + gap + sleep_h) } else { (tempo_h + gap + enhance_h).max(fx_h + gap + sleep_h) };
        let (all, _) = ui.allocate_exact_size(vec2(w, total), Sense::hover());
        let place = |col: usize, y: f32, h: f32| Rect::from_min_size(all.min + vec2(col as f32 * (cw + gap), y), vec2(cw, h));
        let body = |r: Rect| Rect::from_min_max(pos2(r.left() + 16.0, r.top() + 70.0), pos2(r.right() - 16.0, r.bottom()));

        let r = place(0, 0.0, tempo_h);
        card(ui, r, "Speed and pitch", "Slower, faster, higher, lower");
        commit |= tempo_tab(ui, body(r), &mut s);
        let r = place(1, 0.0, fx_h);
        card(ui, r, "Effects", "Mix your own, or start from a preset");
        commit |= self.effects_tab(ui, body(r), &mut s, &chips);
        let r = place(at_enhance.0, at_enhance.1, enhance_h);
        card(ui, r, "Clear sound", "Brings voices and detail forward");
        commit |= enhance_tab(ui, body(r), &mut s);
        let r = place(at_sleep.0, at_sleep.1, sleep_h);
        card(ui, r, "Sleep timer", "Pauses the music by itself");
        self.sleep_tab(ui, body(r));

        ui.add_space(6.0);
        if ui.button("Reset all sound settings").clicked() {
            s = FxSettings::default();
            commit = true;
        }
        self.commit_fx(s, &before, commit);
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
        theme::text(ui.painter(), pos2(body.left() + 2.0, y + 12.0), Align2::LEFT_CENTER, "Presets", theme::semibold(13.5), ON_SURFACE);
        let save = Rect::from_min_size(pos2(body.right() - 64.0, y - 3.0), vec2(64.0, 32.0));
        if widgets::pill(ui, save, "fx_save", "Save", theme::semibold(12.0), false).on_hover_text("Save these settings as a preset").clicked() {
            let name = format!("Custom {}", self.store.custom_presets.len() + 1);
            let mut p = s.clone();
            p.preset = format!("custom:{name}");
            self.store.custom_presets.push((name, p.clone()));
            *s = p;
            commit = true;
        }
        let origin = pos2(body.left(), y + 38.0);
        for ((id, name), r) in self.preset_names().iter().zip(&chips.0) {
            let r = r.translate(origin.to_vec2());
            let resp = widgets::pill(ui, r, ("preset", id.as_str()), name, theme::semibold(13.5), &s.preset == id);
            if resp.clicked() {
                *s = self.preset(id);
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
        let now = self.now();
        let p = ui.painter().clone();
        let card = Rect::from_min_size(body.min, vec2(body.width(), 246.0));
        p.rect_filled(card, 20, ITEM);

        let (left, frac) = match self.sleep {
            Some(sl) if sl.track_end => ("Track end".to_string(), 1.0),
            Some(sl) => {
                let rem = (sl.until - now).max(0.0);
                (format!("{:02}:{:02}", (rem / 60.0) as u32, rem as u32 % 60), (rem / sl.total.max(1.0)) as f32)
            }
            None => ("00:00".to_string(), 0.0),
        };
        theme::text(&p, pos2(card.left() + 16.0, card.top() + 30.0), Align2::LEFT_CENTER, left, theme::bold(28.0), Color32::WHITE);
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
            let (fill, text) = if on { (TEXT, theme::INK) } else { (white(0.06), Color32::WHITE) };
            let resp = widgets::area_button(ui, r, ("sleep", i), 18, fill, if on { fill } else { white(0.11) });
            match mins {
                Some(_) => {
                    theme::text(&p, r.center() - vec2(0.0, 7.0), Align2::CENTER_CENTER, *label, theme::bold(18.0), text);
                    theme::text(&p, r.center() + vec2(0.0, 13.0), Align2::CENTER_CENTER, "min", theme::regular(11.5), if on { text } else { DIM });
                }
                None => {
                    icons::paint(&p, Rect::from_center_size(r.center() - vec2(0.0, 7.0), vec2(16.0, 16.0)), Icon::Note, text);
                    theme::text(&p, r.center() + vec2(0.0, 13.0), Align2::CENTER_CENTER, "Track end", theme::regular(11.5), if on { text } else { DIM });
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

    fn settings_section(&mut self, ui: &mut Ui, tab: usize) -> bool {
        let mut changed = false;
        match tab {
            2 => {
                let p = &mut self.store.prefs;
                changed |= slider_row(ui, "UI scale", "Makes everything bigger or smaller.", &mut p.ui_scale, 0.75, 1.5, 0.05, |v| format!("{:.0}%", v * 100.0));
                changed |= toggle_row(ui, "Auto-hide timeline timestamps", "Show the current time and duration only while the pointer is over the progress bar.", &mut p.hide_times);
                changed |= choice_row(ui, "Now Playing title alignment", &["Left", "Center"], &mut p.np_title_center);
                changed |= toggle_row(ui, "No-Hand cursor", "Keep the normal arrow over buttons instead of a pointing hand.", &mut p.no_hand_cursor);
                changed |= toggle_row(ui, "Show wave visualizer in the player bar", "A wave in the player bar moves with the music.", &mut p.bar_wave);
                changed |= toggle_row(ui, "Show visualizer in Now Playing", "Spectrum bars over the cover in Now Playing and on the lyrics page.", &mut self.store.visualizer);
                changed |= toggle_row(ui, "Show track credits & audio source", "A Credits tab in Now Playing, with the album and where the song comes from.", &mut self.store.prefs.show_credits);
                changed |= toggle_row(ui, "Reduce motion", "Turn off animations; feels snappier on slow PCs.", &mut self.store.prefs.reduce_motion);
            }
            3 => {
                changed |= choice_row(ui, "Theme mode", &["Black", "Dark"], &mut self.store.dark_bg);
                title(ui, "Accent color", "Used for highlights such as the song that is playing.");
                let (r, _) = ui.allocate_exact_size(vec2(theme::ACCENTS.len() as f32 * 46.0, 46.0), Sense::hover());
                for i in 0..theme::ACCENTS.len() {
                    changed |= self.accent_dot(ui, pos2(r.left() + 20.0 + i as f32 * 46.0, r.center().y), 46.0, i);
                }
                changed |= toggle_row(ui, "Color the player from the cover", "The player bar, Now Playing and the lyrics page take the color of the cover.", &mut self.store.ambient);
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
            4 => {
                let p = &mut self.store.prefs;
                changed |= toggle_row(ui, "Show table columns (Album) in Playlists & Liked Songs", "Album column in wide song lists.", &mut p.album_column);
                changed |= toggle_row(ui, "Show track source logo next to artist", "Says whether a song comes from YouTube Music, SoundCloud or a file.", &mut p.source_logo);
                changed |= toggle_row(ui, "Show track numbers in lists", "Number the rows of playlists and Liked songs.", &mut flip(&mut p.hide_numbers));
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
                changed |= toggle_row(ui, "Jump back in", "Your recent songs, large on Home.", &mut p.jump_back_in);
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
            INTEGRATIONS => {
                let mut on = self.store.discord;
                if toggle_row(ui, "Discord RPC", "Show the song you are listening to on your Discord profile.", &mut on) {
                    self.set_discord(on);
                }
                changed |= toggle_row(ui, "Show artist in Discord status", "Off shows only the song title.", &mut self.store.prefs.discord_artist);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Application ID").color(DIM));
                    let r = ui.add(egui::TextEdit::singleline(&mut self.store.discord_client_id).frame(egui::Frame::new().fill(theme::TRACK).corner_radius(18).inner_margin(egui::Margin::symmetric(14, 8))).desired_width(240.0));
                    if r.lost_focus() {
                        self.set_discord_client();
                    }
                });
                divider(ui);
                title(ui, "Last.fm Scrobbling", "Create an API account at last.fm/api to get a key and a shared secret.");
                let field = |ui: &mut Ui, label: &str, v: &mut String, pass: bool| {
                    ui.horizontal(|ui| {
                        ui.add_sized([110.0, 22.0], egui::Label::new(RichText::new(label).color(DIM)));
                        ui.add(egui::TextEdit::singleline(v).password(pass).frame(egui::Frame::new().fill(theme::TRACK).corner_radius(18).inner_margin(egui::Margin::symmetric(14, 8))).desired_width(300.0)).lost_focus()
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
            STORAGE => {
                let mb = cache_mb(ui);
                title(ui, "Storage usage", &format!("{mb:.0} MB of streamed audio cached."));
                let mut q = self.store.prefs.quality as usize;
                if choice_idx(ui, "Song quality (for songs that are not cached yet)", &["Best", "Normal", "Data saver"], &mut q) {
                    self.set_quality(q as u8);
                    changed = true;
                }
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
            _ => {
                ui.label(RichText::new("Sigil").font(theme::bold(28.0)).color(Color32::WHITE));
                ui.label(RichText::new("Local files, YouTube Music and SoundCloud").color(DIM));
                divider(ui);
                self.update_ui(ui);
                changed |= toggle_row(ui, "Check for updates at start", "Asks GitHub whether a newer version is out.", &mut self.store.prefs.update_check);
                divider(ui);
                title(ui, "Keyboard shortcuts", "Space play/pause \u{2022} Ctrl+\u{2190}/\u{2192} previous/next \u{2022} Alt+\u{2190}/\u{2192} back/forward \u{2022} Ctrl+K search \u{2022} Esc close");
                divider(ui);
                ui.collapsing("License (MIT)", |ui| ui.label(RichText::new(include_str!("../LICENSE")).font(theme::regular(12.0)).color(DIM)));
                ui.collapsing("Font: Inter (SIL Open Font License)", |ui| ui.label(RichText::new(include_str!("../assets/ui/OFL.txt")).font(theme::regular(12.0)).color(DIM)));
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
        let label = RichText::new(format!("Download {}", tools::describe(&missing))).font(theme::semibold(14.0)).color(theme::ink_on(theme::accent()));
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
    theme::text(&p, pos2(r.left(), r.top() + 17.0), Align2::LEFT_CENTER, name, theme::semibold(14.5), Color32::WHITE);
    let g = theme::line(ui, desc, theme::regular(12.5), DIM, w - 80.0);
    p.galley(pos2(r.left(), r.top() + 28.0), g, DIM);
    let sw = Rect::from_center_size(pos2(r.right() - 25.0, r.center().y), vec2(50.0, 30.0));
    if widgets::switch(ui, sw, ("setting", name), *value) {
        *value = !*value;
        return true;
    }
    false
}

/// Card with a name, its value on the right and a range slider. Returns true on release.
fn value_card(ui: &mut Ui, card: Rect, name: &str, v: &mut f32, min: f32, max: f32, fmt: impl Fn(f32) -> String) -> bool {
    let p = ui.painter().clone();
    p.rect_filled(card, 20, ITEM);
    theme::text(&p, pos2(card.left() + 14.0, card.top() + 20.0), Align2::LEFT_CENTER, name, theme::semibold(13.5), Color32::WHITE);
    theme::text(&p, pos2(card.right() - 14.0, card.top() + 20.0), Align2::RIGHT_CENTER, fmt(*v), theme::regular(13.0), DIM);
    let bar = Rect::from_min_max(pos2(card.left() + 14.0, card.top() + 38.0), pos2(card.right() - 14.0, card.top() + 50.0));
    let (resp, new) = widgets::slider(ui, bar, ("value_card", name), (*v - min) / (max - min), true);
    if let Some(n) = new {
        *v = (min + n * (max - min)).round();
    }
    resp.drag_stopped() || resp.clicked()
}

/// Wraps preset chips into rows; returns their rects (relative to the origin) and total height.
fn chip_layout(ui: &Ui, names: &[(String, String)], width: f32) -> (Vec<Rect>, f32) {
    let mut out = Vec::new();
    let (mut x, mut y) = (0.0, 0.0);
    for (_, name) in names {
        let w = theme::line(ui, name, theme::semibold(13.5), TEXT, 240.0).size().x + 28.0;
        if x + w > width && x > 0.0 {
            x = 0.0;
            y += 38.0;
        }
        out.push(Rect::from_min_size(pos2(x, y), vec2(w, 32.0)));
        x += w + 6.0;
    }
    (out, y + 36.0)
}

/// Speed and pitch.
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
        p.rect_filled(card, 20, ITEM);
        let (name, min, max, step, cur) = if kind == 0 { ("Speed", 0.5, 2.0, 0.05, rate) } else { ("Pitch", -12.0, 12.0, 0.5, s.pitch) };
        theme::text(&p, pos2(card.left() + 14.0, card.top() + 20.0), Align2::LEFT_CENTER, name, theme::semibold(13.5), Color32::WHITE);
        let bar = Rect::from_min_max(pos2(card.left() + 14.0, card.top() + 38.0), pos2(card.right() - 14.0, card.top() + 50.0));
        let (resp, new) = widgets::slider(ui, bar, ("tempo", kind), (cur - min) / (max - min), true);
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
        p.rect_filled(mid, 15, white(0.05));
        theme::text(&p, mid.center(), Align2::CENTER_CENTER, label, theme::regular(13.0), Color32::WHITE);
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
    p.rect_filled(card, 20, ITEM);
    theme::text(&p, pos2(card.left() + 14.0, card.center().y), Align2::LEFT_CENTER, "Link speed to pitch", theme::semibold(13.5), Color32::WHITE);
    let sw = Rect::from_center_size(pos2(card.right() - 38.0, card.center().y), vec2(50.0, 30.0));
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
    ui.painter().rect_filled(card, 20, ITEM);
    theme::text(ui.painter(), pos2(card.left() + 14.0, card.center().y), Align2::LEFT_CENTER, "Clear sound", theme::semibold(13.5), Color32::WHITE);
    let sw = Rect::from_center_size(pos2(card.right() - 38.0, card.center().y), vec2(50.0, 30.0));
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

/// Ten thick bars; the middle is 0 dB. Double-click sets a band back to it.
fn eq_bars(ui: &mut Ui, area: Rect, s: &mut FxSettings) -> bool {
    let mut commit = false;
    let cw = area.width() / 10.0;
    let w = (cw * 0.5).min(26.0);
    let (top, bottom) = (area.top(), area.bottom() - 26.0);
    for (i, f) in EQ_FREQS.iter().enumerate() {
        let cx = area.left() + cw * (i as f32 + 0.5);
        let track = Rect::from_min_max(pos2(cx - w / 2.0, top), pos2(cx + w / 2.0, bottom));
        let resp = ui.interact(track.expand2(vec2((cw - w) / 2.0 - 1.0, 4.0)), Id::unique(("eq_band", i)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
        if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on()) {
            let t = ((bottom - pos.y) / (bottom - top)).clamp(0.0, 1.0);
            s.eq[i] = ((t * 24.0 - 12.0) * 2.0).round() / 2.0;
        }
        if resp.double_clicked() {
            s.eq[i] = 0.0;
        }
        commit |= resp.drag_stopped() || resp.clicked();
        let p = ui.painter();
        let r = (w / 2.0) as u8;
        p.rect_filled(track, r, theme::TRACK);
        let hot = resp.hovered() || resp.dragged();
        // At -12 dB the round end of the bar is left.
        let y = (bottom - (s.eq[i] + 12.0) / 24.0 * (bottom - top)).min(bottom - w);
        p.rect_filled(track.with_min_y(y), r, if hot { Color32::WHITE } else { Color32::from_rgb(0xE9, 0xE6, 0xEE) });
        let label = match (hot, *f >= 1000.0) {
            (true, _) => format!("{:+}", s.eq[i]),
            (_, true) => format!("{}k", f / 1000.0),
            _ => format!("{f}"),
        };
        theme::text(p, pos2(cx, area.bottom() - 9.0), Align2::CENTER_CENTER, label, theme::semibold(12.0), if hot { TEXT } else { DIM });
    }
    commit
}

/// Background, title and subtitle of a card.
fn card(ui: &Ui, r: Rect, name: &str, sub: &str) {
    card_beside(ui, r, name, sub, 0.0);
}

/// `card` that keeps `room` free at the right of its title for a switch.
fn card_beside(ui: &Ui, r: Rect, name: &str, sub: &str, room: f32) {
    let p = ui.painter();
    p.rect_filled(r, 28, theme::card());
    if ui.rect_contains_pointer(r) && ui.data(|d| d.get_temp::<Rect>(Id::unique("card_button"))) == Some(r) {
        p.rect_filled(r, 28, white(0.05));
    }
    let g = theme::fit(ui, name, theme::semibold, 19.0, 13.0, TEXT, r.width() - 36.0 - room);
    p.galley(pos2(r.left() + 20.0, r.top() + 29.0 - g.size().y / 2.0), g, TEXT);
    let g = theme::line(ui, sub, theme::semibold(13.0), DIM, r.width() - 36.0);
    p.galley(r.min + vec2(20.0, 42.0), g, DIM);
}

/// Makes a whole card clickable; call it before `card`, which then lights up under the pointer.
fn card_button(ui: &mut Ui, r: Rect, id: &str) -> egui::Response {
    let resp = ui.interact(r, Id::unique(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    if resp.hovered() {
        ui.data_mut(|d| d.insert_temp(Id::unique("card_button"), r));
    }
    resp
}

/// The big value in the lower corner of a card, grey when it is off.
fn big(ui: &Ui, r: Rect, value: &str, on: bool) {
    let c = if on { TEXT } else { Color32::from_rgb(0x8D, 0x8A, 0x94) };
    let g = theme::fit(ui, value, theme::bold, 60.0, 24.0, c, r.width() - 34.0);
    ui.painter().galley(pos2(r.left() + 18.0, r.bottom() - 10.0 - g.size().y), g, c);
}

/// A label with a switch at the right end. Returns true when toggled.
fn switch_line(ui: &mut Ui, r: Rect, name: &str, value: &mut bool) -> bool {
    let g = theme::line(ui, name, theme::semibold(15.0), TEXT, r.width() - 60.0);
    ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, TEXT);
    let sw = Rect::from_center_size(pos2(r.right() - 25.0, r.center().y), vec2(50.0, 30.0));
    if widgets::switch(ui, sw, ("line", name), *value) {
        *value = !*value;
        return true;
    }
    false
}

/// Size of the song cache, read from the disk every few seconds.
fn cache_mb(ui: &Ui) -> f64 {
    let id = Id::unique("cache_mb");
    let now = ui.input(|i| i.time);
    if let Some((at, mb)) = ui.data(|d| d.get_temp::<(f64, f64)>(id)) {
        if now - at < 3.0 {
            return mb;
        }
    }
    let mb = crate::stream::cache_size() as f64 / 1_048_576.0;
    ui.data_mut(|d| d.insert_temp(id, (now, mb)));
    mb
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
    let (r, _) = ui.allocate_exact_size(vec2(w, 74.0), Sense::hover());
    let p = ui.painter().clone();
    theme::text(&p, pos2(r.left(), r.top() + 14.0), Align2::LEFT_CENTER, name, theme::semibold(14.5), Color32::WHITE);
    theme::text(&p, pos2(r.right(), r.top() + 14.0), Align2::RIGHT_CENTER, fmt(*v), theme::regular(13.0), DIM);
    let g = theme::line(ui, desc, theme::regular(12.5), DIM, w);
    p.galley(pos2(r.left(), r.top() + 26.0), g, DIM);
    let bar = Rect::from_min_max(pos2(r.left(), r.top() + 50.0), pos2(r.right(), r.top() + 62.0));
    let id = Id::unique(("slider_row", name));
    // The value is applied when released, so a scale slider doesn't move under the pointer.
    let mut shown = ui.data_mut(|d| d.get_temp::<f32>(id)).unwrap_or(*v);
    let (resp, new) = widgets::slider(ui, bar, ("slider_row", name), (shown - min) / (max - min), true);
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
    theme::text(ui.painter(), pos2(r.left(), r.top() + 14.0), Align2::LEFT_CENTER, name, theme::semibold(14.5), Color32::WHITE);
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
    theme::text(ui.painter(), pos2(r.left(), r.top() + 14.0), Align2::LEFT_CENTER, name, theme::semibold(14.5), Color32::WHITE);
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
