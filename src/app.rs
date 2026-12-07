use crate::bepinex_cfg::{
    apply_config_preset, delete_config_preset, import_cfg_into_game_dir, import_config_preset,
    list_bepinex_configs, list_config_presets, save_config_preset, BepInExConfigFile, ConfigPreset,
};
use crate::catalog::{
    fetch_catalog, load_cached_catalog, load_state, report_mod_download, save_state,
};
use crate::github::normalize_github_repo;
use crate::mod_manager::{
    apply_profile, disable_mod, enable_mod, import_untracked_plugins, install_bepinex_with_progress,
    install_mod_with_progress, is_bepinex_installed, uninstall_mod,
};
use crate::models::{
    AppState, AppTheme, InstallTarget, InstalledMod, ModCatalog, ModEntry, ModProfile,
};
use crate::net::download_bytes_limited;
use crate::paths::LauncherPaths;
use crate::profiles::SharedModpack;
use crate::ui;
use crate::updater::{
    apply_update_and_restart, check_for_update, take_post_update_notes, AppUpdateInfo,
};
use eframe::egui;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const IMAGE_WORKER_COUNT: usize = 4;
const MAX_IMAGE_DOWNLOAD_BYTES: usize = 15 * 1024 * 1024;
const MAX_IMAGE_DIMENSION: u32 = 1280;
const MAX_CACHED_TEXTURES: usize = 140;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Browse,
    Installed,
    Configs,
    Logs,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowseFilter {
    All,
    Official,
    Community,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowseView {
    List,
    Grid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowseSort {
    Featured,
    RecentlyUpdated,
    MostPopular,
    NameAZ,
}

impl BrowseSort {
    pub fn label(self) -> &'static str {
        match self {
            BrowseSort::Featured => "Featured",
            BrowseSort::RecentlyUpdated => "Recently Updated",
            BrowseSort::MostPopular => "Most Popular",
            BrowseSort::NameAZ => "Name (A–Z)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFilter {
    All,
    WarningsAndErrors,
    ErrorsOnly,
}

#[derive(Debug, Clone)]
pub struct DownloadProgress {
    pub label: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub bytes_per_sec: f64,
}

pub enum WorkerMsg {
    CatalogFetched(Result<ModCatalog, String>),
    ModInstalled {
        id: String,
        was_already_installed: bool,
        result: Result<InstalledMod, String>,
    },
    ImageLoaded {
        url: String,
        result: Result<Vec<(egui::ColorImage, Duration)>, String>,
    },
    BepInExInstalled(Result<(), String>),
    AppUpdateChecked {
        manual: bool,
        result: Result<Option<AppUpdateInfo>, String>,
    },
    AppUpdateFinished(Result<(), String>),
    DownloadProgress(DownloadProgress),
}

pub struct PreviewMedia {
    pub frames: Vec<(egui::TextureHandle, Duration)>,
    pub total_duration: Duration,
    pub start: Instant,
}

/// Fixed-size thread pool for image fetching & decoding so scrolling doesn't spawn unbounded threads.
struct ImageLoaderPool {
    queue: Arc<(Mutex<VecDeque<String>>, Condvar)>,
}

impl ImageLoaderPool {
    fn new(tx: Sender<WorkerMsg>, ctx: egui::Context) -> Self {
        let queue = Arc::new((Mutex::new(VecDeque::<String>::new()), Condvar::new()));
        for _ in 0..IMAGE_WORKER_COUNT {
            let q = Arc::clone(&queue);
            let tx = tx.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || loop {
                let url = {
                    let (lock, cvar) = &*q;
                    let mut guard = match lock.lock() {
                        Ok(g) => g,
                        Err(_) => return,
                    };
                    while guard.is_empty() {
                        guard = match cvar.wait(guard) {
                            Ok(g) => g,
                            Err(_) => return,
                        };
                    }
                    guard.pop_front()
                };
                let Some(url) = url else {
                    continue;
                };
                let result = fetch_and_decode_image(&url);
                if tx.send(WorkerMsg::ImageLoaded { url, result }).is_err() {
                    return;
                }
                ctx.request_repaint();
            });
        }
        Self { queue }
    }

    fn enqueue(&self, url: String) {
        let (lock, cvar) = &*self.queue;
        if let Ok(mut guard) = lock.lock() {
            guard.push_back(url);
            cvar.notify_one();
        }
    }
}

fn downscale_if_needed(img: image::DynamicImage) -> image::DynamicImage {
    if img.width() > MAX_IMAGE_DIMENSION || img.height() > MAX_IMAGE_DIMENSION {
        img.thumbnail(MAX_IMAGE_DIMENSION, MAX_IMAGE_DIMENSION)
    } else {
        img
    }
}

fn fetch_and_decode_image(url: &str) -> Result<Vec<(egui::ColorImage, Duration)>, String> {
    let bytes =
        download_bytes_limited(url, MAX_IMAGE_DOWNLOAD_BYTES, Duration::from_secs(20), true)?;

    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        use image::AnimationDecoder;
        let decoder =
            image::codecs::gif::GifDecoder::new(Cursor::new(&bytes)).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for frame in decoder.into_frames().flatten() {
            let (num, den) = frame.delay().numer_denom_ms();
            let ms = num.checked_div(den).map(|v| v.max(20)).unwrap_or(100);
            let rgba = frame.into_buffer();
            let dyn_img = downscale_if_needed(image::DynamicImage::ImageRgba8(rgba)).to_rgba8();
            let size = [dyn_img.width() as usize, dyn_img.height() as usize];
            let color_img = egui::ColorImage::from_rgba_unmultiplied(
                size,
                dyn_img.as_flat_samples().as_slice(),
            );
            out.push((color_img, Duration::from_millis(ms as u64)));
        }
        if out.is_empty() {
            return Err("Empty GIF".to_string());
        }
        Ok(out)
    } else {
        let img = downscale_if_needed(image::load_from_memory(&bytes).map_err(|e| e.to_string())?);
        let rgba = img.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let color_img =
            egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_flat_samples().as_slice());
        Ok(vec![(color_img, Duration::ZERO)])
    }
}

