use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub const STEAM_APP_ID: &str = "2186320";

pub const DEFAULT_CATALOG_URL: &str =
    "https://raw.githubusercontent.com/omarxi/solanin/main/catalog.json";

/// Where a plugin's files are placed when enabled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum InstallTarget {
    #[default]
    #[serde(rename = "bepinex_plugins", alias = "bep_in_ex_plugins")]
    BepInExPlugins,
    GameDir,
}

impl InstallTarget {
    pub fn label(&self) -> String {
        match self {
            InstallTarget::BepInExPlugins => "BepInEx/plugins".to_string(),
            InstallTarget::GameDir => "Game Folder".to_string(),
        }
    }
}

/// Changelog entry for a plugin version.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseNote {
    pub version: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub notes: String,
}

/// Selectable historical release for version rollback (populated for GitHub-linked mods).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModReleaseOption {
    pub version: String,
    #[serde(default)]
    pub date: String,
    pub download_url: String,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub prerelease: bool,
}

/// Remote plugin entry in `catalog.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub instructions: String,
    pub download_url: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub previews: Vec<String>,
    #[serde(default)]
    pub image_url: Option<String>,
    #[serde(default)]
    pub video_url: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub install_target: InstallTarget,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub changelog: Vec<ReleaseNote>,
    #[serde(default)]
    pub user_submitted: bool,
    #[serde(default)]
    pub virustotal_url: Option<String>,
    #[serde(default)]
    pub github_repo: Option<String>,
    #[serde(default)]
    pub github_asset_filter: Option<String>,
    /// Anonymous download/install count fetched from Supabase `mod_stats`.
    #[serde(default)]
    pub downloads: u64,
    /// Available release versions (newest first) for rollback on GitHub-linked mods.
    #[serde(default)]
    pub available_releases: Vec<ModReleaseOption>,
}

/// Root structure of `catalog.json`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModCatalog {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub announcement: Option<String>,
    #[serde(default)]
    pub supabase_url: Option<String>,
    #[serde(default)]
    pub supabase_anon_key: Option<String>,
    #[serde(default)]
    pub mods: Vec<ModEntry>,
}

/// Locally installed plugin record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledMod {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub instructions: String,
    #[serde(default)]
    pub install_target: InstallTarget,
    pub enabled: bool,
    pub staging_dir: PathBuf,
    /// Exact file paths currently deployed into the game folder while enabled.
    #[serde(default)]
    pub deployed_files: Vec<PathBuf>,
}

/// Saved playset/profile of plugins for quick switching & sharing (HOI4-style).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModProfile {
    pub name: String,
    /// Installed mod IDs explicitly added to this profile.
    /// For `"Default"`, all installed mods are always shown.
    #[serde(default)]
    pub mod_ids: Vec<String>,
    #[serde(default)]
    pub enabled_ids: Vec<String>,
}

/// Visual theme for the Solanin desktop launcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AppTheme {
    #[default]
    #[serde(alias = "pixel_aoc", alias = "parchment_pixel")]
    Original,
    DarkMidnight,
    White,
    WarmSand,
    NordicFrost,
    CrimsonWar,
    EmeraldForest,
    Amethyst,
}

impl AppTheme {
    pub const ALL: &'static [AppTheme] = &[
        AppTheme::Original,
        AppTheme::DarkMidnight,
        AppTheme::White,
        AppTheme::WarmSand,
        AppTheme::NordicFrost,
        AppTheme::CrimsonWar,
        AppTheme::EmeraldForest,
        AppTheme::Amethyst,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AppTheme::Original => "Original",
            AppTheme::DarkMidnight => "Dark Midnight",
            AppTheme::White => "White (Light)",
            AppTheme::WarmSand => "Warm Sand (Light)",
            AppTheme::NordicFrost => "Nordic Frost",
            AppTheme::CrimsonWar => "Crimson Command",
            AppTheme::EmeraldForest => "Emerald",
            AppTheme::Amethyst => "Amethyst",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            AppTheme::Original => "Modern dark slate with rounded cards & blue accents",
            AppTheme::DarkMidnight => "Pitch-black OLED obsidian with electric indigo accents",
            AppTheme::White => "Clean crisp daylight light mode with high-contrast slate text",
            AppTheme::WarmSand => "Soft warm cream light mode with amber terracotta accents",
            AppTheme::NordicFrost => "Calm arctic slate blue with frost cyan highlights",
            AppTheme::CrimsonWar => "Deep tactical charcoal with bold crimson command accents",
            AppTheme::EmeraldForest => "Deep pine slate with vibrant emerald green accents",
            AppTheme::Amethyst => "Deep twilight violet with bright amethyst highlights",
        }
    }
}

