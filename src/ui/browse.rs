use crate::app::{BrowseFilter, BrowseSort, BrowseView, ModLauncherApp};
use crate::github::{normalize_github_repo, repo_releases_url, repo_web_url};
use crate::models::ModEntry;
use crate::net::open_external_url;
use crate::ui::format_count;
use crate::ui::theme::{badge_label, card_frame, primary_button};
use eframe::egui::{self, RichText, Rounding, Stroke};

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
    let p = app.palette();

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
                        .fill(p.banner_bg)
                        .stroke(Stroke::new(p.stroke_width, p.accent_primary))
                        .inner_margin(egui::Margin::symmetric(16.0, 8.0)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Notice:").strong().color(p.accent_primary));
                        ui.label(RichText::new(&announcement).color(p.text_primary));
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
    let active_tag = app.selected_tag.clone();
    let total_count = app.catalog.mods.len();
    let official_count = app.catalog.mods.iter().filter(|m| !m.user_submitted).count();
    let community_count = total_count.saturating_sub(official_count);

    let mut filtered: Vec<ModEntry> = app
        .catalog
        .mods
        .iter()
        .filter(|m| match app.browse_filter {
            BrowseFilter::All => true,
            BrowseFilter::Official => !m.user_submitted,
            BrowseFilter::Community => m.user_submitted,
        })
        .filter(|m| {
            if let Some(ref tag) = active_tag {
                if !m.tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                    return false;
                }
            }
            query.is_empty()
                || m.name.to_lowercase().contains(&query)
                || m.summary.to_lowercase().contains(&query)
                || m.author.to_lowercase().contains(&query)
                || m.tags.iter().any(|t| t.to_lowercase().contains(&query))
        })
        .cloned()
        .collect();

    match app.browse_sort {
        BrowseSort::Featured => {}
        BrowseSort::RecentlyUpdated => {
            filtered.sort_by(|a, b| {
                b.updated_at
                    .cmp(&a.updated_at)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });
        }
        BrowseSort::MostPopular => {
            filtered.sort_by(|a, b| {
                b.downloads
                    .cmp(&a.downloads)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });
        }
        BrowseSort::NameAZ => {
            filtered.sort_by_key(|a| a.name.to_lowercase());
        }
    }

    egui::TopBottomPanel::top("browse_controls")
        .frame(
            egui::Frame::none()
                .fill(p.bg_main)
                .inner_margin(egui::Margin::symmetric(16.0, 8.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.search_query)
                        .hint_text("Search plugins...")
                        .desired_width(180.0),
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

                ui.separator();
                egui::ComboBox::from_id_salt("browse_sort_combo")
                    .selected_text(format!("Sort: {}", app.browse_sort.label()))
                    .width(145.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut app.browse_sort,
                            BrowseSort::Featured,
                            BrowseSort::Featured.label(),
                        );
                        ui.selectable_value(
                            &mut app.browse_sort,
                            BrowseSort::RecentlyUpdated,
                            BrowseSort::RecentlyUpdated.label(),
                        );
                        ui.selectable_value(
                            &mut app.browse_sort,
                            BrowseSort::MostPopular,
                            BrowseSort::MostPopular.label(),
                        );
                        ui.selectable_value(
                            &mut app.browse_sort,
                            BrowseSort::NameAZ,
                            BrowseSort::NameAZ.label(),
                        );
                    });

                if let Some(ref tag) = app.selected_tag.clone() {
                    if ui
                        .button(
                            RichText::new(format!("Tag: {tag}  ✕"))
                                .small()
                                .color(p.accent_primary),
                        )
                        .clicked()
                    {
                        app.selected_tag = None;
                    }
                }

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
    let p = app.palette();
    let img_round = Rounding::same(6.0);

    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(p.bg_main)
                .inner_margin(egui::Margin::symmetric(20.0, 14.0)),
        )
        .show(ctx, |ui| {
            if filtered.is_empty() {
                ui.label(RichText::new("No plugins found.").color(p.text_muted));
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
                                card_frame(p, false).show(ui, |ui| {
                                    ui.set_width(card_w - 24.0);
                                    ui.set_min_height(150.0);

                                    ui.horizontal(|ui| {
                                        if let Some(ref u) = thumb_url {
                                            if let Some(tex) = app.current_texture(u, ctx) {
                                                ui.add(
                                                    egui::Image::new(tex)
                                                        .fit_to_exact_size(egui::vec2(44.0, 44.0))
                                                        .rounding(img_round),
                                                );
                                            }
                                        }
                                        ui.vertical(|ui| {
                                            ui.set_max_width(card_w - 84.0);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&m.name)
                                                        .strong()
                                                        .size(15.5)
                                                        .color(p.text_primary),
                                                )
                                                .wrap(),
                                            );
                                            let mut meta = format!("v{}", m.version);
                                            if !m.author.is_empty() {
                                                meta.push_str(&format!(" · {}", m.author));
                                            }
                                            if m.downloads > 0 {
                                                meta.push_str(&format!(
                                                    " · ↓ {}",
                                                    format_count(m.downloads)
                                                ));
                                            }
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(
                                                    RichText::new(meta)
                                                        .size(12.0)
                                                        .color(p.text_muted),
                                                );
                                                if m.user_submitted {
                                                    badge_label(ui, p, "COMMUNITY", p.accent_amber);
                                                }
                                                if m.github_repo
                                                    .as_deref()
                                                    .and_then(normalize_github_repo)
                                                    .is_some()
                                                {
                                                    badge_label(ui, p, "GITHUB", p.accent_primary);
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
                                                    .color(p.text_muted),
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
                                                        primary_button(
                                                            p,
                                                            "Install",
                                                            p.accent_primary,
                                                        ),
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
                                                            primary_button(
                                                                p,
                                                                "Update",
                                                                p.accent_amber,
                                                            ),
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
                                                    ("Disable", p.bg_button_hover)
                                                } else {
                                                    ("Enable", p.accent_green)
                                                };
                                                if ui.add(primary_button(p, lbl, col)).clicked() {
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
    let p = app.palette();
    let img_round = Rounding::same(6.0);

    egui::SidePanel::left("browse_list")
        .resizable(false)
        .exact_width(310.0)
        .frame(
            egui::Frame::none()
                .fill(p.bg_main)
                .inner_margin(egui::Margin::same(12.0)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                if filtered.is_empty() {
                    ui.add_space(16.0);
                    ui.label(RichText::new("No plugins found.").color(p.text_muted));
                    return;
                }

                for m in filtered {
                    let selected = app.selected_catalog_id.as_deref() == Some(&m.id);
                    let thumb_url = first_thumb_url(m).map(str::to_string);
                    if let Some(ref u) = thumb_url {
                        app.trigger_fetch_image(u.clone());
                    }
                    let installed = app.state.installed.get(&m.id);

                    let resp = card_frame(p, selected)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                if let Some(ref u) = thumb_url {
                                    if let Some(tex) = app.current_texture(u, ctx) {
                                        ui.add(
                                            egui::Image::new(tex)
                                                .fit_to_exact_size(egui::vec2(44.0, 44.0))
                                                .rounding(img_round),
                                        );
                                    }
                                }

                                ui.vertical(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&m.name)
                                                .strong()
                                                .size(14.0)
                                                .color(p.text_primary),
                                        )
                                        .wrap(),
                                    );
                                    ui.horizontal_wrapped(|ui| {
                                        let mut meta = if m.author.is_empty() {
                                            format!("v{}", m.version)
                                        } else {
                                            format!("v{} · {}", m.version, m.author)
                                        };
                                        if m.downloads > 0 {
                                            meta.push_str(&format!(
                                                " · ↓{}",
                                                format_count(m.downloads)
                                            ));
                                        }
                                        ui.label(RichText::new(meta).small().color(p.text_muted));
                                        if m.user_submitted {
                                            ui.label(
                                                RichText::new("Community")
                                                    .small()
                                                    .color(p.accent_amber),
                                            );
                                        }
                                        if m.github_repo
                                            .as_deref()
                                            .and_then(normalize_github_repo)
                                            .is_some()
                                        {
                                            ui.label(
                                                RichText::new("GitHub")
                                                    .small()
                                                    .color(p.accent_primary),
                                            );
                                        }
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| match installed {
                                                Some(inst) if inst.version != m.version => {
                                                    ui.label(
                                                        RichText::new("Update")
                                                            .small()
                                                            .strong()
                                                            .color(p.accent_amber),
                                                    );
                                                }
                                                Some(inst) if inst.enabled => {
                                                    ui.label(
                                                        RichText::new("Enabled")
                                                            .small()
                                                            .color(p.accent_green),
                                                    );
                                                }
                                                Some(_) => {
                                                    ui.label(
                                                        RichText::new("Disabled")
                                                            .small()
                                                            .color(p.text_muted),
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

                    if resp.hovered() && !selected {
                        ui.painter().rect_stroke(
                            resp.rect,
                            Rounding::same(p.rounding_card),
                            Stroke::new(p.stroke_width, p.border_hover),
                        );
                    }

                    if resp.clicked() {
                        app.selected_catalog_id = Some(m.id.clone());
                    }
                    ui.add_space(5.0);
                }
            });
        });
}

fn draw_detail_panel(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let p = app.palette();
    let img_round = Rounding::same(8.0);

    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(p.bg_main)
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
                    ui.label(
                        RichText::new("Select a plugin to view details.").color(p.text_muted),
                    );
                });
                return;
            };

            card_frame(p, false).show(ui, |ui| {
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
                                    .fit_to_exact_size(egui::vec2(50.0, 50.0))
                                    .rounding(img_round),
                            );
                        }
                    }

                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&m.name)
                                .size(21.0)
                                .strong()
                                .color(p.text_primary),
                        );
                        let mut sub = if m.author.is_empty() {
                            format!("v{}  ·  {}", m.version, m.install_target.label())
                        } else {
                            format!(
                                "v{}  ·  by {}  ·  {}",
                                m.version,
                                m.author,
                                m.install_target.label()
                            )
                        };
                        if m.downloads > 0 {
                            sub.push_str(&format!("  ·  ↓ {} installs", format_count(m.downloads)));
                        }
                        ui.label(RichText::new(sub).color(p.text_muted));
                        ui.horizontal_wrapped(|ui| {
                            if m.user_submitted {
                                badge_label(ui, p, "COMMUNITY UPLOADED", p.accent_amber);
                            }
                            if let Some(slug) =
                                m.github_repo.as_deref().and_then(normalize_github_repo)
                            {
                                badge_label(ui, p, &format!("GITHUB · {slug}"), p.accent_primary);
                            }
                        });
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let installed = app.state.installed.get(&m.id).cloned();
                        match installed {
                            None => {
                                if ui
                                    .add_enabled(
                                        !app.busy,
                                        primary_button(p, "Install", p.accent_primary),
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
                            Some(inst) => {
                                if ui
                                    .add(primary_button(p, "Uninstall", p.accent_red))
                                    .clicked()
                                {
                                    app.confirm_uninstall = Some((m.id.clone(), m.name.clone()));
                                }

                                let (toggle_lbl, toggle_col) = if inst.enabled {
                                    ("Disable", p.bg_button_hover)
                                } else {
                                    ("Enable", p.accent_green)
                                };
                                if ui.add(primary_button(p, toggle_lbl, toggle_col)).clicked() {
                                    app.toggle_mod_enabled(&m.id);
                                }

                                if inst.version != m.version
                                    && ui
                                        .add_enabled(
                                            !app.busy,
                                            primary_button(p, "Update", p.accent_amber),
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

                if m.available_releases.len() > 1 {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Version:").small().color(p.text_muted));
                        let current_sel = app
                            .selected_release_version
                            .get(&m.id)
                            .cloned()
                            .unwrap_or_else(|| m.available_releases[0].version.clone());

                        egui::ComboBox::from_id_salt(format!("ver_picker_{}", m.id))
                            .selected_text(format!("v{current_sel}"))
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                for (ri, rel) in m.available_releases.iter().enumerate() {
                                    let lbl = if ri == 0 {
                                        format!("v{} (Latest)", rel.version)
                                    } else if rel.prerelease {
                                        format!("v{} (Pre-release)", rel.version)
                                    } else if !rel.date.is_empty() {
                                        format!("v{} ({})", rel.version, rel.date)
                                    } else {
                                        format!("v{}", rel.version)
                                    };
                                    if ui
                                        .selectable_label(current_sel == rel.version, lbl)
                                        .clicked()
                                    {
                                        app.selected_release_version
                                            .insert(m.id.clone(), rel.version.clone());
                                    }
                                }
                            });

                        if let Some(chosen_rel) =
                            m.available_releases.iter().find(|r| r.version == current_sel)
                        {
                            let inst_ver = app.state.installed.get(&m.id).map(|i| i.version.as_str());
                            let btn_txt = if inst_ver == Some(chosen_rel.version.as_str()) {
                                format!("Reinstall v{}", chosen_rel.version)
                            } else {
                                format!("Install v{}", chosen_rel.version)
                            };
                            if ui
                                .add_enabled(!app.busy, egui::Button::new(btn_txt))
                                .clicked()
                            {
                                let mut target_entry = m.clone();
                                target_entry.version = chosen_rel.version.clone();
                                target_entry.download_url = chosen_rel.download_url.clone();
                                target_entry.sha256 = chosen_rel.sha256.clone();
                                if requires_install_warning(&target_entry) {
                                    app.warning_mod = Some(target_entry);
                                } else {
                                    app.trigger_install_mod(target_entry, ctx.clone());
                                }
                            }
                        }
                    });
                }

                if !m.tags.is_empty() {
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        for tag in &m.tags {
                            let is_active = app
                                .selected_tag
                                .as_deref()
                                .map(|t| t.eq_ignore_ascii_case(tag))
                                .unwrap_or(false);
                            let btn = egui::Button::new(RichText::new(tag).small().color(
                                if is_active {
                                    p.accent_primary_text
                                } else {
                                    p.text_muted
                                },
                            ))
                            .fill(if is_active {
                                p.accent_primary
                            } else {
                                p.badge_bg
                            })
                            .rounding(Rounding::same(4.0))
                            .stroke(Stroke::NONE);
                            if ui.add(btn).on_hover_text("Filter by tag").clicked() {
                                if is_active {
                                    app.selected_tag = None;
                                } else {
                                    app.selected_tag = Some(tag.clone());
                                }
                            }
                        }
                    });
                }
            });

            ui.add_space(12.0);

            egui::ScrollArea::vertical().show(ui, |ui| {
                if !m.instructions.trim().is_empty() {
                    egui::Frame::none()
                        .fill(p.bg_panel)
                        .stroke(Stroke::new(p.stroke_width, p.accent_primary))
                        .rounding(Rounding::same(p.rounding_btn))
                        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new("How to use:").strong().color(p.accent_primary),
                                );
                                ui.label(
                                    RichText::new(m.instructions.trim()).color(p.text_primary),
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
                                .rounding(img_round),
                        );
                        ui.add_space(10.0);
                    } else if app.loading_images.contains(trimmed) {
                        ui.label(
                            RichText::new("Loading preview...")
                                .small()
                                .color(p.text_muted),
                        );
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
                ui.label(RichText::new(desc).size(14.0).color(p.text_primary));

                if !m.changelog.is_empty() {
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("What's New").size(16.0).strong());
                        if let Some(rel_url) = m.github_repo.as_deref().and_then(repo_releases_url)
                        {
                            if ui.small_button("View on GitHub Releases").clicked() {
                                if let Err(e) = open_external_url(&rel_url) {
                                    app.status_message = e;
                                }
                            }
                        }
                    });
                    ui.add_space(6.0);
                    for note in &m.changelog {
                        card_frame(p, false).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let header = if note.date.is_empty() {
                                format!("v{}", note.version)
                            } else {
                                format!("v{}  ·  {}", note.version, note.date)
                            };
                            ui.label(RichText::new(header).strong().color(p.accent_primary));
                            if !note.notes.is_empty() {
                                ui.label(RichText::new(&note.notes).color(p.text_primary));
                            }
                        });
                        ui.add_space(5.0);
                    }
                }
            });
        });
}
