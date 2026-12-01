use crate::app::ModLauncherApp;
use crate::github::{normalize_github_repo, repo_releases_url, repo_web_url};
use crate::models::ModEntry;
use crate::net::open_external_url;
use crate::ui::{
    card_frame, modal_frame, primary_button, ACCENT_AMBER, ACCENT_BLUE, ACCENT_GREEN, ACCENT_RED,
    BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::updater::supports_in_place_update;
use eframe::egui::{self, RichText};

/// Draws all global modal windows once per frame (never duplicated inside tabs).
pub fn draw(app: &mut ModLauncherApp, ctx: &egui::Context) {
    draw_install_popup(app, ctx);
    draw_community_warning(app, ctx);
    draw_confirm_update_all(app, ctx);
    draw_confirm_uninstall(app, ctx);
    draw_switch_library(app, ctx);
    draw_update_confirm(app, ctx);
    draw_post_update_notes(app, ctx);
}

fn draw_install_popup(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let Some((name, instr)) = app.install_popup.clone() else {
        return;
    };
    let mut close = false;
    egui::Window::new(format!("{name} Installed"))
        .collapsible(false)
        .resizable(false)
        .frame(modal_frame(ctx, BORDER_SUBTLE))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(340.0);
            ui.label(RichText::new("How to use:").strong());
            ui.add_space(4.0);
            ui.label(RichText::new(&instr).color(TEXT_PRIMARY));
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(primary_button("Got it", ACCENT_BLUE)).clicked() {
                    close = true;
                }
            });
        });
    if close {
        app.install_popup = None;
    }
}

fn draw_community_warning(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let Some(warn_entry) = app.warning_mod.clone() else {
        return;
    };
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
        .frame(modal_frame(ctx, ACCENT_AMBER))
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
                        .color(ACCENT_AMBER),
                    );
                } else {
                    ui.label(
                        RichText::new(format!(
                            "\"{}\" downloads directly from an external GitHub repository ({slug}).",
                            warn_entry.name
                        ))
                        .strong()
                        .color(ACCENT_AMBER),
                    );
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Because releases come directly from GitHub and can be updated by the repository owner at any time, please review the mod's source code and latest release before installing. You are responsible for any third-party plugins you install.",
                    )
                    .color(TEXT_PRIMARY),
                );
            } else {
                ui.label(
                    RichText::new(format!(
                        "\"{}\" was submitted by a community user and is not verified by the Solanin author.",
                        warn_entry.name
                    ))
                    .strong()
                    .color(ACCENT_AMBER),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "You are responsible for anything you choose to install. Always review the VirusTotal scan before continuing.",
                    )
                    .color(TEXT_PRIMARY),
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
                    .add(primary_button("I Understand, Install", ACCENT_AMBER))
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
    let mut close = false;
    let mut confirmed = false;
    egui::Window::new("Review Updates Before Installing")
        .collapsible(false)
        .resizable(false)
        .frame(modal_frame(ctx, ACCENT_AMBER))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_max_width(470.0);
            ui.label(
                RichText::new(
                    "One or more updates come from a GitHub repository or community submission.",
                )
                .strong()
                .color(ACCENT_AMBER),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Please review each external repository's source code and latest release before updating:",
                )
                .color(TEXT_PRIMARY),
            );
            ui.add_space(8.0);
            egui::ScrollArea::vertical()
                .max_height(200.0)
                .show(ui, |ui| {
                    for m in &updates {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(format!("• {} v{}", m.name, m.version)).strong());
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
                    .add(primary_button("I Understand, Update All", ACCENT_AMBER))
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
    let mut close = false;
    let mut confirmed = false;
    egui::Window::new("Confirm Uninstall")
        .collapsible(false)
        .resizable(false)
        .frame(modal_frame(ctx, ACCENT_RED))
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
                    .color(TEXT_MUTED),
            );
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(primary_button("Uninstall", ACCENT_RED)).clicked() {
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
    let mut close = false;
    let mut chosen: Option<ModEntry> = None;
    egui::Window::new(format!("Switch \"{local_name}\" to Official / Catalog"))
        .collapsible(false)
        .resizable(true)
        .default_size([480.0, 420.0])
        .frame(modal_frame(ctx, ACCENT_BLUE))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(
                RichText::new(
                    "Pick any mod from the library to replace this local plugin and receive updates:",
                )
                .small()
                .color(TEXT_MUTED),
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
                            RichText::new("No matching catalog mods found.").color(TEXT_MUTED),
                        );
                    }
                    for m in choices {
                        card_frame(false).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(&m.name).strong());
                                        if m.user_submitted {
                                            ui.label(
                                                RichText::new("Community")
                                                    .small()
                                                    .color(ACCENT_AMBER),
                                            );
                                        } else {
                                            ui.label(
                                                RichText::new("Official")
                                                    .small()
                                                    .color(ACCENT_BLUE),
                                            );
                                        }
                                    });
                                    let meta = if m.author.is_empty() {
                                        format!("v{}", m.version)
                                    } else {
                                        format!("v{}  ·  {}", m.version, m.author)
                                    };
                                    ui.label(RichText::new(meta).small().color(TEXT_MUTED));
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add_enabled(
                                                !app.busy,
                                                primary_button("Switch", ACCENT_BLUE),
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

fn draw_update_confirm(app: &mut ModLauncherApp, ctx: &egui::Context) {
    if !app.update_confirm_open {
        return;
    }
    let Some(info) = app.available_update.clone() else {
        app.update_confirm_open = false;
        return;
    };
    let mut close = false;
    let mut start_update = false;
    egui::Window::new(format!("Update Available — {}", info.version))
        .collapsible(false)
        .resizable(false)
        .frame(modal_frame(ctx, ACCENT_AMBER))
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
                ui.label(RichText::new("Release Notes:").strong().color(ACCENT_BLUE));
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(info.body.trim()).color(TEXT_PRIMARY));
                    });
            }
            ui.add_space(12.0);
            let in_place = supports_in_place_update();
            if app.updating_app {
                ui.horizontal(|ui| {
                    ui.spinner();
                    let msg = if in_place {
                        "Downloading update and restarting Solanin..."
                    } else {
                        "Opening GitHub Releases..."
                    };
                    ui.label(msg);
                });
            } else {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let btn_label = if in_place {
                        "Download & Restart"
                    } else {
                        "Open Download Page"
                    };
                    if ui.add(primary_button(btn_label, ACCENT_AMBER)).clicked() {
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
    let mut close = false;
    egui::Window::new(format!("Solanin Updated to {ver}"))
        .collapsible(false)
        .resizable(false)
        .frame(modal_frame(ctx, ACCENT_GREEN))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(380.0);
            ui.set_max_width(480.0);
            ui.label(
                RichText::new(format!("Successfully updated to Solanin {ver}!"))
                    .strong()
                    .color(ACCENT_GREEN),
            );
            if !notes.trim().is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new("What's New:").strong());
                egui::ScrollArea::vertical()
                    .max_height(240.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(notes.trim()).color(TEXT_PRIMARY));
                    });
            }
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(primary_button("Awesome", ACCENT_BLUE)).clicked() {
                    close = true;
                }
            });
        });
    if close {
        app.post_update_notes = None;
    }
}
