use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct CfgEntry {
    pub section: String,
    pub key: String,
    pub value: String,
    pub description: Vec<String>,
    pub setting_type: Option<String>,
    pub default_value: Option<String>,
    pub acceptable_values: Vec<String>,
    pub value_range: Option<(f64, f64)>,
    /// Line index in the original file so saving preserves all formatting & comments.
    line_index: usize,
}

#[derive(Debug, Clone)]
pub struct BepInExConfigFile {
    pub path: PathBuf,
    pub file_name: String,
    raw_lines: Vec<String>,
    pub entries: Vec<CfgEntry>,
    pub dirty: bool,
}

impl BepInExConfigFile {
    pub fn load(path: &Path) -> Result<Self, String> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed to read '{}': {e}", path.display()))?;
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("config.cfg")
            .to_string();
        Ok(Self::parse(path.to_path_buf(), file_name, &content))
    }

    pub fn parse(path: PathBuf, file_name: String, content: &str) -> Self {
        let raw_lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
        let mut entries = Vec::new();
        let mut current_section = String::new();

        let mut pending_desc: Vec<String> = Vec::new();
        let mut pending_type: Option<String> = None;
        let mut pending_default: Option<String> = None;
        let mut pending_acceptable: Vec<String> = Vec::new();
        let mut pending_range: Option<(f64, f64)> = None;

        for (idx, line) in raw_lines.iter().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                pending_desc.clear();
                pending_type = None;
                pending_default = None;
                pending_acceptable.clear();
                pending_range = None;
                continue;
            }

            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                current_section = trimmed[1..trimmed.len() - 1].trim().to_string();
                pending_desc.clear();
                pending_type = None;
                pending_default = None;
                pending_acceptable.clear();
                pending_range = None;
                continue;
            }

            if let Some(comment) = trimmed.strip_prefix('#') {
                let c = comment.trim();
                if let Some(t) = c.strip_prefix("Setting type:") {
                    pending_type = Some(t.trim().to_string());
                } else if let Some(d) = c.strip_prefix("Default value:") {
                    pending_default = Some(d.trim().to_string());
                } else if let Some(av) = c.strip_prefix("Acceptable values:") {
                    pending_acceptable = av
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                } else if let Some(vr) = c.strip_prefix("Acceptable value range:") {
                    if let Some((from_s, to_s)) = vr.trim().strip_prefix("From ").and_then(|s| s.split_once(" to ")) {
                        if let (Ok(min_v), Ok(max_v)) = (from_s.trim().parse::<f64>(), to_s.trim().parse::<f64>()) {
                            pending_range = Some((min_v, max_v));
                        }
                    }
                } else if !c.starts_with('#') && !c.is_empty() {
                    pending_desc.push(c.to_string());
                } else if let Some(double_c) = c.strip_prefix('#') {
                    let clean = double_c.trim();
                    if !clean.is_empty() {
                        pending_desc.push(clean.to_string());
                    }
                }
                continue;
            }

            if let Some((k, v)) = trimmed.split_once('=') {
                let key = k.trim().to_string();
                let value = v.trim().to_string();
                if !key.is_empty() {
                    entries.push(CfgEntry {
                        section: current_section.clone(),
                        key,
                        value,
                        description: std::mem::take(&mut pending_desc),
                        setting_type: pending_type.take(),
                        default_value: pending_default.take(),
                        acceptable_values: std::mem::take(&mut pending_acceptable),
                        value_range: pending_range.take(),
                        line_index: idx,
                    });
                }
            }
        }

        Self {
            path,
            file_name,
            raw_lines,
            entries,
            dirty: false,
        }
    }

    pub fn render(&self) -> String {
        let mut lines = self.raw_lines.clone();
        for e in &self.entries {
            if let Some(slot) = lines.get_mut(e.line_index) {
                *slot = format!("{} = {}", e.key, e.value);
            }
        }
        let mut out = lines.join("\n");
        out.push('\n');
        out
    }

    pub fn save(&mut self) -> Result<(), String> {
        let rendered = self.render();
        std::fs::write(&self.path, rendered)
            .map_err(|e| format!("Failed to save '{}': {e}", self.path.display()))?;
        self.dirty = false;
        Ok(())
    }
}