/// User-editable launcher settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherConfig {
    pub catalog_url: String,
    pub game_dir: Option<PathBuf>,
    #[serde(default)]
    pub theme: AppTheme,
    #[serde(default)]
    pub configs_warning_ack: bool,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            catalog_url: DEFAULT_CATALOG_URL.to_string(),
            game_dir: None,
            theme: AppTheme::Original,
            configs_warning_ack: false,
        }
    }
}

/// Persisted launcher state (`state.json`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppState {
    pub config: LauncherConfig,
    pub installed: BTreeMap<String, InstalledMod>,
    #[serde(default)]
    pub profiles: Vec<ModProfile>,
    #[serde(default)]
    pub active_profile: String,
}

impl AppState {
    /// Ensures at least one profile ("Default") exists and `active_profile` points to a valid profile.
    pub fn ensure_profiles_initialized(&mut self) {
        if self.profiles.is_empty() {
            let all_ids: Vec<String> = self.installed.keys().cloned().collect();
            let enabled_ids: Vec<String> = self
                .installed
                .values()
                .filter(|m| m.enabled)
                .map(|m| m.id.clone())
                .collect();
            self.profiles.push(ModProfile {
                name: "Default".to_string(),
                mod_ids: all_ids,
                enabled_ids,
            });
            self.active_profile = "Default".to_string();
        } else if !self.profiles.iter().any(|p| p.name == self.active_profile) {
            self.active_profile = self.profiles[0].name.clone();
        }

        // Backfill `mod_ids` from `enabled_ids` for older saved configs that predated playsets.
        for prof in &mut self.profiles {
            for eid in &prof.enabled_ids {
                if !prof.mod_ids.contains(eid) {
                    prof.mod_ids.push(eid.clone());
                }
            }
        }
    }

    pub fn is_default_profile_active(&self) -> bool {
        self.active_profile == "Default"
    }

    /// Returns the installed mod IDs that belong to the active profile.
    /// `"Default"` shows all installed mods; custom profiles show only mods added to that profile.
    pub fn active_profile_mod_ids(&self) -> Vec<String> {
        if self.is_default_profile_active() {
            return self.installed.keys().cloned().collect();
        }
        let Some(prof) = self
            .profiles
            .iter()
            .find(|p| p.name == self.active_profile)
        else {
            return self.installed.keys().cloned().collect();
        };
        let mut ids: Vec<String> = prof
            .mod_ids
            .iter()
            .filter(|id| self.installed.contains_key(*id))
            .cloned()
            .collect();
        ids.sort();
        ids.dedup();
        ids
    }

    /// Ensures `id` is listed in the active profile's `mod_ids`.
    pub fn add_mod_to_active_profile(&mut self, id: &str) {
        self.ensure_profiles_initialized();
        if let Some(prof) = self
            .profiles
            .iter_mut()
            .find(|p| p.name == self.active_profile)
        {
            if !prof.mod_ids.iter().any(|m| m == id) {
                prof.mod_ids.push(id.to_string());
            }
        }
    }

    /// Removes an uninstalled mod ID from every profile.
    pub fn remove_mod_from_all_profiles(&mut self, id: &str) {
        for prof in &mut self.profiles {
            prof.mod_ids.retain(|m| m != id);
            prof.enabled_ids.retain(|m| m != id);
        }
    }

    /// Syncs the currently enabled mod IDs back into the active profile snapshot.
    pub fn sync_active_profile_from_installed(&mut self) {
        self.ensure_profiles_initialized();
        let is_default = self.is_default_profile_active();
        let all_installed: Vec<String> = self.installed.keys().cloned().collect();
        if let Some(p) = self
            .profiles
            .iter_mut()
            .find(|p| p.name == self.active_profile)
        {
            if is_default {
                p.mod_ids = all_installed;
                p.enabled_ids = self
                    .installed
                    .values()
                    .filter(|m| m.enabled)
                    .map(|m| m.id.clone())
                    .collect();
            } else {
                let member_set: std::collections::HashSet<&str> =
                    p.mod_ids.iter().map(|s| s.as_str()).collect();
                p.enabled_ids = self
                    .installed
                    .values()
                    .filter(|m| m.enabled && member_set.contains(m.id.as_str()))
                    .map(|m| m.id.clone())
                    .collect();
            }
        }
    }
}
