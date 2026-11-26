use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::model::{AppConfig, LegacyAppConfigV1, PrismError, Profile, CURRENT_SCHEMA_VERSION};

const QUALIFIER: &str = "com";
const ORGANIZATION: &str = "Mellowray";
const APPLICATION: &str = "Mellowray";
const CONFIG_FILE_NAME: &str = "config.json";
const MAX_IMPORT_BYTES: usize = 512 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadNotice {
    Clean,
    CreatedDefault,
    MigratedFromLegacy { from_version: u32 },
    RecoveredFromBackup { error: String },
    ResetAfterCorruption { error: String },
}

#[derive(Clone, Debug)]
pub struct LoadResult {
    pub config: AppConfig,
    pub notice: LoadNotice,
    pub config_path: PathBuf,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportBundle {
    pub schema_version: u32,
    pub exported_by: String,
    pub profiles: Vec<Profile>,
}

/// Resolves the canonical AppData directory (`%APPDATA%\\Mellowray\\Mellowray\\config\\config.json`
/// for backward compatibility with existing user installs).
pub fn get_config_path() -> PathBuf {
    if let Some(proj_dirs) = ProjectDirs::from(QUALIFIER, ORGANIZATION, APPLICATION) {
        let config_dir = proj_dirs.config_dir();
        let _ = fs::create_dir_all(config_dir);
        config_dir.join(CONFIG_FILE_NAME)
    } else {
        PathBuf::from(CONFIG_FILE_NAME)
    }
}

pub fn get_logs_dir() -> PathBuf {
    if let Some(proj_dirs) = ProjectDirs::from(QUALIFIER, ORGANIZATION, APPLICATION) {
        let dir = proj_dirs.data_local_dir().join("logs");
        let _ = fs::create_dir_all(&dir);
        dir
    } else {
        PathBuf::from("logs")
    }
}

pub fn load_config() -> LoadResult {
    // Auto-migrate legacy PrismShield config → Mellowray on first run
    migrate_legacy_prismshield_config();
    load_config_from_path(&get_config_path())
}

pub fn load_config_from_path(path: &Path) -> LoadResult {
    let bak_path = path.with_extension("json.bak");

    if !path.exists() {
        let cfg = AppConfig::default();
        let _ = save_config_to_path(&cfg, path);
        return LoadResult {
            config: cfg,
            notice: LoadNotice::CreatedDefault,
            config_path: path.to_path_buf(),
        };
    }

    match fs::read_to_string(path) {
        Ok(content) => match parse_and_migrate(&content) {
            Ok((cfg, migrated_from)) => {
                if let Some(from_version) = migrated_from {
                    let _ = fs::copy(path, &bak_path);
                    let _ = save_config_to_path(&cfg, path);
                    LoadResult {
                        config: cfg,
                        notice: LoadNotice::MigratedFromLegacy { from_version },
                        config_path: path.to_path_buf(),
                    }
                } else {
                    LoadResult {
                        config: cfg,
                        notice: LoadNotice::Clean,
                        config_path: path.to_path_buf(),
                    }
                }
            }
            Err(primary_err) => {
                // Attempt recovery from last-known-good .bak
                if bak_path.exists() {
                    if let Ok(bak_content) = fs::read_to_string(&bak_path) {
                        if let Ok((bak_cfg, _)) = parse_and_migrate(&bak_content) {
                            let corrupt_path = path.with_extension("json.corrupt");
                            let _ = fs::copy(path, &corrupt_path);
                            let _ = save_config_to_path(&bak_cfg, path);
                            return LoadResult {
                                config: bak_cfg,
                                notice: LoadNotice::RecoveredFromBackup { error: primary_err },
                                config_path: path.to_path_buf(),
                            };
                        }
                    }
                }

                let corrupt_path = path.with_extension("json.corrupt");
                let _ = fs::copy(path, &corrupt_path);
                let cfg = AppConfig::default();
                let _ = save_config_to_path(&cfg, path);
                LoadResult {
                    config: cfg,
                    notice: LoadNotice::ResetAfterCorruption { error: primary_err },
                    config_path: path.to_path_buf(),
                }
            }
        },
        Err(read_err) => {
            let cfg = AppConfig::default();
            LoadResult {
                config: cfg,
                notice: LoadNotice::ResetAfterCorruption {
                    error: read_err.to_string(),
                },
                config_path: path.to_path_buf(),
            }
        }
    }
}

pub fn parse_and_migrate(json_str: &str) -> Result<(AppConfig, Option<u32>), String> {
    if json_str.len() > MAX_IMPORT_BYTES {
        return Err(format!(
            "Config exceeds maximum allowed size ({MAX_IMPORT_BYTES} bytes)"
        ));
    }

    let raw: serde_json::Value =
        serde_json::from_str(json_str).map_err(|e| format!("Invalid JSON: {e}"))?;

    let version = raw
        .get("schema_version")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32);

