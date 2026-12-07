use crate::app::{make_local_mod_entry, ModLauncherApp};
use crate::github::{normalize_github_repo, repo_releases_url, repo_web_url};
use crate::mod_manager::find_catalog_match;
use crate::models::ModEntry;
use crate::net::open_external_url;
use crate::profiles::encode_profile_share_code;
use crate::ui::theme::{card_frame, primary_button};
use eframe::egui::{self, RichText};

pub fn draw(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let p = app.palette();
    app.state.ensure_profiles_initialized();
    let is_default_profile = app.state.is_default_profile_active();
    let visible_ids: Vec<String> = app.state.active_profile_mod_ids();
    let total_installed = app.state.installed.len();

    let available_updates: Vec<ModEntry> = app
        .state
        .installed
        .keys()
        .filter_map(|id| {
            let inst = app.state.installed.get(id)?;
            app.catalog
                .mods
                .iter()
                .find(|m| m.id == inst.id && m.version != inst.version)
                .cloned()
        })
        .collect();

    let mut remove_from_profile_id: Option<String> = None;

    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(p.bg_main)
                .inner_margin(egui::Margin::symmetric(24.0, 18.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Installed Plugins").size(20.0).strong());
                ui.add_space(6.0);

                // Compact Profile selector right next to "Installed Plugins"
                let active_name = app.state.active_profile.clone();
                let profile_names: Vec<String> =
                    app.state.profiles.iter().map(|pr| pr.name.clone()).collect();
                let mut switch_to: Option<String> = None;

                egui::ComboBox::from_id_salt("active_profile_combo")
                    .selected_text(&active_name)
                    .width(150.0)
                    .show_ui(ui, |ui| {
                        for pname in &profile_names {
                            if ui.selectable_label(pname == &active_name, pname).clicked()
                                && pname != &active_name
                            {
                                switch_to = Some(pname.clone());
                            }
                        }
                    });
                if let Some(target) = switch_to {
                    app.switch_profile(&target);
                }

                if ui
                    .button("+ New")
                    .on_hover_text("Create a new mod profile / playset")
                    .clicked()
                {
                    app.new_profile_name.clear();
                    app.new_profile_selected_mods.clear();
                    app.create_profile_open = true;
                }

                if !is_default_profile {
                    let unadded_count = total_installed.saturating_sub(visible_ids.len());
                    let add_lbl = if unadded_count > 0 {
                        format!("+ Add Mods ({unadded_count})")
                    } else {
                        "+ Add Mods".to_string()
                    };
                    if ui
                        .add(primary_button(p, &add_lbl, p.accent_primary))
                        .on_hover_text("Add installed plugins into this profile")
                        .clicked()
                    {
                        app.add_mods_profile_search.clear();
                        app.add_mods_profile_selected.clear();
                        app.add_mods_profile_open = true;
                    }
                }

                ui.menu_button(RichText::new("...").strong(), |ui| {
                    ui.set_min_width(165.0);
                    if ui
                        .button("Share Code")
                        .on_hover_text("Export enabled catalog plugins as a shareable modpack code")
                        .clicked()
                    {
                        app.state.sync_active_profile_from_installed();
                        if let Some(prof) = app
                            .state
                            .profiles
                            .iter()
                            .find(|pr| pr.name == app.state.active_profile)
                        {
                            match encode_profile_share_code(prof) {
                                Ok(code) => {
                                    ctx.copy_text(code.clone());
                                    app.share_code_modal = Some((prof.name.clone(), code));
                                    app.status_message =
                                        "Copied modpack share code to clipboard".to_string();
                                }
                                Err(e) => app.status_message = e,
                            }
                        }
                        ui.close_menu();
                    }
                    if ui
                        .button("Import Pack")
                        .on_hover_text("Import a friend's modpack share code")
                        .clicked()
                    {
                        app.import_code_input.clear();
                        app.import_code_preview = None;
                        app.import_code_error = None;
                        app.import_code_open = true;
                        ui.close_menu();
                    }
                    if app.state.profiles.len() > 1 && !is_default_profile {
                        ui.separator();
                        if ui
                            .button(RichText::new("Delete Profile").color(p.accent_red))
                            .clicked()
                        {
                            app.delete_active_profile();
                            ui.close_menu();
                        }
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            !app.busy,
                            primary_button(p, "+ Add Local .dll / .zip", p.accent_primary),
                        )
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Plugin files", &["dll", "zip"])
                            .pick_file()
                        {
                            let entry = make_local_mod_entry(&path);
                            app.trigger_install_mod(entry, ctx.clone());
                        }
                    }

                    if available_updates.len() > 1
                        && ui
                            .add_enabled(
                                !app.busy,
                                primary_button(
                                    p,
                                    &format!("Update All ({})", available_updates.len()),
                                    p.accent_amber,
                                ),
                            )
                            .clicked()
                    {
                        let has_external = available_updates.iter().any(|m| {
                            m.user_submitted
                                || m.github_repo
                                    .as_deref()
                                    .and_then(normalize_github_repo)
                                    .is_some()
                        });
                        if has_external {
                            app.confirm_update_all = Some(available_updates.clone());
                        } else {
                            app.trigger_update_all(available_updates.clone(), ctx.clone());
                        }
                    }
                });
            });

            ui.add_space(12.0);

            if total_installed == 0 {
                ui.label(
                    RichText::new(
                        "No plugins installed yet. Head to Browse, or drag & drop a .dll / .zip file anywhere onto Solanin.",
                    )
                    .color(p.text_muted),
                );
                return;
            }

            if visible_ids.is_empty() && !is_default_profile {
                card_frame(p, false).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "No plugins added to profile '{}' yet.",
                                app.state.active_profile
                            ))
                            .size(15.0)
                            .strong(),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(
                                "Add the installed plugins you want in this profile, then enable or disable them anytime.",
                            )
                            .small()
                            .color(p.text_muted),
                        );
                        ui.add_space(10.0);
                        if ui
                            .add(primary_button(p, "+ Add Installed Mods", p.accent_primary))
                            .clicked()
                        {
                            app.add_mods_profile_search.clear();
                            app.add_mods_profile_selected.clear();
                            app.add_mods_profile_open = true;
                        }
                    });
                });
                return;
            }

            egui::ScrollArea::vertical().show(ui, |ui| {
                for id in visible_ids {
                    let Some(inst) = app.state.installed.get(&id).cloned() else {
                        continue;
                    };
                    let catalog_entry =
                        app.catalog.mods.iter().find(|m| m.id == inst.id).cloned();
                    let update_entry = catalog_entry
                        .as_ref()
                        .filter(|m| m.version != inst.version)
                        .cloned();

                    card_frame(p, false).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{}  v{}", inst.name, inst.version))
                                            .size(15.0)
                                            .strong(),
                                    );
                                    if let Some(ref up) = update_entry {
                                        ui.label(
                                            RichText::new(format!(
                                                "·  Update available (v{})",
                                                up.version
                                            ))
                                            .small()
                                            .strong()
                                            .color(p.accent_amber),
                                        );
                                    }
                                });
                                let count = inst.deployed_files.len();
                                let file_word = if count == 1 { "file" } else { "files" };
                                let instr = catalog_entry
                                    .as_ref()
                                    .map(|m| m.instructions.trim().to_string())
                                    .filter(|s| !s.is_empty())
                                    .unwrap_or_else(|| inst.instructions.trim().to_string());

                                let mut status_txt = if inst.enabled {
                                    format!("Enabled  ·  {count} {file_word}")
                                } else {
                                    "Disabled".to_string()
                                };
                                if !instr.is_empty() {
                                    status_txt.push_str(&format!("  ·  {instr}"));
                                }
                                ui.label(RichText::new(status_txt).small().color(p.text_muted));
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let is_official = catalog_entry
                                        .as_ref()
                                        .is_some_and(|m| !m.user_submitted);
                                    ui.menu_button(RichText::new("...").strong(), |ui| {
                                        ui.set_min_width(175.0);
                                        if ui.button("Check Folder").clicked() {
                                            let _ = open::that(&inst.staging_dir);
                                            ui.close_menu();
                                        }
                                        if let Some(ref cat) = catalog_entry {
                                            if let Some(url) =
                                                cat.github_repo.as_deref().and_then(repo_web_url)
                                            {
                                                if ui.button("Open GitHub Repo").clicked() {
                                                    let _ = open_external_url(&url);
                                                    ui.close_menu();
                                                }
                                            }
                                            if let Some(url) = cat
                                                .github_repo
                                                .as_deref()
                                                .and_then(repo_releases_url)
                                            {
                                                if ui.button("View Releases").clicked() {
                                                    let _ = open_external_url(&url);
                                                    ui.close_menu();
                                                }
                                            }
                                        }
                                        if !is_official
                                            && ui
                                                .add_enabled(
                                                    !app.busy,
                                                    egui::Button::new("Switch to Official"),
                                                )
                                                .clicked()
                                        {
                                            app.switch_library_for =
                                                Some((id.clone(), inst.name.clone()));
                                            app.switch_library_search.clear();
                                            ui.close_menu();
                                        }
                                        ui.separator();
                                        if !is_default_profile
                                            && ui
                                                .button("Remove from Profile")
                                                .on_hover_text(
                                                    "Removes this plugin from the current profile without uninstalling it",
                                                )
                                                .clicked()
                                        {
                                            remove_from_profile_id = Some(id.clone());
                                            ui.close_menu();
                                        }
                                        if ui
                                            .button(RichText::new("Uninstall").color(p.accent_red))
                                            .clicked()
                                        {
                                            app.confirm_uninstall =
                                                Some((id.clone(), inst.name.clone()));
                                            ui.close_menu();
                                        }
                                    });
                                    let (lbl, col) = if inst.enabled {
                                        ("Enabled", p.accent_green)
                                    } else {
                                        ("Disabled", p.accent_red)
                                    };
                                    if ui.add(primary_button(p, lbl, col)).clicked() {
                                        app.toggle_mod_enabled(&id);
                                    }
                                    if let Some(up) = update_entry {
                                        if ui
                                            .add_enabled(
                                                !app.busy,
                                                primary_button(
                                                    p,
                                                    &format!("Update (v{})", up.version),
                                                    p.accent_amber,
                                                ),
                                            )
                                            .clicked()
                                        {
                                            let needs_warn = up.user_submitted
                                                || up
                                                    .github_repo
                                                    .as_deref()
                                                    .and_then(normalize_github_repo)
                                                    .is_some();
                                            if needs_warn {
                                                app.warning_mod = Some(up);
                                            } else {
                                                app.trigger_install_mod(up, ctx.clone());
                                            }
                                        }
                                    }
                                    if let Some(cat_match) =
                                        find_catalog_match(&inst, &app.catalog).cloned()
                                    {
                                        let switch_lbl = if cat_match.user_submitted {
                                            "Switch to Catalog"
                                        } else {
                                            "Switch to Official"
                                        };
                                        if ui
                                            .add_enabled(
                                                !app.busy,
                                                primary_button(p, switch_lbl, p.accent_primary),
                                            )
                                            .on_hover_text(format!(
                                                "Switch from local plugin to {} v{} so it receives updates",
                                                cat_match.name, cat_match.version
                                            ))
                                            .clicked()
                                        {
                                            app.handle_uninstall(&id);
                                            app.trigger_install_mod(cat_match, ctx.clone());
                                        }
                                    }
                                },
                            );
                        });
                    });
                    ui.add_space(6.0);
                }

                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Tip: Drag and drop any .dll or .zip file onto Solanin to install it.",
                    )
                    .small()
                    .color(p.text_muted),
                );
            });
        });

    if let Some(id) = remove_from_profile_id {
        app.remove_mod_from_active_profile(&id);
    }
}
