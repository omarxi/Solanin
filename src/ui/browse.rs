use crate::app::{BrowseFilter, BrowseView, ModLauncherApp};
use crate::github::{normalize_github_repo, repo_releases_url, repo_web_url};
use crate::models::ModEntry;
use crate::net::open_external_url;
use crate::ui::{
    card_frame, primary_button, ACCENT_AMBER, ACCENT_BLUE, ACCENT_GREEN, ACCENT_RED, BG_MAIN,
    BG_PANEL, TEXT_MUTED, TEXT_PRIMARY,
};
use eframe::egui::{self, Color32, RichText, Rounding, Stroke};

fn requires_install_warning(m: &ModEntry) -> bool {
    m.user_submitted
        || m.github_repo
            .as_deref()
            .and_then(normalize_github_repo)
            .is_some()
}

fn is_image_or_gif(s: &str) -> bool {
    let ext = s.split('?').next().unwrap_or("").to_lowercase();
    !ext.ends_with(".mp4")
        && !ext.ends_with(".webm")
        && !ext.ends_with(".mov")
        && !s.contains("youtube.com")
        && !s.contains("youtu.be")
}

fn first_thumb_url(m: &ModEntry) -> Option<&str> {
    m.icon_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            m.image_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .or_else(|| {
            m.previews
                .iter()
                .map(|s| s.trim())
                .find(|s| !s.is_empty() && is_image_or_gif(s))
        })
}

pub fn draw(app: &mut ModLauncherApp, ctx: &egui::Context) {
    // Show catalog announcement banner when present.
    if !app.announcement_dismissed {
        if let Some(announcement) = app
            .catalog
            .announcement
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
        {
            egui::TopBottomPanel::top("announcement_banner")
                .frame(
                    egui::Frame::none()
                        .fill(Color32::from_rgb(30, 41, 66))
                        .stroke(Stroke::new(1.0_f32, ACCENT_BLUE))
                        .inner_margin(egui::Margin::symmetric(16.0, 8.0)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Notice:").strong().color(ACCENT_BLUE));
                        ui.label(RichText::new(&announcement).color(TEXT_PRIMARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Dismiss").clicked() {
                                app.announcement_dismissed = true;
                            }
                        });
                    });
                });
        }
    }

    let query = app.search_query.trim().to_lowercase();
    let total_count = app.catalog.mods.len();
    let official_count = app.catalog.mods.iter().filter(|m| !m.user_submitted).count();
    let community_count = total_count.saturating_sub(official_count);

    let filtered: Vec<ModEntry> = app
        .catalog
        .mods
        .iter()
        .filter(|m| match app.browse_filter {
            BrowseFilter::All => true,
            BrowseFilter::Official => !m.user_submitted,
            BrowseFilter::Community => m.user_submitted,
        })
        .filter(|m| {
            query.is_empty()
                || m.name.to_lowercase().contains(&query)
                || m.summary.to_lowercase().contains(&query)
                || m.author.to_lowercase().contains(&query)
                || m.tags.iter().any(|t| t.to_lowercase().contains(&query))
        })
        .cloned()
        .collect();

    egui::TopBottomPanel::top("browse_controls")
        .frame(
            egui::Frame::none()
                .fill(BG_MAIN)
                .inner_margin(egui::Margin::symmetric(16.0, 8.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.search_query)
                        .hint_text("Search plugins...")
                        .desired_width(200.0),
                );
                if !app.search_query.is_empty() && ui.small_button("✕").clicked() {
                    app.search_query.clear();
                }
                ui.separator();
                ui.selectable_value(
                    &mut app.browse_filter,
                    BrowseFilter::All,
                    format!("All ({total_count})"),
                );
                ui.selectable_value(
                    &mut app.browse_filter,
                    BrowseFilter::Official,
                    format!("Official ({official_count})"),
                );
                ui.selectable_value(
                    &mut app.browse_filter,
                    BrowseFilter::Community,
                    format!("Community ({community_count})"),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button(RichText::new("Upload a Mod").size(12.5))
                        .on_hover_text("Open the Solanin website to submit your own mod")
                        .clicked()
                    {
                        let _ = open_external_url("https://omarxi.github.io/Solanin/mods.html");
                    }
                    ui.separator();
                    ui.selectable_value(&mut app.browse_view, BrowseView::Grid, "Grid");
                    ui.selectable_value(&mut app.browse_view, BrowseView::List, "List");
                });
            });
        });

    if app.browse_view == BrowseView::Grid {
        draw_grid_view(app, ctx, &filtered);
        return;
    }

    draw_list_sidebar(app, ctx, &filtered);
    draw_detail_panel(app, ctx);
}