    match version {
        Some(v) if v >= CURRENT_SCHEMA_VERSION => {
            let cfg: AppConfig = serde_json::from_value(raw)
                .map_err(|e| format!("Schema v{v} parse failed: {e}"))?;
            Ok((cfg.sanitized(), None))
        }
        Some(v) => {
            // v1 or unknown earlier versioned structure
            let legacy: LegacyAppConfigV1 = serde_json::from_value(raw)
                .map_err(|e| format!("Legacy v{v} parse failed: {e}"))?;
            Ok((AppConfig::from(legacy), Some(v)))
        }
        None => {
            // Original v0 config without schema_version field; require a top-level AppConfig key
            // so unrelated objects (like a single Profile JSON) are not misidentified.
            if raw.get("profiles").is_none()
                && raw.get("master_enabled").is_none()
                && raw.get("active_profile_id").is_none()
            {
                return Err("JSON is not a Mellowray AppConfig".to_string());
            }
            let legacy: LegacyAppConfigV1 =
                serde_json::from_value(raw).map_err(|e| format!("Legacy v0 parse failed: {e}"))?;
            Ok((AppConfig::from(legacy), Some(0)))
        }
    }
}

pub fn save_config(config: &AppConfig) -> Result<(), PrismError> {
    save_config_to_path(config, &get_config_path())
}

/// Atomic write with `.bak` last-known-good snapshot, temp write, `sync_all`, and rename.
pub fn save_config_to_path(config: &AppConfig, target_path: &Path) -> Result<(), PrismError> {
    let parent = target_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    fs::create_dir_all(parent)
        .map_err(|e| PrismError::PersistenceError(format!("Failed to create dir: {e}")))?;

    let sanitized = config.clone().sanitized();
    let json_bytes = serde_json::to_vec_pretty(&sanitized)
        .map_err(|e| PrismError::PersistenceError(format!("Serialization error: {e}")))?;

    let tmp_path = target_path.with_extension("json.tmp");
    let bak_path = target_path.with_extension("json.bak");

    {
        let mut file = File::create(&tmp_path)
            .map_err(|e| PrismError::PersistenceError(format!("Failed to create tmp: {e}")))?;
        file.write_all(&json_bytes)
            .map_err(|e| PrismError::PersistenceError(format!("Failed to write tmp: {e}")))?;
        file.sync_all()
            .map_err(|e| PrismError::PersistenceError(format!("Failed to flush tmp: {e}")))?;
    }

    if target_path.exists() {
        let _ = fs::copy(target_path, &bak_path);
    }

    fs::rename(&tmp_path, target_path)
        .map_err(|e| PrismError::PersistenceError(format!("Atomic rename failed: {e}")))?;

    Ok(())
}

pub fn export_profiles_json(profiles: &[Profile]) -> Result<String, PrismError> {
    let bundle = ExportBundle {
        schema_version: CURRENT_SCHEMA_VERSION,
        exported_by: "Mellowray".to_string(),
        profiles: profiles.to_vec(),
    };
    serde_json::to_string_pretty(&bundle)
        .map_err(|e| PrismError::PersistenceError(format!("Export failed: {e}")))
}

pub fn import_profiles_json(json_str: &str) -> Result<Vec<Profile>, PrismError> {
    if json_str.len() > MAX_IMPORT_BYTES {
        return Err(PrismError::ValidationError(format!(
            "Import exceeds {MAX_IMPORT_BYTES} byte limit"
        )));
    }
    let trimmed = json_str.trim();
    if trimmed.is_empty() {
        return Err(PrismError::ValidationError(
            "Paste JSON before importing".to_string(),
        ));
    }

    // Support ExportBundle, full AppConfig JSON, or a single Profile JSON.
    if let Ok(bundle) = serde_json::from_str::<ExportBundle>(trimmed) {
        if bundle.profiles.is_empty() {
            return Err(PrismError::ValidationError(
                "Export bundle contains no profiles".to_string(),
            ));
        }
        return Ok(sanitize_imported_profiles(bundle.profiles));
    }

    if let Ok((cfg, _)) = parse_and_migrate(trimmed) {
        if !cfg.profiles.is_empty() {
            return Ok(sanitize_imported_profiles(cfg.profiles));
        }
    }

    if let Ok(single) = serde_json::from_str::<Profile>(trimmed) {
        return Ok(sanitize_imported_profiles(vec![single]));
    }

    Err(PrismError::ValidationError(
        "JSON is not a valid Mellowray profile or export bundle".to_string(),
    ))
}

fn sanitize_imported_profiles(profiles: Vec<Profile>) -> Vec<Profile> {
    profiles
        .into_iter()
        .map(|mut p| {
            if p.name.trim().is_empty() {
                p.name = "Imported Profile".to_string();
            }
            if p.id.trim().is_empty() {
                p.id = format!("imported_{}", p.name.to_lowercase().replace(' ', "_"));
            }
            for cfg in p.per_monitor.values_mut() {
                *cfg = cfg.clone().sanitized();
            }
            p
        })
        .collect()
}

