use crate::app::{ModLauncherApp, Tab};
use crate::bepinex_cfg::{list_config_presets, ConfigPreset};
use crate::catalog::save_state;
use crate::ui::theme::{card_frame, primary_button};
use eframe::egui::{self, RichText, Rounding, Stroke};
use std::path::PathBuf;

pub fn draw(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let p = app.palette();

    if !app.state.config.configs_warning_ack {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(p.bg_main)
                    .inner_margin(egui::Margin::symmetric(24.0, 24.0)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(60.0);
                    egui::Frame::none()
                        .fill(p.bg_card)
                        .stroke(Stroke::new(p.stroke_width, p.accent_amber))
                        .rounding(Rounding::same(p.rounding_modal))
                        .inner_margin(egui::Margin::same(22.0))
                        .show(ui, |ui| {
                            ui.set_max_width(480.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("Caution: Plugin Configuration Files")
                                        .size(18.0)
                                        .strong()
                                        .color(p.accent_amber),
                                );
                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new(
                                        "Do not change BepInEx or plugin settings unless you know what you're doing. Misconfigured values can break mods or stop the game from loading properly.",
                                    )
                                    .color(p.text_primary),
                                );
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(
                                        "Tip: Use 'Save As Preset' before making edits so you always have a clean backup you can switch back to in one click.",
                                    )
                                    .small()
                                    .color(p.text_muted),
                                );
                                ui.add_space(16.0);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(primary_button(p, "Understood", p.accent_amber))
                                            .clicked()
                                        {
                                            app.state.config.configs_warning_ack = true;
                                            let _ = save_state(&app.paths, &app.state);
                                            app.refresh_config_list();
                                        }
                                        if ui.button("Go Back").clicked() {
                                            app.active_tab = Tab::Browse;
                                        }
                                    },
                                );
                            });
                        });
                });
            });
        return;
    }

    let config_dir = app
        .state
        .config
        .game_dir
        .as_ref()
        .map(|g| g.join("BepInEx").join("config"));

    let mut pending_import_to_bepinex: Option<Vec<PathBuf>> = None;

    egui::SidePanel::left("configs_list")
        .resizable(false)
        .exact_width(270.0)
        .frame(
            egui::Frame::none()
                .fill(p.bg_main)
                .inner_margin(egui::Margin::same(12.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("BepInEx Configs").size(16.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Refresh").clicked() {
                        app.refresh_config_list();
                    }
                });
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let has_game_dir = config_dir.is_some();
                if ui
                    .add_enabled(
                        has_game_dir,
                        primary_button(p, "+ Import .cfg", p.accent_primary),
                    )
                    .on_hover_text("Import one or more .cfg files into BepInEx/config")
                    .clicked()
                {
                    if let Some(files) = rfd::FileDialog::new()
                        .add_filter("BepInEx Config (.cfg)", &["cfg", "ini", "txt"])
                        .pick_files()
                    {
                        pending_import_to_bepinex = Some(files);
                    }
                }
                if let Some(ref dir) = config_dir {
                    if ui.button("Open Folder").clicked() {
                        let _ = std::fs::create_dir_all(dir);
                        let _ = open::that(dir);
                    }
                }
            });
            ui.add_space(8.0);

            if app.config_files.is_empty() {
                ui.label(
                    RichText::new(
                        "No .cfg files found yet.\nLaunch the game once with BepInEx so plugins generate their configs, or click '+ Import .cfg' above.",
                    )
                    .small()
                    .color(p.text_muted),
                );
                return;
            }

            let files = app.config_files.clone();
            let active_path = app.active_config.as_ref().map(|c| c.path.clone());
            egui::ScrollArea::vertical().show(ui, |ui| {
                for path in files {
                    let name = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("config.cfg");
                    let preset_count = list_config_presets(&app.paths.data_dir, name).len();
                    let selected = active_path.as_ref() == Some(&path);
                    let resp = card_frame(p, selected)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                ui.label(RichText::new(name).size(13.5).strong());
                                if preset_count > 0 {
                                    let lbl = if preset_count == 1 {
                                        "1 saved preset".to_string()
                                    } else {
                                        format!("{preset_count} saved presets")
                                    };
                                    ui.label(RichText::new(lbl).small().color(p.accent_primary));
                                }
                            });
                        })
                        .response
                        .interact(egui::Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.hovered() && !selected {
                        ui.painter().rect_stroke(
                            resp.rect,
                            Rounding::same(p.rounding_card),
                            Stroke::new(p.stroke_width, p.border_hover),
                        );
                    }
                    if resp.clicked() {
                        app.load_config_file(&path);
                    }
                    ui.add_space(4.0);
                }
            });
        });

    if let Some(files) = pending_import_to_bepinex {
        app.import_cfg_files_to_bepinex(files);
    }

    let mut reload_path: Option<PathBuf> = None;
    let mut save_msg: Option<String> = None;
    let mut preset_to_apply: Option<ConfigPreset> = None;
    let mut preset_to_delete: Option<ConfigPreset> = None;
    let mut preset_to_save: Option<String> = None;
    let mut preset_to_import: Option<PathBuf> = None;
    let mut export_dest: Option<PathBuf> = None;

    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(p.bg_main)
                .inner_margin(egui::Margin::symmetric(20.0, 16.0)),
        )
        .show(ctx, |ui| {
            let Some(ref mut cfg) = app.active_config else {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new(
                            "Select a BepInEx .cfg file on the left, or click '+ Import .cfg' to add one.",
                        )
                        .color(p.text_muted),
                    );
                });
                return;
            };

            let cfg_file_name = cfg.file_name.clone();

            ui.horizontal(|ui| {
                ui.label(RichText::new(&cfg.file_name).size(18.0).strong());
                if cfg.dirty {
                    ui.label(
                        RichText::new("● Unsaved changes")
                            .small()
                            .color(p.accent_amber),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(cfg.dirty, primary_button(p, "Save Config", p.accent_green))
                        .clicked()
                    {
                        match cfg.save() {
                            Ok(()) => save_msg = Some(format!("Saved {}", cfg.file_name)),
                            Err(e) => save_msg = Some(e),
                        }
                    }
                    if ui.button("Reload").clicked() {
                        reload_path = Some(cfg.path.clone());
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut app.config_search)
                            .hint_text("Filter settings...")
                            .desired_width(160.0),
                    );
                });
            });
            ui.add_space(8.0);

            // Multi-settings files / Presets bar for this mod config
            card_frame(p, false).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Settings Files:").strong());
                    if app.config_presets.is_empty() {
                        ui.label(
                            RichText::new(
                                "Save multiple configs for this mod or import a .cfg file to switch anytime.",
                            )
                            .small()
                            .color(p.text_muted),
                        );
                    } else {
                        for preset in &app.config_presets {
                            let is_active =
                                app.active_preset_name.as_deref() == Some(preset.name.as_str());
                            let chip_text = RichText::new(&preset.name).color(if is_active {
                                p.accent_primary_text
                            } else {
                                p.text_primary
                            });
                            let btn = egui::Button::new(chip_text)
                                .fill(if is_active {
                                    p.accent_primary
                                } else {
                                    p.bg_button
                                })
                                .rounding(Rounding::same(p.rounding_btn));
                            if ui
                                .add(btn)
                                .on_hover_text(format!("Load '{}' into {}", preset.name, cfg_file_name))
                                .clicked()
                            {
                                preset_to_apply = Some(preset.clone());
                            }
                        }

                        if let Some(ref active_name) = app.active_preset_name {
                            if let Some(active_preset) =
                                app.config_presets.iter().find(|pr| &pr.name == active_name)
                            {
                                if cfg.dirty
                                    && ui
                                        .small_button(format!("Update '{active_name}'"))
                                        .on_hover_text("Save current edits back into this preset")
                                        .clicked()
                                {
                                    preset_to_save = Some(active_name.clone());
                                }
                                if ui
                                    .small_button(RichText::new("Delete").color(p.accent_red))
                                    .on_hover_text(format!("Delete saved preset '{active_name}'"))
                                    .clicked()
                                {
                                    preset_to_delete = Some(active_preset.clone());
                                }
                            }
                        }
                    }
                });

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut app.new_preset_name)
                            .hint_text("New preset name (e.g. Hardcore)...")
                            .desired_width(210.0),
                    );
                    let enter_save =
                        resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let can_save = !app.new_preset_name.trim().is_empty();
                    if ui
                        .add_enabled(can_save, egui::Button::new("Save As Preset"))
                        .on_hover_text("Save current settings as a reusable preset file for this mod")
                        .clicked()
                        || (enter_save && can_save)
                    {
                        preset_to_save = Some(app.new_preset_name.trim().to_string());
                    }

                    if ui
                        .button("Import File...")
                        .on_hover_text(format!(
                            "Import a .cfg settings file as a preset for {} and apply it",
                            cfg_file_name
                        ))
                        .clicked()
                    {
                        if let Some(file) = rfd::FileDialog::new()
                            .add_filter("BepInEx Config (.cfg)", &["cfg", "ini", "txt"])
                            .pick_file()
                        {
                            preset_to_import = Some(file);
                        }
                    }

                    if ui
                        .button("Export...")
                        .on_hover_text("Export current settings to a .cfg file")
                        .clicked()
                    {
                        if let Some(dest) = rfd::FileDialog::new()
                            .set_file_name(&cfg_file_name)
                            .add_filter("BepInEx Config (.cfg)", &["cfg"])
                            .save_file()
                        {
                            export_dest = Some(dest);
                        }
                    }
                });
            });

            ui.add_space(10.0);

            let q = app.config_search.trim().to_lowercase();
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut last_section = String::new();
                let mut shown = 0usize;

                for (idx, entry) in cfg.entries.iter_mut().enumerate() {
                    if !q.is_empty()
                        && !entry.key.to_lowercase().contains(&q)
                        && !entry.section.to_lowercase().contains(&q)
                        && !entry
                            .description
                            .iter()
                            .any(|d| d.to_lowercase().contains(&q))
                    {
                        continue;
                    }
                    shown += 1;

                    if entry.section != last_section {
                        if !last_section.is_empty() {
                            ui.add_space(10.0);
                        }
                        last_section = entry.section.clone();
                        let sec_title = if last_section.is_empty() {
                            "General"
                        } else {
                            &last_section
                        };
                        ui.label(
                            RichText::new(sec_title)
                                .size(15.5)
                                .strong()
                                .color(p.accent_primary),
                        );
                        ui.add_space(4.0);
                    }

                    card_frame(p, false).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_max_width((ui.available_width() - 250.0).max(180.0));
                                ui.label(RichText::new(&entry.key).strong().color(p.text_primary));
                                for desc in &entry.description {
                                    ui.label(RichText::new(desc).small().color(p.text_muted));
                                }
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if let Some(ref def_val) = entry.default_value {
                                        let is_default = entry.value.eq_ignore_ascii_case(def_val);
                                        if ui
                                            .add_enabled(!is_default, egui::Button::new("Reset"))
                                            .on_hover_text(format!("Default: {def_val}"))
                                            .clicked()
                                        {
                                            entry.value = def_val.clone();
                                            cfg.dirty = true;
                                        }
                                    }

                                    let is_bool = entry
                                        .setting_type
                                        .as_deref()
                                        .map(|t| t.eq_ignore_ascii_case("Boolean"))
                                        .unwrap_or(false)
                                        || entry.value.eq_ignore_ascii_case("true")
                                        || entry.value.eq_ignore_ascii_case("false");

                                    if is_bool {
                                        let mut b = entry.value.eq_ignore_ascii_case("true");
                                        if ui.checkbox(&mut b, "").changed() {
                                            entry.value =
                                                if b { "true" } else { "false" }.to_string();
                                            cfg.dirty = true;
                                        }
                                    } else if !entry.acceptable_values.is_empty() {
                                        egui::ComboBox::from_id_salt(format!(
                                            "cfg_enum_{}_{idx}",
                                            entry.key
                                        ))
                                        .selected_text(&entry.value)
                                        .width(160.0)
                                        .show_ui(ui, |ui| {
                                            for opt in &entry.acceptable_values {
                                                if ui
                                                    .selectable_label(&entry.value == opt, opt)
                                                    .clicked()
                                                {
                                                    entry.value = opt.clone();
                                                    cfg.dirty = true;
                                                }
                                            }
                                        });
                                    } else if let Some((min_v, max_v)) = entry.value_range {
                                        if let Ok(mut num) = entry.value.parse::<f64>() {
                                            let is_int = entry
                                                .setting_type
                                                .as_deref()
                                                .map(|t| t.contains("Int"))
                                                .unwrap_or(false);
                                            let slider = egui::Slider::new(&mut num, min_v..=max_v);
                                            if ui.add(slider).changed() {
                                                entry.value = if is_int {
                                                    format!("{}", num.round() as i64)
                                                } else {
                                                    format!("{num:.3}")
                                                        .trim_end_matches('0')
                                                        .trim_end_matches('.')
                                                        .to_string()
                                                };
                                                cfg.dirty = true;
                                            }
                                        } else if ui
                                            .add(
                                                egui::TextEdit::singleline(&mut entry.value)
                                                    .desired_width(170.0),
                                            )
                                            .changed()
                                        {
                                            cfg.dirty = true;
                                        }
                                    } else if ui
                                        .add(
                                            egui::TextEdit::singleline(&mut entry.value)
                                                .desired_width(180.0),
                                        )
                                        .changed()
                                    {
                                        cfg.dirty = true;
                                    }
                                },
                            );
                        });
                    });
                    ui.add_space(4.0);
                }

                if shown == 0 {
                    ui.label(RichText::new("No matching settings found.").color(p.text_muted));
                }
            });
        });

    if let Some(msg) = save_msg {
        app.status_message = msg;
    }
    if let Some(path) = reload_path {
        app.load_config_file(&path);
    }
    if let Some(name) = preset_to_save {
        app.save_current_config_as_preset(name);
    }
    if let Some(src) = preset_to_import {
        app.import_preset_for_active_config(src);
    }
    if let Some(preset) = preset_to_apply {
        app.apply_preset_to_active_config(&preset);
    }
    if let Some(preset) = preset_to_delete {
        app.delete_preset_for_active_config(&preset);
    }
    if let Some(dest) = export_dest {
        app.export_active_config_to(dest);
    }
}
