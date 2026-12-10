//! An app's details page: a card that pops up in the middle of the window over a dimmed grid, with
//! arrows to the next and previous app and a click anywhere outside it to close. Hand-written copy
//! comes from `core::details`; the live facts (version, date, download size, release
//! notes) from the app's latest GitHub release.

use lantern_core::LanternApp;
use std::sync::Arc;

use egui::{Color32, CornerRadius, Id, Margin, Order, Rect, RichText, Sense, Stroke, Ui, emath::easing, pos2, vec2};
use lantern_core::details::AppDetails;
use lantern_core::platform::pick_asset;
use lantern_core::protocol::Command;
use lantern_core::status::AppStatus;

use crate::app::LauncherUi;
use crate::i18n::{current, tr_ctx};
use crate::model::AppEntry;
use crate::theme::{self, Tokens, rgb};
use crate::views::date_text;
use crate::widgets::{self, Glyph, Kind};

const PAD: f32 = theme::PAD;
/// As tall as the name, headline, "Like …" and version lines beside it, so the icon fills the row.
const ICON: f32 = 76.0;
const SLIDE_SECS: f32 = 0.22;
/// The width of the main button and its menu in the page's top, when the page is wide.
const ACTION_W: f32 = 300.0;
const PLATFORM_ICON_SIZE: f32 = 18.0;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DetailTab {
    #[default]
    Overview,
    Notes,
    Manage,
}

fn platform_icons(ui: &mut Ui, platforms: &str, t: &Tokens) {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = PLATFORM_ICON_SIZE;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(5.0, 3.0);
            for name in platforms.split(',').map(str::trim).filter(|name| !name.is_empty()) {
                if let Some(icon) = crate::icons::platform(name) {
                    let image =
                        egui::Image::new(icon).fit_to_exact_size(vec2(PLATFORM_ICON_SIZE, PLATFORM_ICON_SIZE)).tint(t.ink_strong).alt_text(name);
                    let response = ui.add(image);
                    let mut tooltip = egui::Tooltip::for_enabled(&response);
                    let frame = egui::Frame::popup(ui.style()).corner_radius(CornerRadius::ZERO).fill(t.bg).stroke(t.hairline());
                    tooltip.popup = tooltip.popup.align(egui::emath::RectAlign::TOP).frame(frame);
                    tooltip.show(|ui| ui.label(name));
                } else {
                    ui.label(RichText::new(name).size(14.0).color(t.ink_strong));
                }
            }
        });
    });
}

impl LauncherUi {
    /// Draws the drawer for `self.detail`, sliding in and out. Call it every frame, after the
    /// main panels, so it covers them.
    pub(crate) fn details_drawer(&mut self, ctx: &egui::Context) {
        if let Some(id) = &self.detail
            && self.detail_shown.as_ref() != Some(id)
        {
            self.detail_shown = Some(id.clone());
            self.detail_tab = DetailTab::Overview;
        }
        // Asked every frame, even while closed, so the first opening starts from 0 and slides.
        let open = self.detail.is_some();
        let slide = if self.reduce_motion { 0.0 } else { SLIDE_SECS };
        let k = ctx.animate_bool_with_time_and_easing(Id::unique("details-slide"), open, slide, easing::cubic_out);
        let Some(id) = self.detail_shown.clone() else { return };
        let Some(details) = self.backend.catalog_details(&id) else {
            self.detail = None;
            self.detail_catalog_navigation = false;
            self.detail_shown = None;
            return;
        };
        if k <= 0.0 && !open {
            self.detail_shown = None;
            return;
        }
        if self.entry(&id).is_none() {
            return;
        }
        self.details_keys(ctx, open);

        let t = Tokens::get(ctx);
        // Keep both the page and its hit-blocking backdrop below the launcher header.
        let area = crate::sheet::content_rect(ctx);
        let width = (area.width() - 32.0).clamp(320.0, 960.0).min(area.width());
        let height = (area.height() - 16.0).clamp(1.0, 712.0);
        let panel = Rect::from_center_size(area.center() + vec2(0.0, (1.0 - k) * 24.0), vec2(width, height));
        self.details_scrim(ctx, area, k, &t);
        self.details_page(ctx, details, &id, panel, k, &t);
    }