/// One-shot idempotent migration: copies %APPDATA%\PrismShield config → %APPDATA%\Mellowray
/// if Mellowray config does not yet exist. Backs up old file before copying. Never overwrites
/// a valid existing Mellowray config with the legacy one.
pub fn migrate_legacy_prismshield_config() {
    let mellowray_path = get_config_path();
    // Only migrate if Mellowray has no config yet
    if mellowray_path.exists() {
        return;
    }

    // Locate legacy PrismShield config using ProjectDirs with old org/app names
    let legacy_path = {
        use directories::ProjectDirs;
        ProjectDirs::from("com", "PrismShield", "PrismShield")
            .map(|pd| pd.config_dir().join("config.json"))
    };

    let Some(legacy_path) = legacy_path else {
        return;
    };

    if !legacy_path.exists() {
        return;
    }

    // Read and validate legacy config
    let Ok(content) = fs::read_to_string(&legacy_path) else {
        return;
    };
    let Ok((cfg, _)) = parse_and_migrate(&content) else {
        return;
    };

    // Ensure Mellowray config dir exists
    if let Some(parent) = mellowray_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    // Write migrated config to Mellowray location
    if save_config_to_path(&cfg, &mellowray_path).is_ok() {
        // Write a marker so we don't re-migrate
        let backup = legacy_path.with_extension("json.migrated_to_mellowray");
        let _ = fs::copy(&legacy_path, &backup);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_legacy_v0_migration_preserves_settings() {
        let legacy_json = r#"{
            "master_enabled": true,
            "active_profile_id": "default",
            "profiles": [
                {
                    "id": "default",
                    "name": "Default Workspace",
                    "description": "Test",
                    "per_monitor": {
                        "DISP1": {
                            "enabled": true,
                            "preset_id": "paper_matte",
                            "intensity": 1.0,
                            "r_gain": 0.93,
                            "g_gain": 0.94,
                            "b_gain": 0.84,
                            "gamma": 0.95,
                            "brightness": 0.88,
                            "black_lift": 0.04,
                            "tint_hue": 50.0,
                            "tint_strength": 0.12,
                            "hardware_brightness": null
                        }
                    },
                    "hotkey": null
                }
            ],
            "link_all_monitors": true,
            "start_at_login": false,
            "start_minimized": false,
            "schedule": {
                "enabled": true,
                "day_profile_id": "default",
                "day_time_hour": 7,
                "night_profile_id": "default",
                "night_time_hour": 21
            },
            "excluded_apps": ["Figma.exe"],
            "app_auto_pause": true,
            "keep_alive_reapply": true
        }"#;

        let (migrated, from_ver) = parse_and_migrate(legacy_json).expect("migration failed");
        assert_eq!(from_ver, Some(0));
        assert_eq!(migrated.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(migrated.link_mode, crate::model::LinkMode::AllControls);
        assert_eq!(migrated.schedule.day_hour, 7);
        assert_eq!(migrated.schedule.night_hour, 21);
        assert_eq!(
            migrated.profiles[0].per_monitor["DISP1"].preset_id,
            "paper_matte"
        );
    }

    #[test]
    fn test_corrupt_json_recovers_from_backup() {
        let dir = std::env::temp_dir().join(format!(
            "mellowray_store_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("config.json");

        let mut cfg = AppConfig {
            active_profile_id: "coding_night".to_string(),
            ..Default::default()
        };
        save_config_to_path(&cfg, &path).unwrap();
        // Second save ensures .bak exists
        cfg.master_enabled = false;
        save_config_to_path(&cfg, &path).unwrap();

        // Corrupt the primary file
        fs::write(&path, "{ invalid json !!!").unwrap();

        let loaded = load_config_from_path(&path);
        assert!(matches!(
            loaded.notice,
            LoadNotice::RecoveredFromBackup { .. }
        ));
        assert_eq!(loaded.config.active_profile_id, "coding_night");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_import_validation_rejects_garbage_and_clamps_bounds() {
        assert!(import_profiles_json("").is_err());
        assert!(import_profiles_json("{not json").is_err());

        let hostile = r#"{
            "id": "p1",
            "name": "Clamped",
            "description": "",
            "per_monitor": {
                "M1": {
                    "enabled": true,
                    "preset_id": "custom",
                    "intensity": 999.0,
                    "r_gain": 0.01,
                    "g_gain": 5.0,
                    "b_gain": -2.0,
                    "gamma": 10.0,
                    "brightness": 0.01,
                    "black_lift": 0.99
                }
            }
        }"#;
        let imported = import_profiles_json(hostile).unwrap();
        let m1 = &imported[0].per_monitor["M1"];
        assert_eq!(m1.intensity, 1.0);
        assert_eq!(m1.r_gain, 0.35);
        assert_eq!(m1.g_gain, 1.0);
        assert_eq!(m1.b_gain, 0.25);
        assert_eq!(m1.gamma, 1.50);
        assert_eq!(m1.brightness, 0.35);
        assert_eq!(m1.black_lift, 0.12);
    }
}
