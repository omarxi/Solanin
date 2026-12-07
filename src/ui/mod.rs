pub mod browse;
pub mod configs;
pub mod installed;
pub mod logs;
pub mod modals;
pub mod settings;
pub mod theme;

use crate::app::{DownloadProgress, ModLauncherApp, Tab};
use crate::mod_manager::set_doorstop_enabled;
use crate::models::STEAM_APP_ID;
use eframe::egui::{self, RichText, Rounding, Stroke};
use theme::{contrast_text, primary_button};

pub fn format_count(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

pub fn format_download_progress(p: &DownloadProgress) -> (f32, String) {
    let mb_done = p.downloaded as f64 / (1024.0 * 1024.0);
    let mb_s = p.bytes_per_sec / (1024.0 * 1024.0);
    let speed_str = if mb_s >= 0.05 {
        format!(" · {mb_s:.1} MB/s")
    } else {
        String::new()
    };
    if let Some(total) = p.total.filter(|t| *t > 0) {
        let frac = (p.downloaded as f32 / total as f32).clamp(0.0, 1.0);
        let pct = (frac * 100.0).round() as u32;
        let mb_total = total as f64 / (1024.0 * 1024.0);
        (
            frac,
            format!(
                "{} — {mb_done:.1} / {mb_total:.1} MB ({pct}%{speed_str})",
                p.label
            ),
        )
    } else {
        (0.0, format!("{} — {mb_done:.1} MB{speed_str}", p.label))
    }
}

fn nav_tab(app: &mut ModLauncherApp, ui: &mut egui::Ui, tab: Tab, label: &str) {
    let p = app.palette();
    let active = app.active_tab == tab;
    let text_col = if active {
        p.accent_primary_text
    } else {
        p.text_muted
    };
    let btn = egui::Button::new(RichText::new(label).color(text_col).strong())
        .fill(if active {
            p.accent_primary
        } else {
            p.bg_panel
        })
        .rounding(Rounding::same(p.rounding_btn))
        .stroke(Stroke::NONE);

    if ui.add(btn).clicked() {
        app.active_tab = tab;
        if tab == Tab::Configs {
            app.refresh_config_list();
        } else if tab == Tab::Logs {
            app.refresh_logs();
        }
    }
}

pub fn draw_top_bar(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let p = app.palette();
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
                .fill(p.bg_panel)
                .stroke(Stroke::new(p.stroke_width, p.border_subtle))
                .inner_margin(egui::Margin::symmetric(14.0, 9.0)),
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
                ui.label(
                    RichText::new("Solanin")
                        .size(18.0)
                        .strong()
                        .color(p.text_primary),
                );
                if ui.available_width() > 760.0 {
                    ui.label(
                        RichText::new("Ages of Conflict")
                            .size(12.5)
                            .color(p.text_muted),
                    );
                }
                ui.add_space(6.0);

                nav_tab(app, ui, Tab::Browse, "Browse");
                let installed_label = if update_count > 0 {
                    format!(
                        "Installed ({} · {}↑)",
                        app.state.installed.len(),
                        update_count
                    )
                } else {
                    format!("Installed ({})", app.state.installed.len())
                };
                nav_tab(app, ui, Tab::Installed, &installed_label);
                nav_tab(app, ui, Tab::Configs, "Configs");
                nav_tab(app, ui, Tab::Logs, "Logs");
                nav_tab(app, ui, Tab::Settings, "Settings");

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    draw_split_play_button(app, ui);

                    if ui
                        .add_enabled(!app.busy, egui::Button::new("Refresh"))
                        .clicked()
                    {
                        app.trigger_fetch_catalog(ctx.clone());
                    }
                    if let Some(info) = app.available_update.clone() {
                        let label = format!("Update {}", info.version);
                        if ui
                            .add_enabled(
                                !app.updating_app,
                                primary_button(p, &label, p.accent_amber),
                            )
                            .clicked()
                        {
                            app.update_confirm_open = true;
                        }
                    }
                });
            });
        });
}

