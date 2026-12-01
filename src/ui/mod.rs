pub mod browse;
pub mod installed;
pub mod modals;
pub mod settings;

use crate::app::{ModLauncherApp, Tab};
use crate::models::STEAM_APP_ID;
use eframe::egui::{self, Color32, RichText, Rounding, Stroke};

pub const BG_MAIN: Color32 = Color32::from_rgb(17, 19, 24);
pub const BG_PANEL: Color32 = Color32::from_rgb(23, 26, 33);
pub const BG_CARD: Color32 = Color32::from_rgb(30, 34, 43);
pub const BG_CARD_SELECTED: Color32 = Color32::from_rgb(36, 44, 61);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(45, 50, 62);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(234, 237, 243);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(142, 150, 168);
pub const ACCENT_BLUE: Color32 = Color32::from_rgb(59, 130, 246);
pub const ACCENT_GREEN: Color32 = Color32::from_rgb(34, 197, 94);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 158, 11);
pub const ACCENT_RED: Color32 = Color32::from_rgb(220, 38, 38);

pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.dark_mode = true;
    visuals.window_fill = BG_MAIN;
    visuals.panel_fill = BG_PANEL;
    visuals.extreme_bg_color = Color32::from_rgb(13, 15, 19);
    visuals.faint_bg_color = BG_CARD;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.selection.bg_fill = Color32::from_rgb(37, 99, 235);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_BLUE);

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.rounding = Rounding::same(6.0);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(38, 43, 54);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.rounding = Rounding::same(6.0);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(49, 55, 70);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(72, 80, 99));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.rounding = Rounding::same(6.0);

    visuals.widgets.active.bg_fill = ACCENT_BLUE;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.rounding = Rounding::same(6.0);

    ctx.set_visuals(visuals);

    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(14.0, 7.0);
        style.spacing.window_margin = egui::Margin::same(14.0);
    });
}

pub fn card_frame(selected: bool) -> egui::Frame {
    egui::Frame::none()
        .fill(if selected { BG_CARD_SELECTED } else { BG_CARD })
        .stroke(Stroke::new(
            1.0_f32,
            if selected { ACCENT_BLUE } else { BORDER_SUBTLE },
        ))
        .rounding(Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
}

pub fn primary_button(label: &str, fill: Color32) -> egui::Button<'_> {
    egui::Button::new(RichText::new(label).color(Color32::WHITE).strong()).fill(fill)
}

pub fn modal_frame(ctx: &egui::Context, border: Color32) -> egui::Frame {
    egui::Frame::window(&ctx.style())
        .fill(BG_PANEL)
        .stroke(Stroke::new(1.0_f32, border))
        .rounding(Rounding::same(10.0))
        .inner_margin(egui::Margin::same(16.0))
}

fn nav_tab(app: &mut ModLauncherApp, ui: &mut egui::Ui, tab: Tab, label: &str) {
    let active = app.active_tab == tab;
    let btn = egui::Button::new(
        RichText::new(label)
            .color(if active { Color32::WHITE } else { TEXT_MUTED })
            .strong(),
    )
    .fill(if active { ACCENT_BLUE } else { BG_PANEL })
    .stroke(Stroke::NONE);

    if ui.add(btn).clicked() {
        app.active_tab = tab;
    }
}

pub fn draw_top_bar(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let update_count = app
        .state
        .installed
        .values()
        .filter(|inst| {
            app.catalog
                .mods
                .iter()
                .any(|m| m.id == inst.id && m.version != inst.version)
        })
        .count();

    egui::TopBottomPanel::top("top_bar")
        .frame(
            egui::Frame::none()
                .fill(BG_PANEL)
                .inner_margin(egui::Margin::symmetric(16.0, 10.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some(ref logo) = app.logo_texture {
                    ui.add(
                        egui::Image::new(logo)
                            .fit_to_exact_size(egui::vec2(24.0, 24.0))
                            .rounding(Rounding::same(5.0)),
                    );
                }
                ui.label(RichText::new("Solanin").size(18.0).strong());
                ui.label(RichText::new("Ages of Conflict").size(13.0).color(TEXT_MUTED));
                ui.add_space(14.0);

                nav_tab(app, ui, Tab::Browse, "Browse");
                let installed_label = if update_count > 0 {
                    format!("Installed ({} · {}↑)", app.state.installed.len(), update_count)
                } else {
                    format!("Installed ({})", app.state.installed.len())
                };
                nav_tab(app, ui, Tab::Installed, &installed_label);
                nav_tab(app, ui, Tab::Settings, "Settings");

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(primary_button("▶  Play", ACCENT_GREEN)).clicked() {
                        launch_game(app);
                    }
                    if ui
                        .add_enabled(!app.busy, egui::Button::new("Refresh"))
                        .clicked()
                    {
                        app.trigger_fetch_catalog(ctx.clone());
                    }
                    if let Some(info) = app.available_update.clone() {
                        let label = format!("Update {}", info.version);
                        if ui
                            .add_enabled(!app.updating_app, primary_button(&label, ACCENT_AMBER))
                            .clicked()
                        {
                            app.update_confirm_open = true;
                        }
                    }
                });
            });
        });
}

fn launch_game(app: &mut ModLauncherApp) {
    let launched_via_sh = app
        .state
        .config
        .game_dir
        .as_ref()
        .map(|g| g.join("run_bepinex.sh"))
        .filter(|sh| sh.exists())
        .and_then(|sh| {
            let dir = sh.parent()?.to_path_buf();
            let appid_file = dir.join("steam_appid.txt");
            if !appid_file.exists() {
                let _ = std::fs::write(&appid_file, format!("{STEAM_APP_ID}\n"));
            }
            std::process::Command::new(&sh)
                .current_dir(dir)
                .env("SteamAppId", STEAM_APP_ID)
                .env("SteamGameId", STEAM_APP_ID)
                .spawn()
                .ok()
        })
        .is_some();

    if !launched_via_sh {
        let uri = format!("steam://rungameid/{STEAM_APP_ID}");
        if let Err(e) = open::that(&uri) {
            app.status_message = format!("Could not launch Steam: {e}");
        }
    }
}

pub fn draw_status_bar(app: &ModLauncherApp, ctx: &egui::Context) {
    egui::TopBottomPanel::bottom("status_bar")
        .frame(
            egui::Frame::none()
                .fill(BG_PANEL)
                .inner_margin(egui::Margin::symmetric(16.0, 6.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if app.busy || app.bepinex_installing || app.checking_update || app.updating_app {
                    ui.spinner();
                }
                ui.label(RichText::new(&app.status_message).small().color(TEXT_MUTED));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .small()
                            .color(TEXT_MUTED),
                    );
                });
            });
        });
}