fn draw_grid_view(app: &mut ModLauncherApp, ctx: &egui::Context, filtered: &[ModEntry]) {
    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(BG_MAIN)
                .inner_margin(egui::Margin::symmetric(20.0, 14.0)),
        )
        .show(ctx, |ui| {
            if filtered.is_empty() {
                ui.label(RichText::new("No plugins found.").color(TEXT_MUTED));
                return;
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                let cols = ((ui.available_width() / 320.0).floor() as usize).max(1);
                let card_w =
                    ((ui.available_width() - (cols as f32 - 1.0) * 14.0) / cols as f32).max(250.0);

                egui::Grid::new("browse_grid")
                    .num_columns(cols)
                    .spacing(egui::vec2(14.0, 14.0))
                    .show(ui, |ui| {
                        for (idx, m) in filtered.iter().enumerate() {
                            let thumb_url = first_thumb_url(m).map(str::to_string);
                            if let Some(ref u) = thumb_url {
                                app.trigger_fetch_image(u.clone());
                            }

                            let installed = app.state.installed.get(&m.id).cloned();
                            ui.vertical(|ui| {
                                ui.set_width(card_w);
                                ui.set_max_width(card_w);
                                card_frame(false).show(ui, |ui| {
                                    ui.set_width(card_w - 24.0);
                                    ui.set_min_height(145.0);

                                    ui.horizontal(|ui| {
                                        if let Some(ref u) = thumb_url {
                                            if let Some(tex) = app.current_texture(u, ctx) {
                                                ui.add(
                                                    egui::Image::new(tex)
                                                        .fit_to_exact_size(egui::vec2(44.0, 44.0))
                                                        .rounding(Rounding::same(6.0)),
                                                );
                                            }
                                        }
                                        ui.vertical(|ui| {
                                            ui.set_max_width(card_w - 84.0);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&m.name)
                                                        .strong()
                                                        .size(16.0)
                                                        .color(TEXT_PRIMARY),
                                                )
                                                .wrap(),
                                            );
                                            let mut meta = format!("v{}", m.version);
                                            if !m.author.is_empty() {
                                                meta.push_str(&format!(" · {}", m.author));
                                            }
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(
                                                    RichText::new(meta)
                                                        .size(12.5)
                                                        .color(TEXT_MUTED),
                                                );
                                                if m.user_submitted {
                                                    ui.label(
                                                        RichText::new("Community")
                                                            .size(12.5)
                                                            .color(ACCENT_AMBER),
                                                    );
                                                }
                                                if m.github_repo
                                                    .as_deref()
                                                    .and_then(normalize_github_repo)
                                                    .is_some()
                                                {
                                                    ui.label(
                                                        RichText::new("GitHub")
                                                            .size(12.5)
                                                            .color(ACCENT_BLUE),
                                                    );
                                                }
                                            });
                                        });
                                    });

                                    if !m.summary.is_empty() {
                                        ui.add_space(6.0);
                                        let short_sum = if m.summary.chars().count() > 110 {
                                            let s: String = m.summary.chars().take(107).collect();
                                            format!("{s}...")
                                        } else {
                                            m.summary.clone()
                                        };
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(short_sum)
                                                    .size(13.0)
                                                    .color(TEXT_MUTED),
                                            )
                                            .wrap(),
                                        );
                                    }

                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        if ui.button("Details").clicked() {
                                            app.selected_catalog_id = Some(m.id.clone());
                                            app.browse_view = BrowseView::List;
                                        }
                                        match installed {
                                            None => {
                                                if ui
                                                    .add_enabled(
                                                        !app.busy,
                                                        primary_button("Install", ACCENT_BLUE),
                                                    )
                                                    .clicked()
                                                {
                                                    if requires_install_warning(m) {
                                                        app.warning_mod = Some(m.clone());
                                                    } else {
                                                        app.trigger_install_mod(
                                                            m.clone(),
                                                            ctx.clone(),
                                                        );
                                                    }
                                                }
                                            }
                                            Some(inst) => {
                                                if inst.version != m.version
                                                    && ui
                                                        .add_enabled(
                                                            !app.busy,
                                                            primary_button("Update", ACCENT_AMBER),
                                                        )
                                                        .clicked()
                                                {
                                                    if requires_install_warning(m) {
                                                        app.warning_mod = Some(m.clone());
                                                    } else {
                                                        app.trigger_install_mod(
                                                            m.clone(),
                                                            ctx.clone(),
                                                        );
                                                    }
                                                }
                                                let (lbl, col) = if inst.enabled {
                                                    ("Disable", Color32::from_rgb(55, 62, 78))
                                                } else {
                                                    ("Enable", ACCENT_GREEN)
                                                };
                                                if ui.add(primary_button(lbl, col)).clicked() {
                                                    app.toggle_mod_enabled(&m.id);
                                                }
                                            }
                                        }
                                    });
                                });
                            });

                            if (idx + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });
            });
        });
}

