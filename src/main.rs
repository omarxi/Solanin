#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bepinex_cfg;
mod catalog;
mod github;
mod mod_manager;
mod models;
mod net;
mod paths;
mod profiles;
mod shortcut;
mod ui;
mod updater;

use app::ModLauncherApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    updater::cleanup_old_exe();
    shortcut::ensure_appimage_desktop_shortcut();

    let initial_deep_link = std::env::args()
        .skip(1)
        .find_map(|arg| profiles::parse_deep_link(&arg));

    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).ok();

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1020.0, 660.0])
        .with_min_inner_size([760.0, 480.0]);
    if let Some(icon_data) = icon {
        viewport = viewport.with_icon(icon_data);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Solanin",
        options,
        Box::new(move |cc| Ok(Box::new(ModLauncherApp::new(cc, initial_deep_link)))),
    )
}