    /// The card: the panel's chrome and the scrollable page inside it, at `panel`.
    fn details_page(&mut self, ctx: &egui::Context, details: &AppDetails, id: &str, panel: Rect, k: f32, t: &Tokens) {
        let entry = self.entry(id).cloned();
        let Some(entry) = entry else { return };
        let wide = panel.width() >= theme::PAGE_COLUMNS_FROM;
        let (previous, next) = self.neighbour_apps(id);
        egui::Area::new(Id::unique("details-drawer"))
            .order(Order::Foreground)
            .fixed_pos(panel.min)
            .constrain(false)
            .role(egui::Role::Dialog)
            .accessible_name(format!("{}: {}", tl!("App details"), entry.app.name))
            .show(ctx, |ui| {
                ui.set_min_size(panel.size());
                ui.set_max_size(panel.size());
                ui.set_opacity(k.clamp(0.0, 1.0));
                ui.set_clip_rect(ui.clip_rect().intersect(crate::sheet::content_rect(ctx)));
                let painter = ui.painter();
                painter.add(theme::shadow(t).as_shape(panel, CornerRadius::ZERO));
                painter.rect_filled(panel, CornerRadius::ZERO, t.surface);
                painter.rect_stroke(panel, CornerRadius::ZERO, Stroke::new(1.0, t.line_strong), egui::StrokeKind::Inside);

                // Keep the scroll area inside the border, including when its contents request extra width.
                let interior = panel.shrink(1.0);
                let clip = ui.clip_rect().intersect(interior);
                ui.scope_builder(egui::UiBuilder::new().max_rect(interior), |ui| {
                    ui.set_clip_rect(clip);
                    // One scroll position per app, so the next app opens at its top.
                    let page_visuals = crate::sheet::accent_scroll(ui, t, t.app_ink(entry.app));
                    // Anchor the track to the drawer edge even when a child needs extra width.
                    // Reserve a gutter so the track never paints over the controls.
                    let scroll = &mut ui.spacing_mut().scroll;
                    scroll.floating = true;
                    scroll.floating_width = scroll.bar_width;
                    scroll.floating_allocated_width = scroll.bar_width + scroll.bar_inner_margin;
                    scroll.dormant_handle_opacity = 1.0;
                    scroll.active_handle_opacity = 1.0;
                    scroll.dormant_background_opacity = 1.0;
                    scroll.active_background_opacity = 1.0;
                    scroll.interact_background_opacity = 1.0;
                    let fixed = wide && interior.height() >= 480.0;
                    let scroll_id = ("details-scroll", id, self.detail_tab as u8);
                    let state = egui::scroll_area::State::load(ctx, ui.make_persistent_id(scroll_id));
                    let compact = fixed && state.is_some_and(|s| s.clamped_offset().y > 32.0);
                    if fixed {
                        if compact {
                            egui::Frame::new().inner_margin(16).show(ui, |ui| {
                                ui.set_min_height(if entry.job.is_some() { 80.0 } else { 40.0 });
                                ui.horizontal(|ui| {
                                    widgets::wordmark(ui, entry.app, 18.0);
                                    self.hero_top_row(ui, (previous.as_deref(), next.as_deref()), t);
                                });
                                if entry.job.is_some() {
                                    ui.horizontal(|ui| {
                                        self.actions_in(
                                            ui,
                                            &entry,
                                            &entry.status(self.platform, self.caps.manage_apps),
                                            ui.available_width(),
                                            crate::views::Place::Details,
                                        )
                                    });
                                }
                            });
                        } else {
                            self.details_hero(ui, &entry, details, t, (previous.as_deref(), next.as_deref()), wide);
                        }
                    }
                    let footer = if fixed { 72.0 } else { 0.0 };
                    egui::ScrollArea::vertical()
                        .id_salt(scroll_id)
                        .max_width(interior.width())
                        .max_height((interior.bottom() - ui.cursor().top() - footer).max(1.0))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            *ui.visuals_mut() = page_visuals;
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 8.0;
                            if !fixed {
                                self.details_hero(ui, &entry, details, t, (previous.as_deref(), next.as_deref()), wide);
                            }
                            egui::Frame::new().inner_margin(Margin::same(PAD as i8)).show(ui, |ui| {
                                use DetailTab::*;
                                let tabs = [(Overview, tl!("Overview")), (Notes, tl!("Release notes")), (Manage, tl!("Manage"))];
                                ui.horizontal_wrapped(|ui| {
                                    widgets::cells(
                                        ui,
                                        &mut self.detail_tab,
                                        &tabs.map(|(tab, label)| (tab, widgets::Cell { label, tip: label, count: None })),
                                    );
                                });
                                ui.add_space(16.0);
                                match self.detail_tab {
                                    Overview => self.details_body(ui, &entry, details, wide, t),
                                    Notes => self.detail_release_history(ui, &entry),
                                    Manage => self.detail_management(ui, &entry),
                                }
                                if !fixed {
                                    link_buttons(ui, entry.app);
                                }
                            });
                        });
                    if fixed {
                        egui::Frame::new().inner_margin(Margin::symmetric(24, 12)).show(ui, |ui| link_buttons(ui, entry.app));
                    }
                });
            });
    }

    fn detail_release_history(&mut self, ui: &mut Ui, entry: &AppEntry) {
        let id = entry.app.id;
        self.request_versions(id);
        let releases = match self.version_lists.get(id) {
            Some(Ok(releases)) if !releases.is_empty() => releases.as_slice(),
            Some(Err(error)) => {
                ui.label(error);
                return;
            }
            _ => entry.release().map(std::slice::from_ref).unwrap_or_default(),
        };
        if releases.is_empty() {
            ui.label(tl!("No release published yet"));
        }
        for release in releases {
            ui.heading(&release.tag);
            if let Some(at) = release.published_at {
                ui.label(date_text(at));
            }
            crate::notes::show_scaled(ui, &release.notes, 1.0);
            ui.separator();
        }
    }

    fn detail_management(&mut self, ui: &mut Ui, entry: &AppEntry) {
        let id = entry.app.id;
        if widgets::button(ui, tl!("Choose version"), Kind::Secondary, 0.0).clicked() {
            self.open_versions(id);
        }
        if let Some(install) = &entry.installed {
            ui.label(&install.location);
            if self.caps.manage_apps {
                let status = entry.status(self.platform, true);
                self.menu_open(ui, id);
                self.menu_installed(ui, entry, &status, self.caps.reveal_label);
            }
        }
    }

    /// The page below the hero: the story, features and release facts, in two columns when the
    /// card is wide and stacked when it isn't.
    fn details_body(&mut self, ui: &mut Ui, entry: &AppEntry, details: &AppDetails, wide: bool, t: &Tokens) {
        ui.set_width(ui.available_width());
        if wide && ui.ctx().content_rect().width() >= 1200.0 {
            let width = ui.available_width();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                ui.vertical(|ui| {
                    ui.set_width((width * 0.62).floor());
                    ui.spacing_mut().item_spacing.y = 14.0;
                    ui.label(widgets::heading(tl!("About this app"), 16.0, t.ink));
                    for paragraph in details.paragraphs() {
                        ui.add(egui::Label::new(RichText::new(tr_ctx(current(), entry.app.id, paragraph)).color(t.muted)).wrap());
                    }
                    if let Some(release) = entry.release() {
                        ui.add_space(8.0);
                        ui.label(widgets::heading(&format!("{} · {}", tl!("Release notes"), release.version_label()), 16.0, t.ink));
                        if let Some(at) = release.published_at {
                            ui.small(date_text(at));
                        }
                        crate::notes::show_in_details(ui, &release.notes);
                    }
                });
                ui.vertical(|ui| {
                    ui.set_width((width * 0.38 - 24.0).floor());
                    ui.spacing_mut().item_spacing.y = 12.0;
                    ui.label(widgets::heading(tl!("Installation"), 16.0, t.ink));
                    let size = self.backend.download_size(entry.app.id).map(|(_, bytes)| widgets::human_bytes(bytes));
                    let date = entry.release().and_then(|r| r.published_at).map(date_text);
                    for (label, value) in [
                        (tl!("Installed version"), entry.installed_label()),
                        (tl!("Latest version"), entry.latest_label()),
                        (tl!("Released"), date),
                        (tl!("Download"), size),
                    ] {
                        if let Some(value) = value {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(label).color(t.muted));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(value));
                            });
                        }
                    }
                    self.request_versions(entry.app.id);
                    let label = ui.label(tl!("Choose version"));
                    self.version_combo(ui, entry.app.id, entry.app, ui.available_width(), label.id);
                });
            });
            ui.add_space(20.0);
            features(ui, details, entry.app, t);
            return;
        }
        if wide {
            // The story and features share the left side, and the release facts take the right.
            let gap = theme::COLUMN_GAP;
            let total = ui.available_width();
            let left_w = ((total - gap) * 0.58).floor();
            let right_w = total - gap - left_w;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.vertical(|ui| {
                    ui.set_width(left_w);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    for p in details.paragraphs() {
                        ui.add(egui::Label::new(RichText::new(tr_ctx(current(), details.id, p)).size(14.5).color(t.ink)).wrap());
                    }
                    ui.add_space(14.0);
                    features(ui, details, entry.app, t);
                });
                ui.vertical(|ui| {
                    ui.set_width(right_w);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    self.release_section(ui, entry, details, t, 2);
                });
            });
        } else {
            for p in details.paragraphs() {
                ui.add(egui::Label::new(RichText::new(tr_ctx(current(), details.id, p)).size(14.5).color(t.ink)).wrap());
            }
            ui.add_space(14.0);
            features(ui, details, entry.app, t);
            ui.add_space(14.0);
            self.release_section(ui, entry, details, t, 2);
        }
    }

    /// The apps before and after `id` in the order the grid shows them (wrapping round), among
    /// those that have a page.
    fn neighbour_apps(&self, id: &str) -> (Option<String>, Option<String>) {
        let ids: Vec<&str> = self.visible_ids().into_iter().filter(|i| self.backend.catalog_details(i).is_some()).collect();
        if self.detail_catalog_navigation || !ids.contains(&id) {
            // The open app keeps its place in the catalog even when a filter now hides it (Hide
            // App while the drawer is open); only the apps offered as neighbours must be searchable.
            let catalog: Vec<&AppEntry> = self.entries.iter().filter(|e| self.backend.catalog_details(e.app.id).is_some()).collect();
            let Some(at) = catalog.iter().position(|e| e.app.id == id) else { return (None, None) };
            let n = catalog.len();
            let eligible = catalog.iter().filter(|e| self.searchable(e)).count() + usize::from(!self.searchable(catalog[at]));
            if eligible < 2 {
                return (None, None);
            }
            let step = |forward: bool| {
                (1..n)
                    .map(|k| catalog[if forward { (at + k) % n } else { (at + n - k) % n }])
                    .find(|e| self.searchable(e))
                    .map(|e| e.app.id.to_string())
            };
            return (step(false), step(true));
        }
        let Some(at) = ids.iter().position(|i| *i == id) else { return (None, None) };
        if ids.len() < 2 {
            return (None, None);
        }
        let n = ids.len();
        let around = |i: usize| ids.get(i % n).map(|s| (*s).to_string());
        (around(at + n - 1), around(at + 1))
    }

    /// Esc closes the drawer, unless a dialog is open over it.
    fn details_keys(&mut self, ctx: &egui::Context, open: bool) {
        if !open || self.dialog.is_some() {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.detail = None;
            self.detail_catalog_navigation = false;
        }
    }

    /// The page behind the drawer, dimmed (egui can't blur what is under a layer); a click on it closes the drawer.
    fn details_scrim(&mut self, ctx: &egui::Context, area: Rect, k: f32, t: &Tokens) {
        egui::Area::new(Id::unique("details-scrim")).order(Order::Middle).fixed_pos(area.min).constrain(false).show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(area.size(), Sense::click());
            ui.painter().rect_filled(rect, CornerRadius::ZERO, theme::scrim(t, k));
            if resp.on_hover_cursor(egui::CursorIcon::Default).clicked() {
                self.detail = None;
                self.detail_catalog_navigation = false;
            }
        });
    }

    /// The drawer's top: a wash of the app's colour under a 2 px rule, the close button, the name,
    /// version and main button, and the app's links.
    fn details_hero(&mut self, ui: &mut Ui, entry: &AppEntry, details: &AppDetails, t: &Tokens, around: (Option<&str>, Option<&str>), wide: bool) {
        let status = entry.status(self.platform, self.caps.manage_apps);
        if wide && ui.ctx().content_rect().width() >= 1200.0 {
            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 232.0), Sense::hover());
            ui.painter().rect_filled(area, CornerRadius::ZERO, t.surface);
            let close = Rect::from_min_size(area.right_top() + vec2(-172.0, 16.0), vec2(152.0, 36.0));
            let mut tools = ui.new_child(egui::UiBuilder::new().max_rect(close).layout(egui::Layout::left_to_right(egui::Align::Center)));
            self.hero_top_row(&mut tools, around, t);
            let icon = Rect::from_min_size(area.min + vec2(28.0, 52.0), vec2(76.0, 76.0));
            if let Some(image) = crate::icons::app_image(ui.ctx(), entry.app.id, true) {
                image.corner_radius(16).paint_at(ui, icon);
            }
            let identity = Rect::from_min_max(icon.right_top() + vec2(20.0, 0.0), area.right_bottom() - vec2(80.0, 85.0));
            let mut text = ui.new_child(egui::UiBuilder::new().max_rect(identity).layout(egui::Layout::top_down(egui::Align::Min)));
            widgets::wordmark(&mut text, entry.app, 24.0);
            text.label(tr_ctx(current(), entry.app.id, entry.app.tagline));
            text.small(crate::i18n::fmt(tl!("by {name}"), &[("name", entry.app.publisher)]));
            let action = Rect::from_min_size(area.right_bottom() - vec2(340.0, 76.0), vec2(312.0, 36.0));
            let mut actions = ui.new_child(egui::UiBuilder::new().max_rect(action).layout(egui::Layout::left_to_right(egui::Align::Center)));
            self.actions_in(&mut actions, entry, &status, action.width(), crate::views::Place::Details);
            if let Some(f) = entry.transfer_progress() {
                ui.painter().rect_filled(
                    Rect::from_min_size(area.left_bottom() - vec2(0.0, 2.0), vec2(f * area.width(), 2.0)),
                    CornerRadius::ZERO,
                    t.transfer_active,
                );
            }
            ui.painter().hline(area.x_range(), area.bottom() - 0.5, t.hairline());
            return;
        }
        let hero = egui::Frame::new().fill(t.surface).inner_margin(Margin::same(PAD as i8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                widgets::hud(ui, tl!("App details"), t.faint);
                self.hero_top_row(ui, around, t);
            });
            self.hero_identity(ui, entry, details, &status, t, wide);
            ui.add_space(14.0);
            // The menu leaves out the links: they are the buttons right below.
            if !wide {
                let row_w = ui.available_width();
                ui.horizontal(|ui| self.actions_in(ui, entry, &status, row_w, crate::views::Place::Details));
            }
        });
        let r = hero.response.rect;
        ui.painter().hline(r.x_range(), r.bottom() - 0.5, t.hairline());
    }

    /// The close button and the previous / next pair, right-aligned in the hero's top row.
    fn hero_top_row(&mut self, ui: &mut Ui, around: (Option<&str>, Option<&str>), t: &Tokens) {
        // Right to left: next, then previous, so they read as a pair before the close.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::glyph_button(ui, Glyph::Close, tl!("Close (Esc)")).clicked() {
                self.detail = None;
                self.detail_catalog_navigation = false;
            }
            if let (_, Some(next)) = around
                && step_button(ui, false, tl!("Next app"), t)
            {
                self.detail = Some(next.to_string());
            }
            if let (Some(previous), _) = around
                && step_button(ui, true, tl!("Previous app"), t)
            {
                self.detail = Some(previous.to_string());
            }
        });
    }

    /// The icon, name, headline and version line, with the main action button beside them when
    /// the page is wide.
    fn hero_identity(&mut self, ui: &mut Ui, entry: &AppEntry, details: &AppDetails, status: &AppStatus, t: &Tokens, wide: bool) {
        let app = entry.app;
        let hero_w = ui.available_width();
        ui.horizontal(|ui| {
            if let Some(icon) = crate::icons::app(app.id) {
                // Decorative: the wordmark beside it carries the app name.
                ui.add(egui::Image::new(icon).fit_to_exact_size(vec2(ICON, ICON)));
            }
            ui.add_space(8.0);
            // Beside the buttons when the page is wide: the text keeps what they leave.
            let text_w = if wide { (hero_w - ICON - 16.0 - ACTION_W - 24.0).max(200.0) } else { (hero_w - ICON - 16.0).max(40.0) };
            ui.vertical(|ui| {
                ui.set_width(text_w);
                ui.spacing_mut().item_spacing.y = 5.0;
                ui.horizontal(|ui| {
                    widgets::wordmark(ui, app, theme::PAGE_TITLE);
                });
                ui.add(egui::Label::new(RichText::new(tr_ctx(current(), details.id, details.headline)).size(15.0).color(t.ink)).wrap());
                // "Version 0.5.0 · Oct 8, 2026", or the installed-versus-latest line.
                let version = crate::views::version_line(entry, status);
                if !version.trim().is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(version).size(12.5).color(t.muted));
                        self.version_lock(ui, app.id);
                    });
                }
            });
            if wide {
                // The main button and its menu, at the right, level with the name.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.allocate_ui_with_layout(vec2(ACTION_W, theme::CONTROL_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        self.actions_in(ui, entry, status, ACTION_W, crate::views::Place::Details);
                    });
                });
            }
        });
    }

    /// The facts of the latest release in cells, then its notes.
    fn release_section(&self, ui: &mut Ui, entry: &AppEntry, details: &AppDetails, t: &Tokens, per_row: usize) {
        widgets::eyebrow(ui, "02", tl!("Latest release"));
        ui.add_space(4.0);
        let Some(r) = entry.release() else {
            ui.label(RichText::new(tl!("No release published yet")).color(t.muted));
            return;
        };
        let size = self.platform.and_then(|p| {
            let stems: Vec<&str> = entry.app.stems().collect();
            pick_asset(r, &stems, p, p.default_kinds()).map(|(a, _)| widgets::human_bytes(a.size))
        });
        let version = r.version.as_ref().map_or_else(|| r.tag.clone(), |v| v.to_string());
        let released = r.published_at.map(date_text);
        let facts = [
            (tl!("Version"), Some(version.as_str()), false),
            (tl!("Released"), released.as_deref(), false),
            (tl!("Download"), size.as_deref(), false),
            (tl!("Platforms"), Some(details.platforms), true),
        ]
        .into_iter()
        .filter_map(|(label, value, platforms)| value.filter(|value| !value.trim().is_empty()).map(|value| (label, value, platforms)))
        .collect::<Vec<_>>();
        let per_row = per_row.min(facts.len().max(1));
        for pair in facts.chunks(per_row) {
            let boxes = ui.columns(per_row, |cols| {
                cols.iter_mut()
                    .zip(pair)
                    .map(|(col, (label, value, platforms))| {
                        egui::Frame::new()
                            .inner_margin(theme::BOX_MARGIN)
                            .show(col, |ui| {
                                ui.set_width(ui.available_width());
                                ui.set_min_height(32.0);
                                ui.spacing_mut().item_spacing.y = 2.0;
                                widgets::hud(ui, label, t.faint);
                                if *platforms {
                                    platform_icons(ui, value, t);
                                } else {
                                    ui.add(egui::Label::new(RichText::new(*value).size(14.0).color(t.ink_strong)).wrap());
                                }
                            })
                            .response
                            .rect
                    })
                    .collect::<Vec<_>>()
            });
            // If a value wraps, extend the other outlines to the same bottom edge.
            let bottom = boxes.iter().map(Rect::bottom).fold(f32::NEG_INFINITY, f32::max);
            for mut rect in boxes {
                rect.max.y = bottom;
                ui.painter().rect_stroke(rect, CornerRadius::ZERO, t.hairline(), egui::StrokeKind::Inside);
            }
        }
        ui.add_space(4.0);
        widgets::eyebrow(ui, "03", tl!("What's Changed"));
        crate::notes::show_in_details(ui, &r.notes);
    }
}

