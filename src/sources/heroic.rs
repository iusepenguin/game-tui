use crate::model::{Game, GameSource, SourceKind};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub struct HeroicSource {
    config_dir: PathBuf,
}

impl HeroicSource {
    pub fn new(config: &toml::map::Map<String, toml::Value>) -> Self {
        let config_dir_str = config
            .get("heroic_config_dir")
            .and_then(|v| v.as_str())
            .unwrap_or("~/.config/heroic")
            .to_string();

        let config_dir = Self::expand_path(&config_dir_str);
        Self { config_dir }
    }

    fn expand_path(path_str: &str) -> PathBuf {
        if let Some(stripped) = path_str.strip_prefix("~/") {
            if let Some(home) = std::env::var_os("HOME") {
                return PathBuf::from(home).join(stripped);
            }
        }
        PathBuf::from(path_str)
    }

    fn get_last_path_component_or_fallback(path: Option<&str>, fallback: &str) -> String {
        if let Some(p) = path {
            if let Some(name) = Path::new(p).file_name() {
                return name.to_string_lossy().to_string();
            }
        }
        fallback.to_string()
    }

    fn lookup_title_in_library(
        library_path: &Path,
        app_name: &str,
        key_for_app_name: &str,
    ) -> Option<String> {
        let contents = fs::read_to_string(library_path).ok()?;
        let json: Value = serde_json::from_str(&contents).ok()?;
        
        let games = json.get("games")?.as_array()?;
        
        for game in games {
            let name_in_json = game.get(key_for_app_name)?.as_str()?;
            if name_in_json == app_name {
                if let Some(title) = game.get("title").and_then(|t| t.as_str()) {
                    return Some(title.to_string());
                }
            }
        }
        None
    }
}

impl GameSource for HeroicSource {
    fn scan(&self) -> Vec<Game> {
        let mut games = Vec::new();

        // 1. Epic (Legendary)
        let epic_installed_path = self.config_dir.join("legendaryConfig/legendary/installed.json");
        if epic_installed_path.exists() {
            if let Ok(contents) = fs::read_to_string(&epic_installed_path) {
                if let Ok(json) = serde_json::from_str::<Value>(&contents) {
                    if let Some(map) = json.as_object() {
                        for (app_name, details) in map {
                            let is_dlc = details
                                .get("is_dlc")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            if is_dlc {
                                continue;
                            }

                            let title = details
                                .get("title")
                                .and_then(|t| t.as_str())
                                .unwrap_or(app_name)
                                .to_string();

                            games.push(Game {
                                id: app_name.clone(),
                                title,
                                source: SourceKind::Heroic,
                                launch_args: vec![
                                    "heroic".to_string(),
                                    "--no-gui".to_string(),
                                    format!("heroic://launch/legendary/{}", app_name),
                                ],
                            });
                        }
                    }
                }
            }
        }

        // 2. GOG
        let gog_installed_path = self.config_dir.join("gog_store/installed.json");
        if gog_installed_path.exists() {
            if let Ok(contents) = fs::read_to_string(&gog_installed_path) {
                if let Ok(json) = serde_json::from_str::<Value>(&contents) {
                    if let Some(installed_array) = json.get("installed").and_then(|v| v.as_array()) {
                        let gog_library_path = self.config_dir.join("store_cache/gog_library.json");
                        for app in installed_array {
                            let app_name = app.get("appName").and_then(|v| v.as_str()).unwrap_or("");
                            if app_name.is_empty() {
                                continue;
                            }

                            let install_path = app
                                .get("install_path")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string());

                            let title = Self::lookup_title_in_library(
                                &gog_library_path,
                                app_name,
                                "app_name",
                            )
                            .unwrap_or_else(|| {
                                Self::get_last_path_component_or_fallback(
                                    install_path.as_deref(),
                                    app_name,
                                )
                            });

                            games.push(Game {
                                id: app_name.to_string(),
                                title,
                                source: SourceKind::Heroic,
                                launch_args: vec![
                                    "heroic".to_string(),
                                    "--no-gui".to_string(),
                                    format!("heroic://launch/gog/{}", app_name),
                                ],
                            });
                        }
                    }
                }
            }
        }

        // 3. Amazon (Nile)
        let nile_installed_path = self.config_dir.join("nile_config/nile/installed.json");
        if nile_installed_path.exists() {
            if let Ok(contents) = fs::read_to_string(&nile_installed_path) {
                if let Ok(json) = serde_json::from_str::<Value>(&contents) {
                    if let Some(array) = json.as_array() {
                        let nile_library_path = self.config_dir.join("store_cache/nile_library.json");
                        for app in array {
                            let app_id = app.get("id").and_then(|v| v.as_str()).unwrap_or("");
                            if app_id.is_empty() {
                                continue;
                            }

                            let path = app
                                .get("path")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string());

                            let title = Self::lookup_title_in_library(
                                &nile_library_path,
                                app_id,
                                "app_name",
                            )
                            .unwrap_or_else(|| {
                                Self::get_last_path_component_or_fallback(path.as_deref(), app_id)
                            });

                            games.push(Game {
                                id: app_id.to_string(),
                                title,
                                source: SourceKind::Heroic,
                                launch_args: vec![
                                    "heroic".to_string(),
                                    "--no-gui".to_string(),
                                    format!("heroic://launch/nile/{}", app_id),
                                ],
                            });
                        }
                    }
                }
            }
        }

        // 4. Sideload
        let sideload_path = self.config_dir.join("sideload_apps/library.json");
        if sideload_path.exists() {
            if let Ok(contents) = fs::read_to_string(&sideload_path) {
                if let Ok(json) = serde_json::from_str::<Value>(&contents) {
                    if let Some(games_array) = json.get("games").and_then(|v| v.as_array()) {
                        for app in games_array {
                            let app_name = app
                                .get("app_name")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            if app_name.is_empty() {
                                continue;
                            }

                            let title = app
                                .get("title")
                                .and_then(|v| v.as_str())
                                .unwrap_or(app_name)
                                .to_string();

                            games.push(Game {
                                id: app_name.to_string(),
                                title,
                                source: SourceKind::Heroic,
                                launch_args: vec![
                                    "heroic".to_string(),
                                    "--no-gui".to_string(),
                                    format!("heroic://launch/sideload/{}", app_name),
                                ],
                            });
                        }
                    }
                }
            }
        }

        games
    }
}
