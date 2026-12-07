use crate::app::ModLauncherApp;
use crate::github::{normalize_github_repo, repo_releases_url, repo_web_url};
use crate::models::ModEntry;
use crate::net::open_external_url;
use crate::profiles::decode_profile_share_code;
use crate::ui::format_download_progress;
use crate::ui::theme::{card_frame, modal_frame, primary_button};
use crate::updater::supports_in_place_update;
use eframe::egui::{self, RichText, Rounding};

/// Draws all global modal windows once per frame (never duplicated inside tabs).
pub fn draw(app: &mut ModLauncherApp, ctx: &egui::Context) {
    draw_install_popup(app, ctx);
    draw_deep_link_install(app, ctx);
    draw_community_warning(app, ctx);
    draw_confirm_update_all(app, ctx);
    draw_confirm_uninstall(app, ctx);
    draw_switch_library(app, ctx);
    draw_create_profile(app, ctx);
    draw_add_mods_to_profile(app, ctx);
    draw_share_code_modal(app, ctx);
    draw_import_code_modal(app, ctx);
    draw_update_confirm(app, ctx);
    draw_post_update_notes(app, ctx);
}

fn draw_install_popup(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let Some((name, instr)) = app.install_popup.clone() else {
        return;
    };
    let p = app.palette();
    let mut close = false;
    egui::Window::new(format!("{name} Installed"))
        .collapsible(false)
        .resizable(false)
        .frame(modal_frame(ctx, p, p.border_subtle))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(340.0);
            ui.label(RichText::new("How to use:").strong());
            ui.add_space(4.0);
            ui.label(RichText::new(&instr).color(p.text_primary));
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(primary_button(p, "Got it", p.accent_primary))
                    .clicked()
                {
                    close = true;
                }
            });
        });
    if close {
        app.install_popup = None;
    }
}

fn draw_deep_link_install(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let Some(entry) = app.deep_link_install.clone() else {
        return;
    };
    let p = app.palette();
    let mut close = false;
    let mut confirm = false;
    egui::Window::new("Install Plugin from Link")
        .collapsible(false)
        .resizable(false)
        .frame(modal_frame(ctx, p, p.accent_primary))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(360.0);
            ui.label(
                RichText::new(format!("Install {} v{}?", entry.name, entry.version))
                    .size(15.0)
                    .strong(),
            );
            if !entry.author.is_empty() {
                ui.label(RichText::new(format!("by {}", entry.author)).color(p.text_muted));
            }
            if !entry.summary.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(&entry.summary).color(p.text_primary));
            }
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(primary_button(p, "Install", p.accent_primary))
                    .clicked()
                {
                    confirm = true;
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });
    if confirm {
        app.trigger_install_mod(entry, ctx.clone());
    }
    if close {
        app.deep_link_install = None;
    }
}