pub fn make_local_mod_entry(path: &std::path::Path) -> ModEntry {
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
    ModEntry {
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
        downloads: 0,
        available_releases: Vec::new(),
    }
}

pub struct ModLauncherApp {
    pub paths: LauncherPaths,
    pub state: AppState,
    pub catalog: ModCatalog,
    pub active_tab: Tab,
    pub browse_filter: BrowseFilter,
    pub browse_view: BrowseView,
    pub browse_sort: BrowseSort,
    pub selected_tag: Option<String>,
    pub search_query: String,
    pub selected_catalog_id: Option<String>,
    pub selected_release_version: HashMap<String, String>,
    pub status_message: String,
    pub busy: bool,
    pub download_progress: Option<DownloadProgress>,
    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,
    image_pool: ImageLoaderPool,
    pub catalog_url_input: String,
    pub game_dir_input: String,
    pub preview_textures: HashMap<String, Option<PreviewMedia>>,
    pub texture_order: VecDeque<String>,
    pub loading_images: HashSet<String>,
    pub bepinex_installing: bool,
    pub logo_texture: Option<egui::TextureHandle>,
    pub install_popup: Option<(String, String)>,
    pub available_update: Option<AppUpdateInfo>,
    pub checking_update: bool,
    pub updating_app: bool,
    pub update_confirm_open: bool,
    pub post_update_notes: Option<(String, String)>,
    pub warning_mod: Option<ModEntry>,
    pub confirm_uninstall: Option<(String, String)>,
    pub switch_library_for: Option<(String, String)>,
    pub switch_library_search: String,
    pub announcement_dismissed: bool,
    pub pending_updates: VecDeque<ModEntry>,
    pub confirm_update_all: Option<Vec<ModEntry>>,
    // Deep link handling
    pub pending_deep_link: Option<String>,
    pub deep_link_install: Option<ModEntry>,
    // Profile modals
    pub create_profile_open: bool,
    pub new_profile_name: String,
    pub new_profile_selected_mods: HashSet<String>,
    pub add_mods_profile_open: bool,
    pub add_mods_profile_search: String,
    pub add_mods_profile_selected: HashSet<String>,
    pub share_code_modal: Option<(String, String)>,
    pub import_code_open: bool,
    pub import_code_input: String,
    pub import_code_preview: Option<SharedModpack>,
    pub import_code_error: Option<String>,
    // BepInEx Config Editor
    pub config_files: Vec<PathBuf>,
    pub active_config: Option<BepInExConfigFile>,
    pub config_search: String,
    pub config_presets: Vec<ConfigPreset>,
    pub active_preset_name: Option<String>,
    pub new_preset_name: String,
    // BepInEx Log Viewer
    pub log_lines: Vec<String>,
    pub log_filter: LogFilter,
    pub log_search: String,
    pub log_auto_refresh: bool,
    pub last_log_refresh: Instant,
}

impl ModLauncherApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_deep_link: Option<String>) -> Self {
        let paths = LauncherPaths::resolve().expect("Failed to resolve launcher data directory");
        let state = load_state(&paths);
        ui::theme::apply_theme(&cc.egui_ctx, state.config.theme);
        let catalog = load_cached_catalog(&paths).unwrap_or_default();
        let (tx, rx) = mpsc::channel();
        let image_pool = ImageLoaderPool::new(tx.clone(), cc.egui_ctx.clone());

        let catalog_url_input = state.config.catalog_url.clone();
        let game_dir_input = state
            .config
            .game_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();

        let selected_catalog_id = catalog.mods.first().map(|m| m.id.clone());

        let logo_texture = image::load_from_memory(include_bytes!("../assets/icon.png"))
            .ok()
            .map(|img| {
                let rgba = img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_img = egui::ColorImage::from_rgba_unmultiplied(
                    size,
                    rgba.as_flat_samples().as_slice(),
                );
                cc.egui_ctx
                    .load_texture("solanin_logo", color_img, egui::TextureOptions::LINEAR)
            });

        let post_update_notes = take_post_update_notes(&paths.data_dir);

