use crate::config::load_config;
use crate::model::{Game, GameSource, SourceKind};
use std::fs;
use std::path::{Path, PathBuf};

pub struct SteamSource {
    base_path: PathBuf,
}

impl SteamSource {
    pub fn new(config_path: &Path) -> Self {
        let base_path = if config_path.exists() {
            let config = load_config(config_path);
            // Assuming config structure: [steam] path = "..."
            if let Some(steam_path) = config.get("steam").and_then(|v| v.get("path")).and_then(|v| v.as_str()) {
                let expanded = if steam_path.starts_with("~/") {
                    if let Some(home) = std::env::var_os("HOME") {
                        PathBuf::from(home).join(steam_path.trim_start_matches("~/"))
                    } else {
                        PathBuf::from(steam_path)
                    }
                } else {
                    PathBuf::from(steam_path)
                };
                expanded
            } else {
                // Default path if not in config
                PathBuf::from(
                    std::env::var("HOME").unwrap_or_else(|_| String::from(".")),
                )
                .join(".local/share/Steam/steamapps")
            }
        } else {
            // Default path if config file missing
            PathBuf::from(
                std::env::var("HOME").unwrap_or_else(|_| String::from(".")),
            )
            .join(".local/share/Steam/steamapps")
        };

        SteamSource { base_path }
    }

    fn get_library_paths(&self) -> Vec<PathBuf> {
        let mut paths = Vec::new();

        // Determine if base_path already points to steamapps
        let is_steamapps = self.base_path.file_name().and_then(|n| n.to_str()) == Some("steamapps");
        
        // Potential location for libraryfolders.vdf
        // If is_steamapps, vdf is likely in parent (Steam directory)
        // If not is_steamapps, vdf is likely in base_path itself
        let vdf_path = if is_steamapps {
            self.base_path.parent().map(|p| p.join("libraryfolders.vdf"))
        } else {
            Some(self.base_path.join("libraryfolders.vdf"))
        };

        if let Some(vdf_file) = vdf_path {
            if vdf_file.exists() {
                if let Ok(content) = fs::read_to_string(&vdf_file) {
                    if let Some(path_vals) = self.extract_paths_from_vdf(&content) {
                        paths.extend(path_vals);
                    }
                }
            }
        }

        // Fallback: if no valid paths found from VDF, use base_path if it looks like a steamapps dir
        if paths.is_empty() {
            if is_steamapps || self.base_path.exists() {
                paths.push(self.base_path.clone());
            }
        }

        paths
    }

    fn extract_paths_from_vdf(&self, content: &str) -> Option<Vec<PathBuf>> {
        let mut paths = Vec::new();
        
        // Simple line-based parser for "path" "value" inside libraryfolders.vdf
        for line in content.lines() {
            let trimmed = line.trim();
            
            // We specifically look for the key "path"
            if trimmed.starts_with("\"path\"") {
                // Extract value after "path"
                let parts: Vec<&str> = trimmed.splitn(2, "\"path\"").collect();
                if parts.len() == 2 {
                    let value_part = parts[1].trim();
                    // Remove leading quote
                    let value = value_part.strip_prefix('"').unwrap_or(value_part);
                    // Remove trailing quote
                    let value = value.strip_suffix('"').unwrap_or(value);
                    if !value.is_empty() {
                        paths.push(PathBuf::from(value));
                    }
                }
            }
        }
        
        if paths.is_empty() {
            None
        } else {
            Some(paths)
        }
    }

    fn parse_acf(content: &str) -> Option<(String, String, u64, Option<String>)> {
        let mut appid = None;
        let mut name = None;
        let mut state_flags = 0;
        let mut installdir = None;

        for line in content.lines() {
            let trimmed = line.trim();
            
            if trimmed.starts_with("\"appid\"") {
                let val = Self::extract_vdf_value(trimmed, "appid");
                if let Some(v) = val {
                    appid = Some(v);
                }
            } else if trimmed.starts_with("\"name\"") {
                let val = Self::extract_vdf_value(trimmed, "name");
                if let Some(v) = val {
                    name = Some(v);
                }
            } else if trimmed.starts_with("\"StateFlags\"") {
                let val = Self::extract_vdf_value(trimmed, "StateFlags");
                if let Some(v) = val {
                    if let Ok(flags) = v.parse::<u64>() {
                        state_flags = flags;
                    }
                }
            } else if trimmed.starts_with("\"installdir\"") {
                let val = Self::extract_vdf_value(trimmed, "installdir");
                if let Some(v) = val {
                    installdir = Some(v);
                }
            }
        }

        if let (Some(id), Some(n)) = (appid, name) {
            Some((id, n, state_flags, installdir))
        } else {
            None
        }
    }