fn draw_community_warning(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let Some(warn_entry) = app.warning_mod.clone() else {
        return;
    };
    let p = app.palette();
    let gh_slug = warn_entry
        .github_repo
        .as_deref()
        .and_then(normalize_github_repo);
    let title = match (warn_entry.user_submitted, gh_slug.is_some()) {
        (true, true) => "Community GitHub Mod Warning",
        (false, true) => "GitHub Repository Mod Warning",
        _ => "User-Submitted Mod Warning",
    };

    let mut close = false;
    let mut confirm = false;
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .frame(modal_frame(ctx, p, p.accent_amber))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_max_width(450.0);
            if let Some(ref slug) = gh_slug {
                if warn_entry.user_submitted {
                    ui.label(
                        RichText::new(format!(
                            "\"{}\" is a community-submitted mod downloaded directly from GitHub ({slug}).",
                            warn_entry.name
                        ))
                        .strong()
                        .color(p.accent_amber),
                    );
                } else {
                    ui.label(
                        RichText::new(format!(
                            "\"{}\" downloads directly from an external GitHub repository ({slug}).",
                            warn_entry.name
                        ))
                        .strong()
                        .color(p.accent_amber),
                    );
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Because releases come directly from GitHub and can be updated by the repository owner at any time, please review the mod's source code and latest release before installing. You are responsible for any third-party plugins you install.",
                    )
                    .color(p.text_primary),
                );
            } else {
                ui.label(
                    RichText::new(format!(
                        "\"{}\" was submitted by a community user and is not verified by the Solanin author.",
                        warn_entry.name
                    ))
                    .strong()
                    .color(p.accent_amber),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "You are responsible for anything you choose to install. Always review the VirusTotal scan before continuing.",
                    )
                    .color(p.text_primary),
                );
            }

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if let Some(ref slug) = gh_slug {
                    if let Some(url) = repo_web_url(slug) {
                        if ui.button("Check Source Code on GitHub").clicked() {
                            if let Err(e) = open_external_url(&url) {
                                app.status_message = e;
                            }
                        }
                    }
                    if let Some(url) = repo_releases_url(slug) {
                        if ui.button("View Releases").clicked() {
                            if let Err(e) = open_external_url(&url) {
                                app.status_message = e;
                            }
                        }
                    }
                }
                if let Some(ref vt_url) = warn_entry.virustotal_url {
                    if ui.button("View VirusTotal Scan").clicked() {
                        if let Err(e) = open_external_url(vt_url) {
                            app.status_message = e;
                        }
                    }
                }
            });
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(primary_button(p, "I Understand, Install", p.accent_amber))
                    .clicked()
                {
                    confirm = true;
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });
    if confirm {
        app.trigger_install_mod(warn_entry, ctx.clone());
    }
    if close {
        app.warning_mod = None;
    }
}

fn draw_confirm_update_all(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let Some(updates) = app.confirm_update_all.clone() else {
        return;
    };
    let p = app.palette();
    let mut close = false;
    let mut confirmed = false;
    egui::Window::new("Review Updates Before Installing")
        .collapsible(false)
        .resizable(false)
        .frame(modal_frame(ctx, p, p.accent_amber))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_max_width(470.0);
            ui.label(
                RichText::new(
                    "One or more updates come from a GitHub repository or community submission.",
                )
                .strong()
                .color(p.accent_amber),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Please review each external repository's source code and latest release before updating:",
                )
                .color(p.text_primary),
            );
            ui.add_space(8.0);
            egui::ScrollArea::vertical()
                .max_height(200.0)
                .show(ui, |ui| {
                    for m in &updates {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("• {} v{}", m.name, m.version)).strong(),
                            );
                            if let Some(slug) =
                                m.github_repo.as_deref().and_then(normalize_github_repo)
                            {
                                if let Some(url) = repo_web_url(&slug) {
                                    if ui.small_button("Source").clicked() {
                                        let _ = open_external_url(&url);
                                    }
                                }
                            }
                            if let Some(ref vt) = m.virustotal_url {
                                if ui.small_button("VirusTotal").clicked() {
                                    let _ = open_external_url(vt);
                                }
                            }
                        });
                    }
                });
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(primary_button(p, "I Understand, Update All", p.accent_amber))
                    .clicked()
                {
                    confirmed = true;
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });
    if confirmed {
        app.trigger_update_all(updates, ctx.clone());
    }
    if close {
        app.confirm_update_all = None;
    }
}

fn draw_confirm_uninstall(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let Some((uninstall_id, uninstall_name)) = app.confirm_uninstall.clone() else {
        return;
    };
    let p = app.palette();
    let mut close = false;
    let mut confirmed = false;
    egui::Window::new("Confirm Uninstall")
        .collapsible(false)
        .resizable(false)
        .frame(modal_frame(ctx, p, p.accent_red))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(320.0);
            ui.label(
                RichText::new(format!(
                    "Are you sure you want to uninstall \"{uninstall_name}\"?"
                ))
                .size(14.0)
                .strong(),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("This will remove the plugin from your game and staging folder.")
                    .small()
                    .color(p.text_muted),
            );
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(primary_button(p, "Uninstall", p.accent_red))
                    .clicked()
                {
                    confirmed = true;
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });
    if confirmed {
        app.handle_uninstall(&uninstall_id);
    }
    if close {
        app.confirm_uninstall = None;
    }
}