/// Saved settings preset file for a specific BepInEx `.cfg` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigPreset {
    pub name: String,
    pub path: PathBuf,
}

/// Sanitizes a preset or config directory name so it is safe on Windows, Linux, and macOS.
pub fn sanitize_cfg_name(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    cleaned
        .trim_matches(|c: char| c == '.' || c.is_whitespace())
        .chars()
        .take(64)
        .collect()
}

/// Directory storing saved settings presets for a given config filename (e.g. `com.mod.cfg`).
pub fn presets_dir_for(data_dir: &Path, config_file_name: &str) -> PathBuf {
    let safe = sanitize_cfg_name(config_file_name);
    let folder = if safe.is_empty() {
        "default".to_string()
    } else {
        safe
    };
    data_dir.join("config_presets").join(folder)
}

/// Lists all saved `.cfg` presets for `config_file_name`, sorted alphabetically.
pub fn list_config_presets(data_dir: &Path, config_file_name: &str) -> Vec<ConfigPreset> {
    let dir = presets_dir_for(data_dir, config_file_name);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut presets: Vec<ConfigPreset> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("cfg"))
                    .unwrap_or(false)
        })
        .filter_map(|path| {
            let name = path.file_stem()?.to_str()?.to_string();
            Some(ConfigPreset { name, path })
        })
        .collect();
    presets.sort_by_key(|a| a.name.to_lowercase());
    presets
}

/// Saves `content` as a named preset for `config_file_name`.
pub fn save_config_preset(
    data_dir: &Path,
    config_file_name: &str,
    preset_name: &str,
    content: &str,
) -> Result<ConfigPreset, String> {
    let safe_name = sanitize_cfg_name(preset_name);
    if safe_name.is_empty() {
        return Err("Preset name cannot be empty".to_string());
    }
    let dir = presets_dir_for(data_dir, config_file_name);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Failed to create preset directory: {e}"))?;
    let path = dir.join(format!("{safe_name}.cfg"));
    std::fs::write(&path, content)
        .map_err(|e| format!("Failed to write preset '{}': {e}", path.display()))?;
    Ok(ConfigPreset {
        name: safe_name,
        path,
    })
}

/// Imports an external `.cfg` settings file as a saved preset for `config_file_name`.
/// Automatically deduplicates the preset name if one with the same file stem already exists.
pub fn import_config_preset(
    data_dir: &Path,
    config_file_name: &str,
    source_path: &Path,
) -> Result<ConfigPreset, String> {
    let content = std::fs::read_to_string(source_path)
        .map_err(|e| format!("Failed to read '{}': {e}", source_path.display()))?;
    let base_stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(sanitize_cfg_name)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Imported".to_string());

    let dir = presets_dir_for(data_dir, config_file_name);
    let mut candidate = base_stem.clone();
    let mut n = 2usize;
    while dir.join(format!("{candidate}.cfg")).exists() {
        candidate = format!("{base_stem} ({n})");
        n += 1;
    }

    save_config_preset(data_dir, config_file_name, &candidate, &content)
}

/// Copies a saved preset file over the active BepInEx `.cfg` file.
pub fn apply_config_preset(preset_path: &Path, target_config_path: &Path) -> Result<(), String> {
    let content = std::fs::read_to_string(preset_path)
        .map_err(|e| format!("Failed to read preset '{}': {e}", preset_path.display()))?;
    if let Some(parent) = target_config_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to prepare config directory: {e}"))?;
    }
    std::fs::write(target_config_path, content).map_err(|e| {
        format!(
            "Failed to apply preset to '{}': {e}",
            target_config_path.display()
        )
    })
}

/// Deletes a saved preset file from disk.
pub fn delete_config_preset(preset_path: &Path) -> Result<(), String> {
    std::fs::remove_file(preset_path)
        .map_err(|e| format!("Failed to delete preset '{}': {e}", preset_path.display()))
}

