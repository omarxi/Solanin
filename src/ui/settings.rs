use crate::app::ModLauncherApp;
use crate::catalog::save_state;
use crate::mod_manager::{import_untracked_plugins, is_bepinex_installed};
use crate::models::{AppTheme, DEFAULT_CATALOG_URL};
use crate::net::open_external_url;
use crate::paths::detect_game_dir;
use crate::ui::theme::{card_frame, palette, primary_button, ThemePalette};
use eframe::egui::{self, RichText, Rounding, Stroke};
use std::path::PathBuf;

fn draw_theme_card(
    ui: &mut egui::Ui,
    active_palette: ThemePalette,
    candidate: AppTheme,
    selected: bool,
    card_width: f32,
) -> bool {
    let preview = palette(candidate);
    let inner_w = (card_width - 24.0).max(160.0);
    let resp = card_frame(active_palette, selected)
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.set_min_height(78.0);
            ui.vertical(|ui| {
                ui.set_width(inner_w);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(candidate.label())
                            .size(14.0)
                            .strong()
                            .color(if selected {
                                active_palette.accent_primary
                            } else {
                                active_palette.text_primary
                            }),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if selected {
                            ui.label(
                                RichText::new("Active")
                                    .small()
                                    .strong()
                                    .color(active_palette.accent_green),
                            );
                        } else if preview.is_light {
                            ui.label(
                                RichText::new("Light")
                                    .small()
                                    .color(active_palette.text_muted),
                            );
                        }
                    });
                });
                ui.add_space(2.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(candidate.description())
                            .small()
                            .color(active_palette.text_muted),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);

                // Mini color swatch bar previewing the theme's palette
                ui.horizontal(|ui| {
                    let swatches = [
                        preview.bg_main,
                        preview.bg_card,
                        preview.accent_primary,
                        preview.accent_green,
                        preview.text_primary,
                    ];
                    let r = Rounding::same(3.0);
                    for col in swatches {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(22.0, 14.0), egui::Sense::hover());
                        ui.painter().rect(
                            rect,
                            r,
                            col,
                            Stroke::new(1.0_f32, active_palette.border_subtle),
                        );
                    }
                });
            });
        })
        .response
        .interact(egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.clicked()
}

pub fn draw(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let p = app.palette();
    let mut chosen_theme: Option<AppTheme> = None;

    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(p.bg_main)
                .inner_margin(egui::Margin::symmetric(24.0, 18.0)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.set_max_width(720.0);
                ui.label(RichText::new("Settings").size(20.0).strong());
                ui.add_space(10.0);

                // Appearance / Theme Switcher
                card_frame(p, false).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Appearance & Theme").strong());
                    ui.label(
                        RichText::new(
                            "Scroll and pick a theme for Solanin.",
                        )
                        .small()
                        .color(p.text_muted),
                    );
                    ui.add_space(8.0);

                    let avail_w = ui.available_width();
                    let cols: usize = if avail_w >= 540.0 { 2 } else { 1 };
                    let spacing = 10.0_f32;
                    let scroll_gutter = 14.0_f32;
                    let card_w = ((avail_w - scroll_gutter - spacing * (cols as f32 - 1.0))
                        / cols as f32)
                        .floor()
                        .max(200.0);

                    egui::ScrollArea::vertical()
                        .id_salt("theme_grid_scroll")
                        .max_height(245.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            egui::Grid::new("theme_grid")
                                .num_columns(cols)
                                .spacing([spacing, spacing])
                                .show(ui, |ui| {
                                    for (idx, &theme) in AppTheme::ALL.iter().enumerate() {
                                        if draw_theme_card(
                                            ui,
                                            p,
                                            theme,
                                            app.state.config.theme == theme,
                                            card_w,
                                        ) {
                                            chosen_theme = Some(theme);
                                        }
                                        if (idx + 1) % cols == 0 {
                                            ui.end_row();
                                        }
                                    }
                                    if !AppTheme::ALL.len().is_multiple_of(cols) {
                                        ui.end_row();
                                    }
                                });
                        });
                });

                ui.add_space(14.0);

                // Paths & BepInEx
                card_frame(p, false).show(ui, |ui| {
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
                                let path = PathBuf::from(app.game_dir_input.trim());
                                if path.exists() {
                                    dlg = dlg.set_directory(path);
                                }
                            }
                            if let Some(folder) = dlg.pick_folder() {
                                app.game_dir_input = folder.display().to_string();
                                app.status_message =
                                    "Selected game folder (click Save Settings)".to_string();
                            }
                        }
                        if ui.button("Auto-Detect").clicked() {
                            if let Some(found) = detect_game_dir() {
                                app.game_dir_input = found.display().to_string();
                                app.status_message = "Detected game folder".to_string();
                            } else {
                                app.status_message = "Could not find game folder".to_string();
                            }
                        }
                    });
                    ui.add_space(14.0);

                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(primary_button(p, "Save Settings", p.accent_primary))
                            .clicked()
                        {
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
                                        app.state.sync_active_profile_from_installed();
                                        let _ = save_state(&app.paths, &app.state);
                                    }
                                    app.refresh_config_list();
                                    app.refresh_logs();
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
                    ui.label(RichText::new(bepinex_status).small().color(p.text_muted));
                });

                ui.add_space(14.0);

                // About & Updates
                card_frame(p, false).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("About Solanin").strong());
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "Version v{}  ·  Plugin launcher for Ages of Conflict: World War Simulator",
                            env!("CARGO_PKG_VERSION")
                        ))
                        .small()
                        .color(p.text_muted),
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

    if let Some(t) = chosen_theme {
        app.set_theme(t, ctx);
    }
}