        let mut app = Self {
            paths,
            state,
            catalog,
            active_tab: Tab::Browse,
            browse_filter: BrowseFilter::All,
            browse_view: BrowseView::List,
            browse_sort: BrowseSort::Featured,
            selected_tag: None,
            search_query: String::new(),
            selected_catalog_id,
            selected_release_version: HashMap::new(),
            status_message: "Ready".to_string(),
            busy: false,
            download_progress: None,
            tx,
            rx,
            image_pool,
            catalog_url_input,
            game_dir_input,
            preview_textures: HashMap::new(),
            texture_order: VecDeque::new(),
            loading_images: HashSet::new(),
            bepinex_installing: false,
            logo_texture,
            install_popup: None,
            available_update: None,
            checking_update: false,
            updating_app: false,
            update_confirm_open: false,
            post_update_notes,
            warning_mod: None,
            confirm_uninstall: None,
            switch_library_for: None,
            switch_library_search: String::new(),
            announcement_dismissed: false,
            pending_updates: VecDeque::new(),
            confirm_update_all: None,
            pending_deep_link: initial_deep_link,
            deep_link_install: None,
            create_profile_open: false,
            new_profile_name: String::new(),
            new_profile_selected_mods: HashSet::new(),
            add_mods_profile_open: false,
            add_mods_profile_search: String::new(),
            add_mods_profile_selected: HashSet::new(),
            share_code_modal: None,
            import_code_open: false,
            import_code_input: String::new(),
            import_code_preview: None,
            import_code_error: None,
            config_files: Vec::new(),
            active_config: None,
            config_search: String::new(),
            config_presets: Vec::new(),
            active_preset_name: None,
            new_preset_name: String::new(),
            log_lines: Vec::new(),
            log_filter: LogFilter::All,
            log_search: String::new(),
            log_auto_refresh: false,
            last_log_refresh: Instant::now() - Duration::from_secs(10),
        };

        let _ = import_untracked_plugins(&app.paths, &mut app.state, &app.catalog);
        app.state.sync_active_profile_from_installed();
        let _ = save_state(&app.paths, &app.state);

        app.refresh_config_list();
        app.refresh_logs();
        app.try_resolve_deep_link();