/// Imports an external `.cfg` file directly into `<game_dir>/BepInEx/config/`.
pub fn import_cfg_into_game_dir(game_dir: &Path, source_path: &Path) -> Result<PathBuf, String> {
    let content = std::fs::read_to_string(source_path)
        .map_err(|e| format!("Failed to read '{}': {e}", source_path.display()))?;
    let raw_name = source_path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "Invalid config filename".to_string())?;
    let mut safe_name = sanitize_cfg_name(raw_name);
    if safe_name.is_empty() {
        safe_name = "imported.cfg".to_string();
    }
    if !safe_name.to_ascii_lowercase().ends_with(".cfg") {
        safe_name.push_str(".cfg");
    }
    let cfg_dir = game_dir.join("BepInEx").join("config");
    std::fs::create_dir_all(&cfg_dir)
        .map_err(|e| format!("Failed to create BepInEx/config folder: {e}"))?;
    let dest = cfg_dir.join(safe_name);
    std::fs::write(&dest, content)
        .map_err(|e| format!("Failed to write '{}': {e}", dest.display()))?;
    Ok(dest)
}

/// Lists all `.cfg` files in `<game_dir>/BepInEx/config`, sorted alphabetically.
pub fn list_bepinex_configs(game_dir: &Path) -> Vec<PathBuf> {
    let cfg_dir = game_dir.join("BepInEx").join("config");
    let Ok(entries) = std::fs::read_dir(&cfg_dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("cfg"))
                    .unwrap_or(false)
        })
        .collect();
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_updates_bepinex_cfg_preserving_comments() {
        let sample = "\
## Settings file was created by plugin Test v1.0
[General]

## Enable cool mode
# Setting type: Boolean
# Default value: true
EnableCoolMode = true

## Speed multiplier
# Setting type: Single
# Default value: 1.5
# Acceptable value range: From 0.5 to 5.0
Speed = 1.5

## Theme
# Setting type: String
# Default value: Dark
# Acceptable values: Dark, Light, Classic
Theme = Dark
";
        let mut cfg = BepInExConfigFile::parse(PathBuf::from("test.cfg"), "test.cfg".to_string(), sample);
        assert_eq!(cfg.entries.len(), 3);
        assert_eq!(cfg.entries[0].setting_type.as_deref(), Some("Boolean"));
        assert_eq!(cfg.entries[0].default_value.as_deref(), Some("true"));
        assert_eq!(cfg.entries[1].value_range, Some((0.5, 5.0)));
        assert_eq!(
            cfg.entries[2].acceptable_values,
            vec!["Dark".to_string(), "Light".to_string(), "Classic".to_string()]
        );

        cfg.entries[0].value = "false".to_string();
        cfg.entries[2].value = "Classic".to_string();
        let out = cfg.render();
        assert!(out.contains("## Enable cool mode"));
        assert!(out.contains("EnableCoolMode = false"));
        assert!(out.contains("Theme = Classic"));
    }

    #[test]
    fn saves_imports_applies_and_deletes_config_presets() {
        let tmp = std::env::temp_dir().join(format!(
            "solanin_cfg_presets_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        let data_dir = tmp.join("data");
        let game_dir = tmp.join("game");

        let src = tmp.join("Hardcore.cfg");
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(&src, "[General]\nDifficulty = Hardcore\n").unwrap();

        let active_cfg = import_cfg_into_game_dir(&game_dir, &src).unwrap();
        assert!(active_cfg.ends_with("BepInEx/config/Hardcore.cfg"));

        let p1 = save_config_preset(&data_dir, "MyMod.cfg", "Normal", "[General]\nSpeed = 1\n")
            .unwrap();
        let p2 = import_config_preset(&data_dir, "MyMod.cfg", &src).unwrap();
        let p3 = import_config_preset(&data_dir, "MyMod.cfg", &src).unwrap();
        assert_eq!(p2.name, "Hardcore");
        assert_eq!(p3.name, "Hardcore (2)");

        let presets = list_config_presets(&data_dir, "MyMod.cfg");
        assert_eq!(presets.len(), 3);

        apply_config_preset(&p1.path, &active_cfg).unwrap();
        let applied = std::fs::read_to_string(&active_cfg).unwrap();
        assert!(applied.contains("Speed = 1"));

        delete_config_preset(&p3.path).unwrap();
        assert_eq!(list_config_presets(&data_dir, "MyMod.cfg").len(), 2);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