fn draw_list_sidebar(app: &mut ModLauncherApp, ctx: &egui::Context, filtered: &[ModEntry]) {
    egui::SidePanel::left("browse_list")
        .resizable(false)
        .exact_width(300.0)
        .frame(
            egui::Frame::none()
                .fill(BG_MAIN)
                .inner_margin(egui::Margin::same(12.0)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                if filtered.is_empty() {
                    ui.add_space(16.0);
                    ui.label(RichText::new("No plugins found.").color(TEXT_MUTED));
                    return;
                }

                for m in filtered {
                    let selected = app.selected_catalog_id.as_deref() == Some(&m.id);
                    let thumb_url = first_thumb_url(m).map(str::to_string);
                    if let Some(ref u) = thumb_url {
                        app.trigger_fetch_image(u.clone());
                    }
                    let installed = app.state.installed.get(&m.id);

                    let resp = card_frame(selected)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                if let Some(ref u) = thumb_url {
                                    if let Some(tex) = app.current_texture(u, ctx) {
                                        ui.add(
                                            egui::Image::new(tex)
                                                .fit_to_exact_size(egui::vec2(44.0, 44.0))
                                                .rounding(Rounding::same(6.0)),
                                        );
                                    }
                                }

                                ui.vertical(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&m.name)
                                                .strong()
                                                .size(14.0)
                                                .color(TEXT_PRIMARY),
                                        )
                                        .wrap(),
                                    );
                                    ui.horizontal(|ui| {
                                        let meta = if m.author.is_empty() {
                                            format!("v{}", m.version)
                                        } else {
                                            format!("v{}  ·  {}", m.version, m.author)
                                        };
                                        ui.label(RichText::new(meta).small().color(TEXT_MUTED));
                                        if m.user_submitted {
                                            ui.label(
                                                RichText::new("Community")
                                                    .small()
                                                    .color(ACCENT_AMBER),
                                            );
                                        }
                                        if m.github_repo
                                            .as_deref()
                                            .and_then(normalize_github_repo)
                                            .is_some()
                                        {
                                            ui.label(
                                                RichText::new("GitHub").small().color(ACCENT_BLUE),
                                            );
                                        }
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| match installed {
                                                Some(inst) if inst.version != m.version => {
                                                    ui.label(
                                                        RichText::new("Update")
                                                            .small()
                                                            .color(ACCENT_AMBER),
                                                    );
                                                }
                                                Some(inst) if inst.enabled => {
                                                    ui.label(
                                                        RichText::new("Enabled")
                                                            .small()
                                                            .color(ACCENT_GREEN),
                                                    );
                                                }
                                                Some(_) => {
                                                    ui.label(
                                                        RichText::new("Disabled")
                                                            .small()
                                                            .color(TEXT_MUTED),
                                                    );
                                                }
                                                None => {}
                                            },
                                        );
                                    });
                                });
                            });
                        })
                        .response
                        .interact(egui::Sense::click());

                    if resp.clicked() {
                        app.selected_catalog_id = Some(m.id.clone());
                    }
                    ui.add_space(4.0);
                }
            });
        });
}