fn draw_switch_library(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let Some((local_id, local_name)) = app.switch_library_for.clone() else {
        return;
    };
    let p = app.palette();
    let mut close = false;
    let mut chosen: Option<ModEntry> = None;
    egui::Window::new(format!("Switch \"{local_name}\" to Official / Catalog"))
        .collapsible(false)
        .resizable(true)
        .default_size([480.0, 420.0])
        .frame(modal_frame(ctx, p, p.accent_primary))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(
                RichText::new(
                    "Pick any mod from the library to replace this local plugin and receive updates:",
                )
                .small()
                .color(p.text_muted),
            );
            ui.add_space(8.0);
            ui.add(
                egui::TextEdit::singleline(&mut app.switch_library_search)
                    .hint_text("Search library mods...")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(8.0);

            let q = app.switch_library_search.trim().to_lowercase();
            let mut choices: Vec<ModEntry> = app
                .catalog
                .mods
                .iter()
                .filter(|m| {
                    q.is_empty()
                        || m.name.to_lowercase().contains(&q)
                        || m.author.to_lowercase().contains(&q)
                        || m.id.to_lowercase().contains(&q)
                })
                .cloned()
                .collect();
            choices.sort_by_key(|m| m.user_submitted);

            egui::ScrollArea::vertical()
                .max_height(280.0)
                .show(ui, |ui| {
                    if choices.is_empty() {
                        ui.label(
                            RichText::new("No matching catalog mods found.").color(p.text_muted),
                        );
                    }
                    for m in choices {
                        card_frame(p, false).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(&m.name).strong());
                                        if m.user_submitted {
                                            ui.label(
                                                RichText::new("Community")
                                                    .small()
                                                    .color(p.accent_amber),
                                            );
                                        } else {
                                            ui.label(
                                                RichText::new("Official")
                                                    .small()
                                                    .color(p.accent_primary),
                                            );
                                        }
                                    });
                                    let meta = if m.author.is_empty() {
                                        format!("v{}", m.version)
                                    } else {
                                        format!("v{}  ·  {}", m.version, m.author)
                                    };
                                    ui.label(RichText::new(meta).small().color(p.text_muted));
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add_enabled(
                                                !app.busy,
                                                primary_button(p, "Switch", p.accent_primary),
                                            )
                                            .clicked()
                                        {
                                            chosen = Some(m.clone());
                                            close = true;
                                        }
                                    },
                                );
                            });
                        });
                        ui.add_space(4.0);
                    }
                });

            ui.add_space(10.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });
    if let Some(m) = chosen {
        app.handle_uninstall(&local_id);
        app.trigger_install_mod(m, ctx.clone());
    }
    if close {
        app.switch_library_for = None;
    }
}

