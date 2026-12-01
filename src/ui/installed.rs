use crate::app::ModLauncherApp;
use crate::github::{normalize_github_repo, repo_releases_url, repo_web_url};
use crate::mod_manager::find_catalog_match;
use crate::models::{InstallTarget, ModEntry};
use crate::net::open_external_url;
use crate::ui::{
    card_frame, primary_button, ACCENT_AMBER, ACCENT_BLUE, ACCENT_GREEN, ACCENT_RED, BG_MAIN,
    TEXT_MUTED,
};
use eframe::egui::{self, RichText};

pub fn draw(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let installed_ids: Vec<String> = app.state.installed.keys().cloned().collect();

    let available_updates: Vec<ModEntry> = installed_ids
        .iter()
        .filter_map(|id| {
            let inst = app.state.installed.get(id)?;
            app.catalog
                .mods
                .iter()
                .find(|m| m.id == inst.id && m.version != inst.version)
                .cloned()
        })
        .collect();

    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(BG_MAIN)
                .inner_margin(egui::Margin::symmetric(24.0, 18.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Installed Plugins").size(20.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            !app.busy,
                            primary_button("+ Add Local .dll / .zip", ACCENT_BLUE),
                        )
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Plugin files", &["dll", "zip"])
                            .pick_file()
                        {
                            let stem = path
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("custom-plugin")
                                .to_string();
                            let id = format!(
                                "local-{}",
                                stem.to_lowercase()
                                    .chars()
                                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                                    .collect::<String>()
                            );
                            let entry = ModEntry {
                                id,
                                name: stem,
                                version: "local".to_string(),
                                author: "Local".to_string(),
                                summary: String::new(),
                                description: String::new(),
                                instructions: String::new(),
                                download_url: format!("file://{}", path.display()),
                                icon_url: None,
                                previews: Vec::new(),
                                image_url: None,
                                video_url: None,
                                sha256: None,
                                install_target: InstallTarget::BepInExPlugins,
                                tags: Vec::new(),
                                updated_at: String::new(),
                                changelog: Vec::new(),
                                user_submitted: false,
                                virustotal_url: None,
                                github_repo: None,
                                github_asset_filter: None,
                            };
                            app.trigger_install_mod(entry, ctx.clone());
                        }
                    }

                    if available_updates.len() > 1
                        && ui
                            .add_enabled(
                                !app.busy,
                                primary_button(
                                    &format!("Update All ({})", available_updates.len()),
                                    ACCENT_AMBER,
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
            ui.add_space(8.0);

            if installed_ids.is_empty() {
                ui.label(
                    RichText::new("No plugins installed yet. Head to Browse to install one.")
                        .color(TEXT_MUTED),
                );
                return;
            }

            egui::ScrollArea::vertical().show(ui, |ui| {
                for id in installed_ids {
                    let Some(inst) = app.state.installed.get(&id).cloned() else {
                        continue;
                    };
                    let catalog_entry =
                        app.catalog.mods.iter().find(|m| m.id == inst.id).cloned();
                    let update_entry = catalog_entry
                        .as_ref()
                        .filter(|m| m.version != inst.version)
                        .cloned();

                    card_frame(false).show(ui, |ui| {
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
                                            .color(ACCENT_AMBER),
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
                                ui.label(RichText::new(status_txt).small().color(TEXT_MUTED));
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let is_official = catalog_entry
                                        .as_ref()
                                        .is_some_and(|m| !m.user_submitted);
                                    ui.menu_button(RichText::new("...").strong(), |ui| {
                                        ui.set_min_width(165.0);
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
                                        if ui
                                            .button(RichText::new("Uninstall").color(ACCENT_RED))
                                            .clicked()
                                        {
                                            app.confirm_uninstall =
                                                Some((id.clone(), inst.name.clone()));
                                            ui.close_menu();
                                        }
                                    });
                                    let (lbl, col) = if inst.enabled {
                                        ("Enabled", ACCENT_GREEN)
                                    } else {
                                        ("Disabled", ACCENT_RED)
                                    };
                                    if ui.add(primary_button(lbl, col)).clicked() {
                                        app.toggle_mod_enabled(&id);
                                    }
                                    if let Some(up) = update_entry {
                                        if ui
                                            .add_enabled(
                                                !app.busy,
                                                primary_button(
                                                    &format!("Update (v{})", up.version),
                                                    ACCENT_AMBER,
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
                                                primary_button(switch_lbl, ACCENT_BLUE),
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
            });
        });
}