fn draw_detail_panel(app: &mut ModLauncherApp, ctx: &egui::Context) {
    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(BG_MAIN)
                .inner_margin(egui::Margin::symmetric(20.0, 16.0)),
        )
        .show(ctx, |ui| {
            let selected_mod = app
                .selected_catalog_id
                .as_ref()
                .and_then(|id| app.catalog.mods.iter().find(|m| &m.id == id))
                .cloned();

            let Some(m) = selected_mod else {
                ui.centered_and_justified(|ui| {
                    ui.label(RichText::new("Select a plugin to view details.").color(TEXT_MUTED));
                });
                return;
            };

            card_frame(false).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if let Some(icon_u) = m
                        .icon_url
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                    {
                        app.trigger_fetch_image(icon_u.clone());
                        if let Some(tex) = app.current_texture(&icon_u, ctx) {
                            ui.add(
                                egui::Image::new(tex)
                                    .fit_to_exact_size(egui::vec2(48.0, 48.0))
                                    .rounding(Rounding::same(8.0)),
                            );
                        }
                    }

                    ui.vertical(|ui| {
                        ui.label(RichText::new(&m.name).size(22.0).strong());
                        let sub = if m.author.is_empty() {
                            format!("v{}  ·  {}", m.version, m.install_target.label())
                        } else {
                            format!(
                                "v{}  ·  by {}  ·  {}",
                                m.version,
                                m.author,
                                m.install_target.label()
                            )
                        };
                        ui.label(RichText::new(sub).color(TEXT_MUTED));
                        if m.user_submitted {
                            ui.label(
                                RichText::new("COMMUNITY UPLOADED")
                                    .small()
                                    .strong()
                                    .color(ACCENT_AMBER),
                            );
                        }
                        if let Some(slug) =
                            m.github_repo.as_deref().and_then(normalize_github_repo)
                        {
                            ui.label(
                                RichText::new(format!("Synced from GitHub · {slug}"))
                                    .small()
                                    .color(ACCENT_BLUE),
                            );
                        }
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let installed = app.state.installed.get(&m.id).cloned();
                        match installed {
                            None => {
                                if ui
                                    .add_enabled(!app.busy, primary_button("Install", ACCENT_BLUE))
                                    .clicked()
                                {
                                    if requires_install_warning(&m) {
                                        app.warning_mod = Some(m.clone());
                                    } else {
                                        app.trigger_install_mod(m.clone(), ctx.clone());
                                    }
                                }
                            }
                            Some(inst) => {
                                if ui.add(primary_button("Uninstall", ACCENT_RED)).clicked() {
                                    app.confirm_uninstall = Some((m.id.clone(), m.name.clone()));
                                }

                                let (toggle_lbl, toggle_col) = if inst.enabled {
                                    ("Disable", Color32::from_rgb(55, 62, 78))
                                } else {
                                    ("Enable", ACCENT_GREEN)
                                };
                                if ui.add(primary_button(toggle_lbl, toggle_col)).clicked() {
                                    app.toggle_mod_enabled(&m.id);
                                }

                                if inst.version != m.version
                                    && ui
                                        .add_enabled(
                                            !app.busy,
                                            primary_button("Update", ACCENT_AMBER),
                                        )
                                        .clicked()
                                {
                                    if requires_install_warning(&m) {
                                        app.warning_mod = Some(m.clone());
                                    } else {
                                        app.trigger_install_mod(m.clone(), ctx.clone());
                                    }
                                }
                            }
                        }
                        if let Some(url) = m.github_repo.as_deref().and_then(repo_web_url) {
                            if ui.button("GitHub").clicked() {
                                if let Err(e) = open_external_url(&url) {
                                    app.status_message = e;
                                }
                            }
                        }
                        if let Some(ref vt_url) = m.virustotal_url {
                            if ui.button("VirusTotal").clicked() {
                                if let Err(e) = open_external_url(vt_url) {
                                    app.status_message = e;
                                }
                            }
                        }
                    });
                });

                if !m.tags.is_empty() {
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        for tag in &m.tags {
                            egui::Frame::none()
                                .fill(Color32::from_rgb(38, 43, 56))
                                .rounding(Rounding::same(4.0))
                                .inner_margin(egui::Margin::symmetric(8.0, 3.0))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(tag).small().color(TEXT_MUTED));
                                });
                        }
                    });
                }
            });

            ui.add_space(12.0);

            egui::ScrollArea::vertical().show(ui, |ui| {
                if !m.instructions.trim().is_empty() {
                    egui::Frame::none()
                        .fill(BG_PANEL)
                        .stroke(Stroke::new(1.0_f32, ACCENT_BLUE))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("How to use:").strong().color(ACCENT_BLUE));
                                ui.label(
                                    RichText::new(m.instructions.trim()).color(TEXT_PRIMARY),
                                );
                            });
                        });
                    ui.add_space(10.0);
                }

                let mut all_media: Vec<String> = Vec::new();
                for u in m
                    .image_url
                    .iter()
                    .chain(m.video_url.iter())
                    .chain(m.previews.iter())
                {
                    let trimmed = u.trim();
                    if !trimmed.is_empty() && !all_media.iter().any(|x| x == trimmed) {
                        all_media.push(trimmed.to_string());
                    }
                }

                for trimmed in &all_media {
                    let clean = trimmed.split('?').next().unwrap_or("").to_lowercase();
                    let is_video_link = clean.ends_with(".mp4")
                        || clean.ends_with(".webm")
                        || clean.ends_with(".mov")
                        || trimmed.contains("youtube.com")
                        || trimmed.contains("youtu.be");

                    if is_video_link {
                        if ui.button("▶  Watch Preview Video").clicked() {
                            if let Err(e) = open_external_url(trimmed) {
                                app.status_message = e;
                            }
                        }
                        ui.add_space(8.0);
                        continue;
                    }

                    if let Some(tex) = app.current_texture(trimmed, ctx) {
                        ui.add(
                            egui::Image::new(tex)
                                .max_width(ui.available_width().min(520.0))
                                .max_height(260.0)
                                .rounding(Rounding::same(8.0)),
                        );
                        ui.add_space(10.0);
                    } else if app.loading_images.contains(trimmed) {
                        ui.label(RichText::new("Loading preview...").small().color(TEXT_MUTED));
                        ui.add_space(8.0);
                    } else if !app.preview_textures.contains_key(trimmed) {
                        app.trigger_fetch_image(trimmed.to_string());
                    }
                }

                if !m.summary.is_empty() {
                    ui.label(RichText::new(&m.summary).size(15.0).strong());
                    ui.add_space(8.0);
                }
                let desc = if m.description.is_empty() {
                    "No description provided."
                } else {
                    &m.description
                };
                ui.label(RichText::new(desc).size(14.0).color(TEXT_PRIMARY));

                if !m.changelog.is_empty() {
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("What's New").size(16.0).strong());
                        if let Some(rel_url) = m.github_repo.as_deref().and_then(repo_releases_url) {
                            if ui.small_button("View on GitHub Releases").clicked() {
                                if let Err(e) = open_external_url(&rel_url) {
                                    app.status_message = e;
                                }
                            }
                        }
                    });
                    ui.add_space(6.0);
                    for note in &m.changelog {
                        card_frame(false).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let header = if note.date.is_empty() {
                                format!("v{}", note.version)
                            } else {
                                format!("v{}  ·  {}", note.version, note.date)
                            };
                            ui.label(RichText::new(header).strong().color(ACCENT_BLUE));
                            if !note.notes.is_empty() {
                                ui.label(RichText::new(&note.notes).color(TEXT_PRIMARY));
                            }
                        });
                        ui.add_space(4.0);
                    }
                }
            });
        });
}