fn draw_create_profile(app: &mut ModLauncherApp, ctx: &egui::Context) {
    if !app.create_profile_open {
        return;
    }
    let p = app.palette();
    let mut close = false;
    let mut create = false;
    let installed_list: Vec<(String, String, String)> = app
        .state
        .installed
        .values()
        .map(|m| (m.id.clone(), m.name.clone(), m.version.clone()))
        .collect();

    egui::Window::new("Create Mod Profile")
        .collapsible(false)
        .resizable(false)
        .frame(modal_frame(ctx, p, p.accent_primary))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(380.0);
            ui.set_max_width(440.0);
            ui.label(
                RichText::new(
                    "Pick a name and choose which installed plugins to include (you can also leave it empty and add plugins later).",
                )
                .small()
                .color(p.text_muted),
            );
            ui.add_space(8.0);
            ui.add(
                egui::TextEdit::singleline(&mut app.new_profile_name)
                    .hint_text("Profile name (e.g. Fun Pack)")
                    .desired_width(f32::INFINITY),
            );

            if !installed_list.is_empty() {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Include Installed Plugins ({} selected)",
                            app.new_profile_selected_mods.len()
                        ))
                        .small()
                        .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Clear").clicked() {
                            app.new_profile_selected_mods.clear();
                        }
                        if ui.small_button("Select All").clicked() {
                            for (id, _, _) in &installed_list {
                                app.new_profile_selected_mods.insert(id.clone());
                            }
                        }
                    });
                });
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .id_salt("create_profile_mods_scroll")
                    .max_height(190.0)
                    .show(ui, |ui| {
                        for (id, name, ver) in &installed_list {
                            let mut checked = app.new_profile_selected_mods.contains(id);
                            if ui
                                .checkbox(&mut checked, format!("{name}  v{ver}"))
                                .changed()
                            {
                                if checked {
                                    app.new_profile_selected_mods.insert(id.clone());
                                } else {
                                    app.new_profile_selected_mods.remove(id);
                                }
                            }
                        }
                    });
            }

            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let can_create = !app.new_profile_name.trim().is_empty();
                if ui
                    .add_enabled(can_create, primary_button(p, "Create", p.accent_primary))
                    .clicked()
                {
                    create = true;
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });
    if create {
        let name = app.new_profile_name.clone();
        let selected: Vec<String> = app.new_profile_selected_mods.iter().cloned().collect();
        app.create_profile(name, selected);
    }
    if close {
        app.create_profile_open = false;
    }
}

fn draw_add_mods_to_profile(app: &mut ModLauncherApp, ctx: &egui::Context) {
    if !app.add_mods_profile_open {
        return;
    }
    let p = app.palette();
    let active_name = app.state.active_profile.clone();
    let already_in: std::collections::HashSet<String> = app
        .state
        .active_profile_mod_ids()
        .into_iter()
        .collect();
    let available: Vec<(String, String, String)> = app
        .state
        .installed
        .values()
        .filter(|m| !already_in.contains(&m.id))
        .map(|m| (m.id.clone(), m.name.clone(), m.version.clone()))
        .collect();

    let mut close = false;
    let mut confirm_add = false;

    egui::Window::new(format!("Add Plugins to '{active_name}'"))
        .collapsible(false)
        .resizable(false)
        .frame(modal_frame(ctx, p, p.accent_primary))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(380.0);
            ui.set_max_width(450.0);

            if available.is_empty() {
                ui.label(
                    RichText::new("All installed plugins are already in this profile.")
                        .color(p.text_muted),
                );
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        close = true;
                    }
                });
                return;
            }

            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.add_mods_profile_search)
                        .hint_text("Search installed plugins...")
                        .desired_width(220.0),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Clear").clicked() {
                        app.add_mods_profile_selected.clear();
                    }
                    if ui.small_button("Select All").clicked() {
                        for (id, _, _) in &available {
                            app.add_mods_profile_selected.insert(id.clone());
                        }
                    }
                });
            });
            ui.add_space(8.0);

            let q = app.add_mods_profile_search.trim().to_lowercase();
            egui::ScrollArea::vertical()
                .id_salt("add_mods_profile_scroll")
                .max_height(240.0)
                .show(ui, |ui| {
                    let mut shown = 0usize;
                    for (id, name, ver) in &available {
                        if !q.is_empty() && !name.to_lowercase().contains(&q) {
                            continue;
                        }
                        shown += 1;
                        let mut checked = app.add_mods_profile_selected.contains(id);
                        if ui
                            .checkbox(&mut checked, format!("{name}  v{ver}"))
                            .changed()
                        {
                            if checked {
                                app.add_mods_profile_selected.insert(id.clone());
                            } else {
                                app.add_mods_profile_selected.remove(id);
                            }
                        }
                    }
                    if shown == 0 {
                        ui.label(
                            RichText::new("No matching installed plugins.")
                                .small()
                                .color(p.text_muted),
                        );
                    }
                });

            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let count = app.add_mods_profile_selected.len();
                let lbl = if count > 0 {
                    format!("Add Selected ({count})")
                } else {
                    "Add Selected".to_string()
                };
                if ui
                    .add_enabled(count > 0, primary_button(p, &lbl, p.accent_primary))
                    .clicked()
                {
                    confirm_add = true;
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });

    if confirm_add {
        let ids: Vec<String> = app.add_mods_profile_selected.iter().cloned().collect();
        app.add_mods_to_active_profile(ids);
    }
    if close {
        app.add_mods_profile_open = false;
    }
}

