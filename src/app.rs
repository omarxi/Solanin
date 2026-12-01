use crate::catalog::{fetch_catalog, load_cached_catalog, load_state, save_state};
use crate::mod_manager::{
    disable_mod, enable_mod, import_untracked_plugins, install_bepinex, install_mod,
    is_bepinex_installed, uninstall_mod,
};
use crate::models::{AppState, InstalledMod, ModCatalog, ModEntry};
use crate::net::download_bytes_limited;
use crate::paths::LauncherPaths;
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

pub enum WorkerMsg {
    CatalogFetched(Result<ModCatalog, String>),
    ModInstalled {
        id: String,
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
    let bytes = download_bytes_limited(url, MAX_IMAGE_DOWNLOAD_BYTES, Duration::from_secs(20), true)?;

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

pub struct ModLauncherApp {
    pub paths: LauncherPaths,
    pub state: AppState,
    pub catalog: ModCatalog,
    pub active_tab: Tab,
    pub browse_filter: BrowseFilter,
    pub browse_view: BrowseView,
    pub search_query: String,
    pub selected_catalog_id: Option<String>,
    pub status_message: String,
    pub busy: bool,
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
}

impl ModLauncherApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx
            .options_mut(|o| o.theme_preference = egui::ThemePreference::Dark);
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        ui::apply_theme(&cc.egui_ctx);

        let paths = LauncherPaths::resolve().expect("Failed to resolve launcher data directory");
        let state = load_state(&paths);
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
            search_query: String::new(),
            selected_catalog_id,
            status_message: "Ready".to_string(),
            busy: false,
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
        };

        let _ = import_untracked_plugins(&app.paths, &mut app.state, &app.catalog);
        let _ = save_state(&app.paths, &app.state);

        app.trigger_fetch_catalog(cc.egui_ctx.clone());
        app.trigger_check_app_update(false, cc.egui_ctx.clone());
        if let Some(ref game_dir) = app.state.config.game_dir.clone() {
            if !is_bepinex_installed(game_dir) {
                app.trigger_install_bepinex(game_dir.clone(), cc.egui_ctx.clone());
            }
        }
        app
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
        self.status_message = format!("Installing {} v{}...", entry.name, entry.version);
        let paths = self.paths.clone();
        let config = self.state.config.clone();
        let existing = self.state.installed.get(&entry.id).cloned();
        let tx = self.tx.clone();
        let id = entry.id.clone();

        std::thread::spawn(move || {
            let result = install_mod(&entry, &paths, &config, existing.as_ref());
            let _ = tx.send(WorkerMsg::ModInstalled { id, result });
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
        self.status_message = format!("Downloading Solanin {}...", info.version);
        let data_dir = self.paths.data_dir.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = apply_update_and_restart(&info, &data_dir);
            let _ = tx.send(WorkerMsg::AppUpdateFinished(result));
            ctx.request_repaint();
        });
    }

    pub fn trigger_install_bepinex(&mut self, game_dir: PathBuf, ctx: egui::Context) {
        if self.bepinex_installing {
            return;
        }
        self.bepinex_installing = true;
        self.status_message = "Installing BepInEx into game folder...".to_string();
        let tx = self.tx.clone();

        std::thread::spawn(move || {
            let result = install_bepinex(&game_dir);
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
                }
                WorkerMsg::CatalogFetched(Err(err)) => {
                    self.busy = false;
                    self.status_message = format!("Could not refresh list: {err}");
                }
                WorkerMsg::ModInstalled { id, result } => {
                    self.busy = false;
                    let is_batch = !self.pending_updates.is_empty();
                    match result {
                        Ok(installed) => {
                            let name = installed.name.clone();
                            let instr = installed.instructions.trim().to_string();
                            self.state.installed.insert(id, installed);
                            let _ = save_state(&self.paths, &self.state);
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
                    match result {
                        Ok(()) => {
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
                    self.update_confirm_open = false;
                    self.status_message = "Opened GitHub Releases in your browser".to_string();
                }
                WorkerMsg::AppUpdateFinished(Err(err)) => {
                    self.updating_app = false;
                    self.status_message = format!("Solanin update failed: {err}");
                }
            }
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
            Tab::Settings => ui::settings::draw(self, ctx),
        }

        ui::modals::draw(self, ctx);
    }
}