        app.trigger_fetch_catalog(cc.egui_ctx.clone());
        app.trigger_check_app_update(false, cc.egui_ctx.clone());
        if let Some(ref game_dir) = app.state.config.game_dir.clone() {
            if !is_bepinex_installed(game_dir) {
                app.trigger_install_bepinex(game_dir.clone(), cc.egui_ctx.clone());
            }
        }
        app
    }

    pub fn palette(&self) -> ui::theme::ThemePalette {
        ui::theme::palette(self.state.config.theme)
    }

    pub fn set_theme(&mut self, theme: AppTheme, ctx: &egui::Context) {
        if self.state.config.theme == theme {
            return;
        }
        self.state.config.theme = theme;
        ui::theme::apply_theme(ctx, theme);
        let _ = save_state(&self.paths, &self.state);
        self.status_message = format!("Switched theme to {}", theme.label());
    }

    pub fn try_resolve_deep_link(&mut self) {
        let Some(ref target_id) = self.pending_deep_link.clone() else {
            return;
        };
        let found = self
            .catalog
            .mods
            .iter()
            .find(|m| m.id.eq_ignore_ascii_case(target_id))
            .cloned();
        if let Some(m) = found {
            self.pending_deep_link = None;
            self.active_tab = Tab::Browse;
            self.browse_view = BrowseView::List;
            self.browse_filter = BrowseFilter::All;
            self.search_query.clear();
            self.selected_tag = None;
            self.selected_catalog_id = Some(m.id.clone());

            let already_installed = self.state.installed.contains_key(&m.id);
            if !already_installed {
                let needs_warn = m.user_submitted
                    || m.github_repo
                        .as_deref()
                        .and_then(normalize_github_repo)
                        .is_some();
                if needs_warn {
                    self.warning_mod = Some(m);
                } else {
                    self.deep_link_install = Some(m);
                }
            } else {
                self.status_message = format!("Opened {} (already installed)", m.name);
            }
        }
    }

    pub fn refresh_config_list(&mut self) {
        self.config_files = self
            .state
            .config
            .game_dir
            .as_deref()
            .map(list_bepinex_configs)
            .unwrap_or_default();
        if self.active_config.is_none() {
            if let Some(first) = self.config_files.first().cloned() {
                self.load_config_file(&first);
            }
        } else {
            self.refresh_active_config_presets();
        }
    }

    pub fn refresh_active_config_presets(&mut self) {
        if let Some(ref cfg) = self.active_config {
            self.config_presets = list_config_presets(&self.paths.data_dir, &cfg.file_name);
            if let Some(ref active) = self.active_preset_name {
                if !self.config_presets.iter().any(|p| &p.name == active) {
                    self.active_preset_name = None;
                }
            }
        } else {
            self.config_presets.clear();
            self.active_preset_name = None;
        }
    }

    pub fn load_config_file(&mut self, path: &std::path::Path) {
        match BepInExConfigFile::load(path) {
            Ok(cfg) => {
                let changed_file = self
                    .active_config
                    .as_ref()
                    .map(|c| c.path != cfg.path)
                    .unwrap_or(true);
                self.active_config = Some(cfg);
                if changed_file {
                    self.active_preset_name = None;
                    self.new_preset_name.clear();
                }
                self.refresh_active_config_presets();
            }
            Err(e) => self.status_message = e,
        }
    }

    pub fn import_cfg_files_to_bepinex(&mut self, sources: Vec<PathBuf>) {
        let Some(game_dir) = self.state.config.game_dir.clone() else {
            self.status_message =
                "Set your Ages of Conflict game folder in Settings first".to_string();
            return;
        };
        let mut imported_paths = Vec::new();
        let mut errors = Vec::new();
        for src in sources {
            match import_cfg_into_game_dir(&game_dir, &src) {
                Ok(dest) => imported_paths.push(dest),
                Err(e) => errors.push(e),
            }
        }
        self.refresh_config_list();
        if let Some(first) = imported_paths.first().cloned() {
            self.load_config_file(&first);
        }
        if !imported_paths.is_empty() && errors.is_empty() {
            self.status_message = format!(
                "Imported {} config file(s) into BepInEx/config",
                imported_paths.len()
            );
        } else if !errors.is_empty() {
            self.status_message = format!("Config import error: {}", errors.join("; "));
        }
    }

    pub fn save_current_config_as_preset(&mut self, name: String) {
        let Some(ref cfg) = self.active_config else {
            return;
        };
        let file_name = cfg.file_name.clone();
        let rendered = cfg.render();
        match save_config_preset(&self.paths.data_dir, &file_name, &name, &rendered) {
            Ok(preset) => {
                self.active_preset_name = Some(preset.name.clone());
                self.new_preset_name.clear();
                self.refresh_active_config_presets();
                self.status_message = format!("Saved preset '{}' for {}", preset.name, file_name);
            }
            Err(e) => self.status_message = e,
        }
    }

    pub fn import_preset_for_active_config(&mut self, source: PathBuf) {
        let Some(ref cfg) = self.active_config else {
            return;
        };
        let file_name = cfg.file_name.clone();
        let target_path = cfg.path.clone();

        // Snapshot existing config as "Original" if this mod has no saved presets yet
        if self.config_presets.is_empty() {
            let current_content = cfg.render();
            let _ = save_config_preset(
                &self.paths.data_dir,
                &file_name,
                "Original",
                &current_content,
            );
        }

        match import_config_preset(&self.paths.data_dir, &file_name, &source) {
            Ok(preset) => {
                if let Err(e) = apply_config_preset(&preset.path, &target_path) {
                    self.status_message = e;
                    self.refresh_active_config_presets();
                    return;
                }
                self.load_config_file(&target_path);
                self.active_preset_name = Some(preset.name.clone());
                self.status_message =
                    format!("Imported & applied '{}' for {}", preset.name, file_name);
            }
            Err(e) => self.status_message = e,
        }
    }

    pub fn apply_preset_to_active_config(&mut self, preset: &ConfigPreset) {
        let Some(ref cfg) = self.active_config else {
            return;
        };
        let file_name = cfg.file_name.clone();
        let target_path = cfg.path.clone();
        match apply_config_preset(&preset.path, &target_path) {
            Ok(()) => {
                self.load_config_file(&target_path);
                self.active_preset_name = Some(preset.name.clone());
                self.status_message = format!("Loaded preset '{}' for {}", preset.name, file_name);
            }
            Err(e) => self.status_message = e,
        }
    }

    pub fn delete_preset_for_active_config(&mut self, preset: &ConfigPreset) {
        match delete_config_preset(&preset.path) {
            Ok(()) => {
                if self.active_preset_name.as_deref() == Some(preset.name.as_str()) {
                    self.active_preset_name = None;
                }
                self.refresh_active_config_presets();
                self.status_message = format!("Deleted preset '{}'", preset.name);
            }
            Err(e) => self.status_message = e,
        }
    }

    pub fn export_active_config_to(&mut self, dest: PathBuf) {
        let Some(ref cfg) = self.active_config else {
            return;
        };
        match std::fs::write(&dest, cfg.render()) {
            Ok(()) => {
                self.status_message = format!("Exported config to {}", dest.display());
            }
            Err(e) => {
                self.status_message = format!("Failed to export config: {e}");
            }
        }
    }

    pub fn refresh_logs(&mut self) {
        self.last_log_refresh = Instant::now();
        let Some(ref game_dir) = self.state.config.game_dir else {
            self.log_lines.clear();
            return;
        };
        let log_path = game_dir.join("BepInEx").join("LogOutput.log");
        match std::fs::read_to_string(&log_path) {
            Ok(content) => {
                // Keep last 2000 lines for snappy rendering.
                let lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
                let start = lines.len().saturating_sub(2000);
                self.log_lines = lines[start..].to_vec();
            }
            Err(_) => {
                self.log_lines.clear();
            }
        }
    }

    pub fn build_support_bundle(&self) -> String {
        let mut out = String::new();
        out.push_str("=== Solanin Support Bundle ===\n");
        out.push_str(&format!("Solanin Version: v{}\n", env!("CARGO_PKG_VERSION")));
        out.push_str(&format!(
            "OS: {} ({})\n",
            std::env::consts::OS,
            std::env::consts::ARCH
        ));
        let bep_ok = self
            .state
            .config
            .game_dir
            .as_deref()
            .map(is_bepinex_installed)
            .unwrap_or(false);
        out.push_str(&format!(
            "BepInEx Installed: {}\n",
            if bep_ok { "Yes" } else { "No" }
        ));
        out.push_str(&format!("Active Profile: {}\n\n", self.state.active_profile));

        out.push_str("Enabled Plugins:\n");
        let mut enabled_any = false;
        for m in self.state.installed.values().filter(|m| m.enabled) {
            enabled_any = true;
            out.push_str(&format!("- {} v{} ({})\n", m.name, m.version, m.id));
        }
        if !enabled_any {
            out.push_str("- (none)\n");
        }

        let diag_lines: Vec<&String> = self
            .log_lines
            .iter()
            .filter(|l| {
                let lower = l.to_ascii_lowercase();
                lower.contains("[error")
                    || lower.contains("[fatal")
                    || lower.contains("[warning")
                    || lower.contains("exception")
            })
            .collect();
        out.push_str("\nRecent Warnings & Errors (BepInEx/LogOutput.log):\n");
        if diag_lines.is_empty() {
            out.push_str("(no warnings or errors found in LogOutput.log)\n");
        } else {
            let start = diag_lines.len().saturating_sub(45);
            for line in &diag_lines[start..] {
                out.push_str(line);
                out.push('\n');
            }
        }
        out
    }

    pub fn switch_profile(&mut self, profile_name: &str) {
        self.state.sync_active_profile_from_installed();
        match apply_profile(&mut self.state, profile_name) {
            Ok(msg) => {
                let _ = save_state(&self.paths, &self.state);
                self.status_message = msg;
            }
            Err(err) => {
                self.status_message = format!("Profile switch failed: {err}");
            }
        }
    }

    pub fn create_profile(&mut self, name: String, selected_mod_ids: Vec<String>) {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        self.state.sync_active_profile_from_installed();
        if self
            .state
            .profiles
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(&trimmed))
        {
            self.status_message = format!("Profile '{trimmed}' already exists");
            return;
        }
        self.state.profiles.push(ModProfile {
            name: trimmed.clone(),
            mod_ids: selected_mod_ids.clone(),
            enabled_ids: selected_mod_ids,
        });
        match apply_profile(&mut self.state, &trimmed) {
            Ok(_) => {
                let _ = save_state(&self.paths, &self.state);
                self.status_message = format!("Created profile '{trimmed}'");
            }
            Err(err) => {
                self.state.active_profile = trimmed;
                let _ = save_state(&self.paths, &self.state);
                self.status_message = format!("Created profile (sync warning: {err})");
            }
        }
    }

    pub fn add_mods_to_active_profile(&mut self, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        let cfg = self.state.config.clone();
        let mut added = 0usize;
        for id in ids {
            self.state.add_mod_to_active_profile(&id);
            if let Some(inst) = self.state.installed.get_mut(&id) {
                if !inst.enabled {
                    if let Err(err) = enable_mod(inst, &cfg) {
                        self.status_message = format!("Error enabling {}: {err}", inst.name);
                        continue;
                    }
                }
                added += 1;
            }
        }
        self.state.sync_active_profile_from_installed();
        let _ = save_state(&self.paths, &self.state);
        self.status_message = format!(
            "Added {added} plugin(s) to profile '{}'",
            self.state.active_profile
        );
    }

    pub fn remove_mod_from_active_profile(&mut self, id: &str) {
        if self.state.is_default_profile_active() {
            return;
        }
        if let Some(prof) = self
            .state
            .profiles
            .iter_mut()
            .find(|p| p.name == self.state.active_profile)
        {
            prof.mod_ids.retain(|m| m != id);
            prof.enabled_ids.retain(|m| m != id);
        }
        let mut mod_name = id.to_string();
        if let Some(inst) = self.state.installed.get_mut(id) {
            mod_name = inst.name.clone();
            if inst.enabled {
                if let Err(err) = disable_mod(inst) {
                    self.status_message = format!("Failed to disable {mod_name}: {err}");
                    return;
                }
            }
        }
        self.state.sync_active_profile_from_installed();
        let _ = save_state(&self.paths, &self.state);
        self.status_message = format!(
            "Removed {mod_name} from profile '{}'",
            self.state.active_profile
        );
    }

    pub fn delete_active_profile(&mut self) {
        if self.state.profiles.len() <= 1 || self.state.active_profile == "Default" {
            return;
        }
        let removed = self.state.active_profile.clone();
        self.state.profiles.retain(|p| p.name != removed);
        let fallback = self
            .state
            .profiles
            .first()
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Default".to_string());
        let _ = apply_profile(&mut self.state, &fallback);
        let _ = save_state(&self.paths, &self.state);
        self.status_message = format!("Deleted profile '{removed}'");
    }

    pub fn apply_imported_modpack(&mut self, pack: SharedModpack, ctx: egui::Context) {
        self.state.sync_active_profile_from_installed();
        let mut unique_name = pack.name.clone();
        let mut idx = 2usize;
        while self
            .state
            .profiles
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(&unique_name))
        {
            unique_name = format!("{} ({idx})", pack.name);
            idx += 1;
        }

        self.state.profiles.push(ModProfile {
            name: unique_name.clone(),
            mod_ids: pack.mods.clone(),
            enabled_ids: pack.mods.clone(),
        });
        let _ = apply_profile(&mut self.state, &unique_name);
        let _ = save_state(&self.paths, &self.state);

        let missing: Vec<ModEntry> = pack
            .mods
            .iter()
            .filter(|id| !self.state.installed.contains_key(*id))
            .filter_map(|id| self.catalog.mods.iter().find(|m| &m.id == id).cloned())
            .collect();

        if missing.is_empty() {
            self.status_message = format!("Imported profile '{unique_name}'");
        } else {
            self.status_message = format!(
                "Imported profile '{unique_name}' — installing {} missing mod(s)...",
                missing.len()
            );
            self.trigger_update_all(missing, ctx);
        }
    }

    pub fn trigger_fetch_catalog(&mut self, ctx: egui::Context) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.status_message = "Refreshing plugin list...".to_string();
        let url = self.state.config.catalog_url.clone();
        let paths = self.paths.clone();
        let tx = self.tx.clone();

        std::thread::spawn(move || {
            let res = fetch_catalog(&url, &paths);
            let _ = tx.send(WorkerMsg::CatalogFetched(res));
            ctx.request_repaint();
        });
    }

    pub fn trigger_install_mod(&mut self, entry: ModEntry, ctx: egui::Context) {
        if self.busy {
            return;
        }
        self.busy = true;
        let label = format!("Downloading {} v{}", entry.name, entry.version);
        self.status_message = format!("{label}...");
        self.download_progress = Some(DownloadProgress {
            label: label.clone(),
            downloaded: 0,
            total: None,
            bytes_per_sec: 0.0,
        });

        let paths = self.paths.clone();
        let config = self.state.config.clone();
        let existing = self.state.installed.get(&entry.id).cloned();
        let was_already_installed = existing.is_some();
        let tx = self.tx.clone();
        let id = entry.id.clone();

        std::thread::spawn(move || {
            let progress_tx = tx.clone();
            let progress_ctx = ctx.clone();
            let progress_label = label;
            let result = install_mod_with_progress(
                &entry,
                &paths,
                &config,
                existing.as_ref(),
                move |downloaded, total, bytes_per_sec| {
                    let _ = progress_tx.send(WorkerMsg::DownloadProgress(DownloadProgress {
                        label: progress_label.clone(),
                        downloaded,
                        total,
                        bytes_per_sec,
                    }));
                    progress_ctx.request_repaint();
                },
            );
            let _ = tx.send(WorkerMsg::ModInstalled {
                id,
                was_already_installed,
                result,
            });
            ctx.request_repaint();
        });
    }

    pub fn trigger_update_all(&mut self, updates: Vec<ModEntry>, ctx: egui::Context) {
        if self.busy || updates.is_empty() {
            return;
        }
        self.pending_updates.clear();
        for up in updates {
            self.pending_updates.push_back(up);
        }
        if let Some(first) = self.pending_updates.pop_front() {
            self.trigger_install_mod(first, ctx);
        }
    }

    pub fn trigger_install_local_files(&mut self, paths: Vec<PathBuf>, ctx: egui::Context) {
        let valid: Vec<ModEntry> = paths
            .into_iter()
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("dll") || e.eq_ignore_ascii_case("zip"))
                        .unwrap_or(false)
            })
            .map(|p| make_local_mod_entry(&p))
            .collect();

        if valid.is_empty() {
            self.status_message = "Drop a .dll or .zip plugin file to install".to_string();
            return;
        }
        self.active_tab = Tab::Installed;
        if self.busy {
            for entry in valid {
                self.pending_updates.push_back(entry);
            }
            self.status_message = "Queued dropped plugin(s) for install".to_string();
        } else {
            self.trigger_update_all(valid, ctx);
        }
    }

    pub fn trigger_check_app_update(&mut self, manual: bool, ctx: egui::Context) {
        if self.checking_update {
            return;
        }
        self.checking_update = true;
        if manual {
            self.status_message = "Checking for Solanin updates...".to_string();
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = check_for_update();
            let _ = tx.send(WorkerMsg::AppUpdateChecked { manual, result });
            ctx.request_repaint();
        });
    }

    pub fn trigger_apply_app_update(&mut self, info: AppUpdateInfo, ctx: egui::Context) {
        if self.updating_app {
            return;
        }
        self.updating_app = true;
        let label = format!("Downloading Solanin {}", info.version);
        self.status_message = format!("{label}...");
        self.download_progress = Some(DownloadProgress {
            label: label.clone(),
            downloaded: 0,
            total: None,
            bytes_per_sec: 0.0,
        });
        let data_dir = self.paths.data_dir.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let progress_tx = tx.clone();
            let progress_ctx = ctx.clone();
            let result = apply_update_and_restart(
                &info,
                &data_dir,
                move |downloaded, total, bytes_per_sec| {
                    let _ = progress_tx.send(WorkerMsg::DownloadProgress(DownloadProgress {
                        label: label.clone(),
                        downloaded,
                        total,
                        bytes_per_sec,
                    }));
                    progress_ctx.request_repaint();
                },
            );
            let _ = tx.send(WorkerMsg::AppUpdateFinished(result));
            ctx.request_repaint();
        });
    }

    pub fn trigger_install_bepinex(&mut self, game_dir: PathBuf, ctx: egui::Context) {
        if self.bepinex_installing {
            return;
        }
        self.bepinex_installing = true;
        let label = "Downloading BepInEx 5".to_string();
        self.status_message = "Installing BepInEx into game folder...".to_string();
        self.download_progress = Some(DownloadProgress {
            label: label.clone(),
            downloaded: 0,
            total: None,
            bytes_per_sec: 0.0,
        });
        let tx = self.tx.clone();

        std::thread::spawn(move || {
            let progress_tx = tx.clone();
            let progress_ctx = ctx.clone();
            let result =
                install_bepinex_with_progress(&game_dir, move |downloaded, total, bytes_per_sec| {
                    let _ = progress_tx.send(WorkerMsg::DownloadProgress(DownloadProgress {
                        label: label.clone(),
                        downloaded,
                        total,
                        bytes_per_sec,
                    }));
                    progress_ctx.request_repaint();
                });
            let _ = tx.send(WorkerMsg::BepInExInstalled(result));
            ctx.request_repaint();
        });
    }

    pub fn current_texture<'a>(
        &'a self,
        url: &str,
        ctx: &egui::Context,
    ) -> Option<&'a egui::TextureHandle> {
        let media = self.preview_textures.get(url)?.as_ref()?;
        if media.frames.is_empty() {
            return None;
        }
        if media.frames.len() == 1 || media.total_duration.is_zero() {
            return Some(&media.frames[0].0);
        }
        let elapsed_ms =
            (media.start.elapsed().as_millis() % media.total_duration.as_millis()) as u64;
        let mut acc = 0u64;
        let mut chosen = &media.frames[0].0;
        let mut next_delay = media.frames[0].1;
        for (t, d) in &media.frames {
            acc += d.as_millis() as u64;
            if elapsed_ms < acc {
                chosen = t;
                next_delay = *d;
                break;
            }
        }
        ctx.request_repaint_after(next_delay);
        Some(chosen)
    }

    pub fn trigger_fetch_image(&mut self, url: String) {
        if self.loading_images.contains(&url) || self.preview_textures.contains_key(&url) {
            return;
        }
        self.loading_images.insert(url.clone());
        self.image_pool.enqueue(url);
    }

    pub fn toggle_mod_enabled(&mut self, id: &str) {
        let Some(installed) = self.state.installed.get_mut(id) else {
            return;
        };
        let res = if installed.enabled {
            disable_mod(installed).map(|_| "Disabled")
        } else {
            enable_mod(installed, &self.state.config).map(|_| "Enabled")
        };

        match res {
            Ok(action) => {
                let name = installed.name.clone();
                let now_enabled = installed.enabled;
                if now_enabled {
                    self.state.add_mod_to_active_profile(id);
                }
                self.state.sync_active_profile_from_installed();
                let _ = save_state(&self.paths, &self.state);
                self.status_message = format!("{action} {name}");
            }
            Err(err) => {
                self.status_message = format!("Error: {err}");
            }
        }
    }

    pub fn handle_uninstall(&mut self, id: &str) {
        if let Some(mut installed) = self.state.installed.remove(id) {
            match uninstall_mod(&mut installed) {
                Ok(()) => {
                    self.state.remove_mod_from_all_profiles(id);
                    self.state.sync_active_profile_from_installed();
                    let _ = save_state(&self.paths, &self.state);
                    self.status_message = format!("Uninstalled {}", installed.name);
                }
                Err(err) => {
                    self.state.installed.insert(id.to_string(), installed);
                    self.status_message = format!("Uninstall failed: {err}");
                }
            }
        }
    }

    fn poll_worker(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                WorkerMsg::DownloadProgress(prog) => {
                    self.download_progress = Some(prog);
                }
                WorkerMsg::CatalogFetched(Ok(cat)) => {
                    self.busy = false;
                    let count = cat.mods.len();
                    if self.catalog.announcement != cat.announcement {
                        self.announcement_dismissed = false;
                    }
                    self.catalog = cat;
                    let imported =
                        import_untracked_plugins(&self.paths, &mut self.state, &self.catalog);
                    if imported > 0 {
                        self.state.sync_active_profile_from_installed();
                        let _ = save_state(&self.paths, &self.state);
                        self.status_message = format!(
                            "{count} plugins loaded · imported {imported} existing plugin(s)"
                        );
                    } else {
                        self.status_message = format!("{count} plugins loaded");
                    }
                    if self.selected_catalog_id.is_none() {
                        self.selected_catalog_id = self.catalog.mods.first().map(|m| m.id.clone());
                    }
                    self.try_resolve_deep_link();
                }
                WorkerMsg::CatalogFetched(Err(err)) => {
                    self.busy = false;
                    self.status_message = format!("Could not refresh list: {err}");
                }
                WorkerMsg::ModInstalled {
                    id,
                    was_already_installed,
                    result,
                } => {
                    self.busy = false;
                    self.download_progress = None;
                    let is_batch = !self.pending_updates.is_empty();
                    match result {
                        Ok(installed) => {
                            let name = installed.name.clone();
                            let instr = installed.instructions.trim().to_string();
                            self.state.installed.insert(id.clone(), installed);
                            self.state.add_mod_to_active_profile(&id);
                            self.state.sync_active_profile_from_installed();
                            let _ = save_state(&self.paths, &self.state);
                            if !was_already_installed {
                                report_mod_download(&self.catalog, &id);
                                if let Some(m) = self.catalog.mods.iter_mut().find(|m| m.id == id)
                                {
                                    m.downloads = m.downloads.saturating_add(1);
                                }
                            }
                            self.status_message = format!("Installed {name}");
                            if !is_batch && !instr.is_empty() {
                                self.install_popup = Some((name, instr));
                            }
                        }
                        Err(err) => {
                            self.status_message = format!("Install failed: {err}");
                        }
                    }
                    if let Some(next) = self.pending_updates.pop_front() {
                        self.trigger_install_mod(next, ctx.clone());
                    }
                }
                WorkerMsg::ImageLoaded { url, result } => {
                    self.loading_images.remove(&url);
                    let media = result.ok().map(|raw_frames| {
                        let mut total = Duration::ZERO;
                        let frames = raw_frames
                            .into_iter()
                            .enumerate()
                            .map(|(idx, (img, delay))| {
                                total += delay;
                                let name = format!("{url}#{idx}");
                                let tex =
                                    ctx.load_texture(name, img, egui::TextureOptions::LINEAR);
                                (tex, delay)
                            })
                            .collect();
                        PreviewMedia {
                            frames,
                            total_duration: total,
                            start: Instant::now(),
                        }
                    });
                    if self.preview_textures.len() >= MAX_CACHED_TEXTURES {
                        if let Some(oldest) = self.texture_order.pop_front() {
                            self.preview_textures.remove(&oldest);
                        }
                    }
                    self.texture_order.push_back(url.clone());
                    self.preview_textures.insert(url, media);
                }
                WorkerMsg::BepInExInstalled(result) => {
                    self.bepinex_installing = false;
                    self.download_progress = None;
                    match result {
                        Ok(()) => {
                            self.refresh_config_list();
                            #[cfg(target_os = "macos")]
                            {
                                self.status_message = "BepInEx installed! Launch with Solanin's Play button, or set Steam Launch Options to: \"./run_bepinex.sh\" %command%".to_string();
                            }
                            #[cfg(not(target_os = "macos"))]
                            {
                                self.status_message = "BepInEx installed and ready".to_string();
                            }
                        }
                        Err(err) => {
                            self.status_message = format!("BepInEx install failed: {err}");
                        }
                    }
                }
                WorkerMsg::AppUpdateChecked { manual, result } => {
                    self.checking_update = false;
                    match result {
                        Ok(Some(info)) => {
                            if manual {
                                self.status_message =
                                    format!("Update {} is available!", info.version);
                                self.update_confirm_open = true;
                            }
                            self.available_update = Some(info);
                        }
                        Ok(None) => {
                            self.available_update = None;
                            if manual {
                                self.status_message = format!(
                                    "You're up to date (Solanin v{})",
                                    env!("CARGO_PKG_VERSION")
                                );
                            }
                        }
                        Err(err) => {
                            if manual {
                                self.status_message = format!("Update check failed: {err}");
                            }
                        }
                    }
                }
                WorkerMsg::AppUpdateFinished(Ok(())) => {
                    self.updating_app = false;
                    self.download_progress = None;
                    self.update_confirm_open = false;
                    self.status_message = "Opened GitHub Releases in your browser".to_string();
                }
                WorkerMsg::AppUpdateFinished(Err(err)) => {
                    self.updating_app = false;
                    self.download_progress = None;
                    self.status_message = format!("Solanin update failed: {err}");
                }
            }
        }
    }

    fn handle_drag_and_drop(&mut self, ctx: &egui::Context) {
        let p = self.palette();
        let hovered = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovered {
            let rect = ctx.screen_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drop_overlay"),
            ));
            painter.rect_filled(rect, 0.0, egui::Color32::from_black_alpha(185));
            painter.rect_stroke(
                rect.shrink(18.0),
                egui::Rounding::same(p.rounding_modal),
                egui::Stroke::new(2.0_f32, p.accent_primary),
            );
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Drop .dll or .zip plugin file(s) to install",
                egui::FontId::proportional(20.0),
                egui::Color32::WHITE,
            );
        }

        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            self.trigger_install_local_files(dropped, ctx.clone());
        }
    }
}

impl eframe::App for ModLauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker(ctx);
        ui::draw_top_bar(self, ctx);
        ui::draw_status_bar(self, ctx);

        match self.active_tab {
            Tab::Browse => ui::browse::draw(self, ctx),
            Tab::Installed => ui::installed::draw(self, ctx),
            Tab::Configs => ui::configs::draw(self, ctx),
            Tab::Logs => ui::logs::draw(self, ctx),
            Tab::Settings => ui::settings::draw(self, ctx),
        }

        ui::modals::draw(self, ctx);
        self.handle_drag_and_drop(ctx);
    }
}