fn draw_share_code_modal(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let Some((name, mut code)) = app.share_code_modal.clone() else {
        return;
    };
    let p = app.palette();
    let mut close = false;
    egui::Window::new(format!("Share Modpack — {name}"))
        .collapsible(false)
        .resizable(false)
        .frame(modal_frame(ctx, p, p.accent_green))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(400.0);
            ui.set_max_width(480.0);
            ui.label(
                RichText::new(
                    "Share this code with friends. When they import it in Solanin, it will create this profile and install any missing catalog mods.",
                )
                .small()
                .color(p.text_muted),
            );
            ui.add_space(8.0);
            ui.add(
                egui::TextEdit::multiline(&mut code)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .interactive(false),
            );
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(primary_button(p, "Copy Code", p.accent_primary))
                    .clicked()
                {
                    ctx.copy_text(code.clone());
                    app.status_message = "Copied modpack share code to clipboard".to_string();
                }
                if ui.button("Close").clicked() {
                    close = true;
                }
            });
        });
    if close {
        app.share_code_modal = None;
    }
}

fn draw_import_code_modal(app: &mut ModLauncherApp, ctx: &egui::Context) {
    if !app.import_code_open {
        return;
    }
    let p = app.palette();
    let mut close = false;
    let mut confirm_pack = None;
    egui::Window::new("Import Modpack Share Code")
        .collapsible(false)
        .resizable(false)
        .frame(modal_frame(ctx, p, p.accent_primary))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(420.0);
            ui.set_max_width(500.0);
            ui.label(
                RichText::new("Paste a SOLANIN1:... share code below:")
                    .small()
                    .color(p.text_muted),
            );
            ui.add_space(6.0);
            if ui
                .add(
                    egui::TextEdit::multiline(&mut app.import_code_input)
                        .desired_rows(3)
                        .hint_text("SOLANIN1:...")
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                if app.import_code_input.trim().is_empty() {
                    app.import_code_preview = None;
                    app.import_code_error = None;
                } else {
                    match decode_profile_share_code(&app.import_code_input) {
                        Ok(pack) => {
                            app.import_code_preview = Some(pack);
                            app.import_code_error = None;
                        }
                        Err(e) => {
                            app.import_code_preview = None;
                            app.import_code_error = Some(e);
                        }
                    }
                }
            }

            if let Some(ref err) = app.import_code_error {
                ui.add_space(6.0);
                ui.label(RichText::new(err).small().color(p.accent_red));
            }

            if let Some(ref pack) = app.import_code_preview {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "Profile: {} ({} plugin(s))",
                        pack.name,
                        pack.mods.len()
                    ))
                    .strong()
                    .color(p.accent_green),
                );
                let mut has_external = false;
                egui::ScrollArea::vertical()
                    .max_height(150.0)
                    .show(ui, |ui| {
                        for id in &pack.mods {
                            if let Some(m) = app.catalog.mods.iter().find(|m| &m.id == id) {
                                let installed = app.state.installed.contains_key(id);
                                if m.user_submitted
                                    || m.github_repo
                                        .as_deref()
                                        .and_then(normalize_github_repo)
                                        .is_some()
                                {
                                    has_external = true;
                                }
                                let tag = if installed { "installed" } else { "will install" };
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(format!("• {} v{} ({tag})", m.name, m.version));
                                    if let Some(slug) =
                                        m.github_repo.as_deref().and_then(normalize_github_repo)
                                    {
                                        if let Some(url) = repo_web_url(&slug) {
                                            if ui.small_button("Source").clicked() {
                                                let _ = open_external_url(&url);
                                            }
                                        }
                                    }
                                });
                            } else {
                                ui.label(
                                    RichText::new(format!("• {id} (not found in catalog)"))
                                        .small()
                                        .color(p.text_muted),
                                );
                            }
                        }
                    });
                if has_external {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Note: This pack includes GitHub or community mods. Review their source code before installing.",
                        )
                        .small()
                        .color(p.accent_amber),
                    );
                }
            }

            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let ready = app.import_code_preview.is_some() && !app.busy;
                if ui
                    .add_enabled(
                        ready,
                        primary_button(p, "Import & Apply", p.accent_primary),
                    )
                    .clicked()
                {
                    confirm_pack = app.import_code_preview.clone();
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });

    if let Some(pack) = confirm_pack {
        app.apply_imported_modpack(pack, ctx.clone());
    }
    if close {
        app.import_code_open = false;
    }
}

