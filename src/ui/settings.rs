use crate::app::ModLauncherApp;
use crate::catalog::save_state;
use crate::mod_manager::{import_untracked_plugins, is_bepinex_installed};
use crate::models::DEFAULT_CATALOG_URL;
use crate::net::open_external_url;
use crate::paths::detect_game_dir;
use crate::ui::{card_frame, primary_button, ACCENT_BLUE, BG_MAIN, TEXT_MUTED};
use eframe::egui::{self, RichText};
use std::path::PathBuf;

pub fn draw(app: &mut ModLauncherApp, ctx: &egui::Context) {
    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(BG_MAIN)
                .inner_margin(egui::Margin::symmetric(24.0, 18.0)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.set_max_width(680.0);
                ui.label(RichText::new("Settings").size(20.0).strong());
                ui.add_space(10.0);

                card_frame(false).show(ui, |ui| {
                    ui.set_width(ui.available_width());

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Plugin Catalog URL").strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if app.catalog_url_input.trim() != DEFAULT_CATALOG_URL
                                && ui.small_button("Reset to Default").clicked()
                            {
                                app.catalog_url_input = DEFAULT_CATALOG_URL.to_string();
                            }
                        });
                    });
                    ui.add(
                        egui::TextEdit::singleline(&mut app.catalog_url_input)
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(10.0);

                    ui.label(RichText::new("Ages of Conflict Game Folder").strong());
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut app.game_dir_input)
                                .desired_width((ui.available_width() - 205.0).max(180.0)),
                        );
                        if ui.button("Browse...").clicked() {
                            let mut dlg = rfd::FileDialog::new();
                            if !app.game_dir_input.trim().is_empty() {
                                let p = PathBuf::from(app.game_dir_input.trim());
                                if p.exists() {
                                    dlg = dlg.set_directory(p);
                                }
                            }
                            if let Some(folder) = dlg.pick_folder() {
                                app.game_dir_input = folder.display().to_string();
                                app.status_message = "Selected game folder (click Save Settings)".to_string();
                            }
                        }
                        if ui.button("Auto-Detect").clicked() {
                            if let Some(p) = detect_game_dir() {
                                app.game_dir_input = p.display().to_string();
                                app.status_message = "Detected game folder".to_string();
                            } else {
                                app.status_message = "Could not find game folder".to_string();
                            }
                        }
                    });
                    ui.add_space(14.0);

                    ui.horizontal_wrapped(|ui| {
                        if ui.add(primary_button("Save Settings", ACCENT_BLUE)).clicked() {
                            app.state.config.catalog_url =
                                app.catalog_url_input.trim().to_string();
                            app.state.config.game_dir = if app.game_dir_input.trim().is_empty() {
                                None
                            } else {
                                Some(PathBuf::from(app.game_dir_input.trim()))
                            };
                            match save_state(&app.paths, &app.state) {
                                Ok(()) => {
                                    let imported = import_untracked_plugins(
                                        &app.paths,
                                        &mut app.state,
                                        &app.catalog,
                                    );
                                    if imported > 0 {
                                        let _ = save_state(&app.paths, &app.state);
                                    }
                                    app.status_message = "Settings saved".to_string();
                                    if let Some(ref game_dir) = app.state.config.game_dir.clone() {
                                        if !is_bepinex_installed(game_dir) {
                                            app.trigger_install_bepinex(
                                                game_dir.clone(),
                                                ctx.clone(),
                                            );
                                        }
                                    }
                                }
                                Err(e) => {
                                    app.status_message = format!("Failed to save settings: {e}")
                                }
                            }
                        }

                        if let Some(ref game_dir) = app.state.config.game_dir.clone() {
                            let installed = is_bepinex_installed(game_dir);
                            let btn_lbl = if installed {
                                "Reinstall BepInEx"
                            } else {
                                "Install BepInEx"
                            };
                            if ui
                                .add_enabled(!app.bepinex_installing, egui::Button::new(btn_lbl))
                                .clicked()
                            {
                                app.trigger_install_bepinex(game_dir.clone(), ctx.clone());
                            }
                            if ui.button("Open Plugins Folder").clicked() {
                                let plugins_dir = game_dir.join("BepInEx").join("plugins");
                                let _ = std::fs::create_dir_all(&plugins_dir);
                                let _ = open::that(&plugins_dir);
                            }
                            if ui.button("Open Game Folder").clicked() {
                                let _ = open::that(game_dir);
                            }
                        }

                        if ui.button("Open Launcher Data").clicked() {
                            let _ = open::that(&app.paths.data_dir);
                        }
                    });

                    ui.add_space(6.0);
                    let bepinex_status = match &app.state.config.game_dir {
                        Some(_) if app.bepinex_installing => "BepInEx: Installing...".to_string(),
                        Some(g) if is_bepinex_installed(g) => "BepInEx: Installed ✓".to_string(),
                        Some(_) => "BepInEx: Not installed".to_string(),
                        None => "BepInEx: Set game folder first".to_string(),
                    };
                    ui.label(RichText::new(bepinex_status).small().color(TEXT_MUTED));
                });

                ui.add_space(14.0);

                card_frame(false).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("About Solanin").strong());
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "Version v{}  ·  Plugin launcher for Ages of Conflict: World War Simulator",
                            env!("CARGO_PKG_VERSION")
                        ))
                        .small()
                        .color(TEXT_MUTED),
                    );
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                !app.checking_update && !app.updating_app,
                                egui::Button::new("Check for Updates"),
                            )
                            .clicked()
                        {
                            app.trigger_check_app_update(true, ctx.clone());
                        }
                        if ui.button("Website").clicked() {
                            let _ = open_external_url("https://omarxi.github.io/Solanin/");
                        }
                        if ui.button("GitHub").clicked() {
                            let _ = open_external_url("https://github.com/omarxi/Solanin");
                        }
                    });
                });
            });
        });
}