fn draw_split_play_button(app: &mut ModLauncherApp, ui: &mut egui::Ui) {
    let p = app.palette();
    let popup_id = ui.make_persistent_id("play_mode_dropdown");
    let is_open = ui.memory(|m| m.is_popup_open(popup_id));
    let prev_spacing = ui.spacing().item_spacing.x;
    ui.spacing_mut().item_spacing.x = 1.0;

    let r = p.rounding_btn;
    let btn_h = 28.0_f32;

    // Right half: dropdown arrow button with crisp painted vector triangle (▼ / ▲)
    let (arrow_rect, arrow_resp) =
        ui.allocate_exact_size(egui::vec2(28.0, btn_h), egui::Sense::click());
    let arrow_fill = if arrow_resp.hovered() || is_open {
        p.accent_green
    } else {
        p.accent_green_dark
    };
    ui.painter().rect_filled(
        arrow_rect,
        Rounding {
            nw: 0.0,
            sw: 0.0,
            ne: r,
            se: r,
        },
        arrow_fill,
    );
    let c = arrow_rect.center();
    let hw = 4.6_f32;
    let hh = 2.8_f32;
    let tri = if is_open {
        vec![
            egui::pos2(c.x, c.y - hh),
            egui::pos2(c.x - hw, c.y + hh),
            egui::pos2(c.x + hw, c.y + hh),
        ]
    } else {
        vec![
            egui::pos2(c.x - hw, c.y - hh),
            egui::pos2(c.x + hw, c.y - hh),
            egui::pos2(c.x, c.y + hh),
        ]
    };
    ui.painter().add(egui::Shape::convex_polygon(
        tri,
        contrast_text(arrow_fill),
        Stroke::NONE,
    ));
    let arrow_resp = arrow_resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Launch options (Modded / Vanilla)");
    if arrow_resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }

    // Left half: primary Play button
    let play_btn = egui::Button::new(
        RichText::new("▶  Play")
            .color(contrast_text(p.accent_green))
            .strong(),
    )
    .fill(p.accent_green)
    .min_size(egui::vec2(78.0, btn_h))
    .rounding(Rounding {
        nw: r,
        sw: r,
        ne: 0.0,
        se: 0.0,
    })
    .stroke(Stroke::NONE);
    if ui
        .add(play_btn)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        launch_game(app, false);
    }

    ui.spacing_mut().item_spacing.x = prev_spacing;

    egui::popup_below_widget(
        ui,
        popup_id,
        &arrow_resp,
        egui::PopupCloseBehavior::CloseOnClick,
        |ui| {
            ui.set_min_width(185.0);
            if ui
                .button(RichText::new("▶  Play Modded").strong().color(p.accent_green))
                .clicked()
            {
                launch_game(app, false);
            }
            if ui
                .button(RichText::new("▶  Play Vanilla (No Mods)").color(p.text_primary))
                .on_hover_text("Launch Ages of Conflict temporarily without BepInEx / plugins")
                .clicked()
            {
                launch_game(app, true);
            }
        },
    );
}

fn launch_game(app: &mut ModLauncherApp, vanilla: bool) {
    if vanilla {
        if let Some(ref game_dir) = app.state.config.game_dir {
            let linux_bin = game_dir.join("Ages of Conflict.x86_64");
            if linux_bin.exists() {
                let appid_file = game_dir.join("steam_appid.txt");
                if !appid_file.exists() {
                    let _ = std::fs::write(&appid_file, format!("{STEAM_APP_ID}\n"));
                }
                match std::process::Command::new(&linux_bin)
                    .current_dir(game_dir)
                    .env("SteamAppId", STEAM_APP_ID)
                    .env("SteamGameId", STEAM_APP_ID)
                    .spawn()
                {
                    Ok(_) => {
                        app.status_message = "Launched Ages of Conflict (Vanilla)".to_string();
                        return;
                    }
                    Err(e) => {
                        app.status_message = format!("Could not launch vanilla binary: {e}");
                        return;
                    }
                }
            }

            #[cfg(target_os = "macos")]
            if let Ok(entries) = std::fs::read_dir(game_dir) {
                if let Some(app_bundle) = entries
                    .flatten()
                    .map(|e| e.path())
                    .find(|p| p.is_dir() && p.extension().and_then(|s| s.to_str()) == Some("app"))
                {
                    if let Err(e) = open::that(&app_bundle) {
                        app.status_message = format!("Could not launch vanilla app: {e}");
                    } else {
                        app.status_message = "Launched Ages of Conflict (Vanilla)".to_string();
                    }
                    return;
                }
            }

            if let Err(e) = set_doorstop_enabled(game_dir, false) {
                app.status_message = e;
                return;
            }
        }

        let uri = format!("steam://rungameid/{STEAM_APP_ID}");
        match open::that(&uri) {
            Ok(()) => {
                app.status_message =
                    "Launching Vanilla via Steam (BepInEx paused until you click Play Modded)"
                        .to_string();
            }
            Err(e) => {
                app.status_message = format!("Could not launch Steam: {e}");
            }
        }
        return;
    }

    if let Some(ref game_dir) = app.state.config.game_dir {
        let _ = set_doorstop_enabled(game_dir, true);
    }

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

    if launched_via_sh {
        app.status_message = "Launched Ages of Conflict (Modded)".to_string();
    } else {
        let uri = format!("steam://rungameid/{STEAM_APP_ID}");
        if let Err(e) = open::that(&uri) {
            app.status_message = format!("Could not launch Steam: {e}");
        } else {
            app.status_message = "Launching Ages of Conflict (Modded)...".to_string();
        }
    }
}

pub fn draw_status_bar(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let p = app.palette();

    egui::TopBottomPanel::bottom("status_bar")
        .frame(
            egui::Frame::none()
                .fill(p.bg_panel)
                .stroke(Stroke::new(p.stroke_width, p.border_subtle))
                .inner_margin(egui::Margin::symmetric(16.0, 6.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some(ref prog) = app.download_progress {
                    let (frac, text) = format_download_progress(prog);
                    if prog.total.is_some() {
                        ui.add(
                            egui::ProgressBar::new(frac)
                                .desired_width(180.0)
                                .desired_height(14.0)
                                .fill(p.accent_primary)
                                .rounding(Rounding::same(p.rounding_btn)),
                        );
                    } else {
                        ui.spinner();
                    }
                    ui.label(RichText::new(text).small().color(p.text_primary));
                } else {
                    if app.busy || app.bepinex_installing || app.checking_update || app.updating_app
                    {
                        ui.spinner();
                    }
                    ui.label(RichText::new(&app.status_message).small().color(p.text_muted));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .small()
                            .color(p.text_muted),
                    );
                });
            });
        });
}