fn draw_update_confirm(app: &mut ModLauncherApp, ctx: &egui::Context) {
    if !app.update_confirm_open {
        return;
    }
    let Some(info) = app.available_update.clone() else {
        app.update_confirm_open = false;
        return;
    };
    let p = app.palette();
    let mut close = false;
    let mut start_update = false;
    egui::Window::new(format!("Update Available — {}", info.version))
        .collapsible(false)
        .resizable(false)
        .frame(modal_frame(ctx, p, p.accent_amber))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(380.0);
            ui.set_max_width(480.0);
            ui.label(
                RichText::new(format!(
                    "A new version of Solanin ({}) is ready to install.",
                    info.version
                ))
                .strong(),
            );
            if !info.body.trim().is_empty() {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Release Notes:")
                        .strong()
                        .color(p.accent_primary),
                );
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(info.body.trim()).color(p.text_primary));
                    });
            }
            ui.add_space(12.0);
            let in_place = supports_in_place_update();
            if app.updating_app {
                if let Some(ref prog) = app.download_progress {
                    let (frac, text) = format_download_progress(prog);
                    if prog.total.is_some() {
                        ui.add(
                            egui::ProgressBar::new(frac)
                                .desired_width(f32::INFINITY)
                                .fill(p.accent_amber)
                                .rounding(Rounding::same(p.rounding_btn)),
                        );
                    }
                    ui.label(RichText::new(text).small().color(p.text_primary));
                } else {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        let msg = if in_place {
                            "Downloading update and restarting Solanin..."
                        } else {
                            "Opening GitHub Releases..."
                        };
                        ui.label(msg);
                    });
                }
            } else {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let btn_label = if in_place {
                        "Download & Restart"
                    } else {
                        "Open Download Page"
                    };
                    if ui
                        .add(primary_button(p, btn_label, p.accent_amber))
                        .clicked()
                    {
                        start_update = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            }
        });
    if start_update {
        app.trigger_apply_app_update(info, ctx.clone());
    }
    if close {
        app.update_confirm_open = false;
    }
}

fn draw_post_update_notes(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let Some((ver, notes)) = app.post_update_notes.clone() else {
        return;
    };
    let p = app.palette();
    let mut close = false;
    egui::Window::new(format!("Solanin Updated to {ver}"))
        .collapsible(false)
        .resizable(false)
        .frame(modal_frame(ctx, p, p.accent_green))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(380.0);
            ui.set_max_width(480.0);
            ui.label(
                RichText::new(format!("Successfully updated to Solanin {ver}!"))
                    .strong()
                    .color(p.accent_green),
            );
            if !notes.trim().is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new("What's New:").strong());
                egui::ScrollArea::vertical()
                    .max_height(240.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(notes.trim()).color(p.text_primary));
                    });
            }
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(primary_button(p, "Awesome", p.accent_primary))
                    .clicked()
                {
                    close = true;
                }
            });
        });
    if close {
        app.post_update_notes = None;
    }
}