/// A square header-style button with a chevron: previous (`left`) or next app. True when clicked.
fn step_button(ui: &mut Ui, left: bool, tip: &str, t: &Tokens) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(theme::CONTROL_H, theme::CONTROL_H), Sense::click());
    let (fill, ink) = if resp.hovered() { (t.invert_bg, t.invert_fg) } else { (Color32::TRANSPARENT, t.muted) };
    let painter = ui.painter();
    painter.rect(rect, CornerRadius::ZERO, fill, t.hairline(), egui::StrokeKind::Inside);
    let (c, s) = (rect.center(), if left { -1.0 } else { 1.0 });
    painter.add(egui::Shape::line(
        vec![pos2(c.x - s * 3.0, c.y - 5.5), pos2(c.x + s * 3.0, c.y), pos2(c.x - s * 3.0, c.y + 5.5)],
        Stroke::new(1.75, ink),
    ));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked()
}

/// The app's links as a row of buttons each as wide as its label; the ↗ says each opens the
/// browser, like the links on the cards.
fn link_buttons(ui: &mut Ui, app: &LanternApp) {
    let links = [(tl!("Website"), app.website()), (tl!("GitHub"), app.repo_url()), (tl!("Releases"), app.releases_url())];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (label, url) in links {
            if widgets::button(ui, &format!("{label} ↗"), Kind::Secondary, 0.0).on_hover_text(url.as_str()).clicked() {
                widgets::open_external_link(ui.ctx(), &url);
            }
        }
    });
}

/// The numbered feature cells.
fn features(ui: &mut Ui, details: &AppDetails, app: &LanternApp, t: &Tokens) {
    widgets::eyebrow(ui, "01", tl!("Features"));
    ui.add_space(4.0);
    for (i, f) in details.features.iter().enumerate() {
        egui::Frame::new().stroke(t.hairline()).inner_margin(theme::BOX_MARGIN).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.horizontal(|ui| {
                widgets::hud(ui, &format!("{:02}", i + 1), t.app_ink(app));
                ui.label(RichText::new(tr_ctx(current(), details.id, f.title)).size(15.0).family(theme::semibold()).color(t.ink_strong));
            });
            ui.add(egui::Label::new(RichText::new(tr_ctx(current(), details.id, f.text)).size(13.5).color(t.muted)).wrap());
        });
    }
}