    fn extract_vdf_value(line: &str, key: &str) -> Option<String> {
        let pattern = format!("\"{}\"", key);
        if !line.contains(&pattern) {
            return None;
        }
        
        let parts: Vec<&str> = line.splitn(2, &pattern).collect();
        if parts.len() != 2 {
            return None;
        }
        
        let val_part = parts[1].trim();
        let val = val_part.strip_prefix('"').unwrap_or(val_part);
        let val = val.strip_suffix('"').unwrap_or(val);
        
        Some(val.to_string())
    }

    fn is_excluded_title(title: &str) -> bool {
        let lower_title = title.to_lowercase();
        
        // Existing exclusions
        if lower_title.contains("proton") || 
           lower_title.contains("steam linux runtime") || 
           lower_title.contains("steamvr") {
            return true;
        }

        // New exclusions
        if lower_title.contains("soundtrack") {
            return true;
        }

        // Check for "ost" as a whole word
        // Split by non-alphanumeric characters
        let words: Vec<&str> = lower_title.split(|c: char| !c.is_alphanumeric()).collect();
        if words.iter().any(|w| *w == "ost") {
            return true;
        }

        false
    }
}

impl GameSource for SteamSource {
    fn scan(&self) -> Vec<Game> {
        let mut games = Vec::new();
        let library_paths = self.get_library_paths();

        for lib_path in library_paths {
            // lib_path from libraryfolders.vdf is usually the Steam root or library root.
            // The spec says: "Scan appmanifest_*.acf files in each library's steamapps/ directory."
            // If lib_path ends in "Steam", we need to append "steamapps".
            // If lib_path ends in "steamapps", we use it directly.
            
            let steamapps_dir = if lib_path.ends_with("steamapps") {
                lib_path
            } else {
                lib_path.join("steamapps")
            };

            if !steamapps_dir.exists() {
                continue;
            }

            if let Ok(entries) = fs::read_dir(&steamapps_dir) {
                for entry in entries.flatten() {
                    let file_name = entry.file_name();
                    let file_name_str = file_name.to_string_lossy();
                    
                    // Check if file starts with "appmanifest_" and ends with ".acf"
                    if file_name_str.starts_with("appmanifest_") && file_name_str.ends_with(".acf") {
                        let file_path = entry.path();
                        if let Ok(content) = fs::read_to_string(&file_path) {
                            if let Some((appid, title, state_flags, installdir)) = Self::parse_acf(&content) {
                                // Check installed bit (bit 4, value 4)
                                if state_flags & 4 != 0 {
                                    // Exclude non-game entries
                                    if appid == "228980" {
                                        continue;
                                    }
                                    
                                    // Check title exclusions
                                    if Self::is_excluded_title(&title) {
                                        continue;
                                    }

                                    // Check soundtrack filtering based on installdir
                                    if let Some(installdir_val) = &installdir {
                                        if !installdir_val.is_empty() {
                                            // <library_path>/steamapps/music/<installdir>
                                            let music_path = steamapps_dir.join("music").join(installdir_val);
                                            // <library_path>/steamapps/common/<installdir>
                                            let common_path = steamapps_dir.join("common").join(installdir_val);
                                            
                                            if music_path.exists() && !common_path.exists() {
                                                continue;
                                            }
                                        }
                                    }

                                    // Use xdg-open with the Steam URI scheme to delegate launching to the desktop environment.
                                    // This avoids IPC issues with a running Steam client and aligns with standard Linux URI handling.
                                    games.push(Game {
                                        id: appid.clone(),
                                        title: title.clone(),
                                        source: SourceKind::Steam,
                                        launch_args: vec![
                                            "xdg-open".to_string(),
                                            format!("steam://rungameid/{}", appid)
                                        ],
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }

        // Sort by title for consistent output
        games.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        
        games
    }
}
