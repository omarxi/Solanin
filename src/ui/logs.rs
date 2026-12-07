use crate::app::{LogFilter, ModLauncherApp};
use crate::ui::theme::primary_button;
use eframe::egui::{self, RichText, Rounding, Stroke};
use std::time::Duration;

pub fn draw(app: &mut ModLauncherApp, ctx: &egui::Context) {
    let p = app.palette();

    if app.log_auto_refresh {
        if app.last_log_refresh.elapsed() >= Duration::from_secs(2) {
            app.refresh_logs();
        }
        ctx.request_repaint_after(Duration::from_secs(2));
    }

    let log_path = app
        .state
        .config
        .game_dir
        .as_ref()
        .map(|g| g.join("BepInEx").join("LogOutput.log"));

    egui::TopBottomPanel::top("logs_toolbar")
        .frame(
            egui::Frame::none()
                .fill(p.bg_main)
                .inner_margin(egui::Margin::symmetric(16.0, 10.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("BepInEx Log Viewer").size(18.0).strong());
                ui.separator();
                ui.selectable_value(&mut app.log_filter, LogFilter::All, "All");
                ui.selectable_value(
                    &mut app.log_filter,
                    LogFilter::WarningsAndErrors,
                    "Warnings & Errors",
                );
                ui.selectable_value(&mut app.log_filter, LogFilter::ErrorsOnly, "Errors Only");
                ui.separator();
                ui.add(
                    egui::TextEdit::singleline(&mut app.log_search)
                        .hint_text("Search log...")
                        .desired_width(160.0),
                );
                ui.checkbox(&mut app.log_auto_refresh, "Auto-refresh");

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(primary_button(p, "Copy Support Bundle", p.accent_primary))
                        .on_hover_text(
                            "Copy OS, Solanin version, enabled mods, and error lines to clipboard",
                        )
                        .clicked()
                    {
                        app.refresh_logs();
                        let bundle = app.build_support_bundle();
                        ctx.copy_text(bundle);
                        app.status_message = "Copied support bundle to clipboard".to_string();
                    }
                    if let Some(ref lp) = log_path {
                        if lp.exists() && ui.button("Open File").clicked() {
                            let _ = open::that(lp);
                        }
                    }
                    if ui.button("Refresh").clicked() {
                        app.refresh_logs();
                    }
                });
            });
        });

    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(p.bg_main)
                .inner_margin(egui::Margin::symmetric(16.0, 8.0)),
        )
        .show(ctx, |ui| {
            if app.log_lines.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new(
                            "No BepInEx/LogOutput.log found yet. Launch Ages of Conflict with BepInEx to generate logs.",
                        )
                        .color(p.text_muted),
                    );
                });
                return;
            }

            let q = app.log_search.trim().to_lowercase();
            let filtered: Vec<&String> = app
                .log_lines
                .iter()
                .filter(|line| {
                    let lower = line.to_ascii_lowercase();
                    let level_ok = match app.log_filter {
                        LogFilter::All => true,
                        LogFilter::WarningsAndErrors => {
                            lower.contains("[error")
                                || lower.contains("[fatal")
                                || lower.contains("[warning")
                                || lower.contains("exception")
                        }
                        LogFilter::ErrorsOnly => {
                            lower.contains("[error")
                                || lower.contains("[fatal")
                                || lower.contains("exception")
                        }
                    };
                    level_ok && (q.is_empty() || lower.contains(&q))
                })
                .collect();

            egui::Frame::none()
                .fill(p.bg_panel)
                .stroke(Stroke::new(p.stroke_width, p.border_subtle))
                .rounding(Rounding::same(p.rounding_card))
                .inner_margin(egui::Margin::same(10.0))
                .show(ui, |ui| {
                    if filtered.is_empty() {
                        ui.label(RichText::new("No matching log lines.").color(p.text_muted));
                        return;
                    }
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .stick_to_bottom(true)
                        .show_rows(ui, 16.0, filtered.len(), |ui, row_range| {
                            for line in &filtered[row_range] {
                                let lower = line.to_ascii_lowercase();
                                let col = if lower.contains("[error")
                                    || lower.contains("[fatal")
                                    || lower.contains("exception")
                                {
                                    p.accent_red
                                } else if lower.contains("[warning") {
                                    p.accent_amber
                                } else if lower.contains("[message") || lower.contains("[info") {
                                    p.text_primary
                                } else {
                                    p.text_muted
                                };
                                ui.label(RichText::new(*line).monospace().size(12.0).color(col));
                            }
                        });
                });
        });
}
