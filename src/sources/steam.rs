use crate::config::load_config;
use crate::model::{Game, GameSource, SourceKind};
use std::collections::HashSet;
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
    
    // Steam places libraryfolders.vdf inside the steamapps/ directory or in a config/ subdirectory,
    // not in the root Steam directory. We check these specific locations in order of likelihood.
    let vdf_candidates: Vec<PathBuf> = if is_steamapps {
        let parent = self.base_path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        vec![
            self.base_path.join("libraryfolders.vdf"),
            parent.join("config").join("libraryfolders.vdf"),
            parent.join("libraryfolders.vdf"),
        ]
    } else {
        vec![
            self.base_path.join("steamapps").join("libraryfolders.vdf"),
            self.base_path.join("config").join("libraryfolders.vdf"),
            self.base_path.join("libraryfolders.vdf"),
        ]
    };

    for vdf_file in vdf_candidates {
        if vdf_file.exists() {
            if let Ok(content) = fs::read_to_string(&vdf_file) {
                if let Some(path_vals) = self.extract_paths_from_vdf(&content) {
                    paths.extend(path_vals);
                    break; // Found a valid VDF file, stop checking candidates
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

/// Parses a binary VDF file (specifically `shortcuts.vdf`) to extract Non-Steam shortcuts.
/// 
/// **WHY Binary VDF?**
/// Unlike standard Steam games which use text-based `.acf` manifest files, Non-Steam shortcuts 
/// are stored in a binary VDF format (`shortcuts.vdf`). This format is more compact and faster 
/// for Steam to load when building the library UI, but it requires a byte-level parser rather 
/// than a simple text line-reader.
///
/// **WHY Recursive Skipping?**
/// Shortcut entries often contain nested structures (like a `tags` map). When parsing the top-level
/// list of shortcuts, encountering a nested `0x00` (Map) byte indicates the start of a sub-object.
/// We must recursively consume bytes until we hit the matching `0x08` (End of Map) for that sub-object,
/// otherwise the parser would mistakenly interpret the nested closing byte as the end of the parent 
/// shortcut entry, corrupting the parse state.
///
/// This implementation is panic-free and bounds-checked.
fn parse_binary_shortcuts_vdf(data: &[u8]) -> Vec<(String, u32)> {
    let mut results = Vec::new();
    let mut parser_cursor = 0;
    Self::parse_vdf_map(data, &mut parser_cursor, &mut results, None, None);
    
    results
}

/// Recursive helper to parse a VDF map and extract `appid` and `appname` pairs.
/// `current_appid` and `current_appname` track the context of the immediate parent map 
/// in case keys are spread across siblings? No, they should be in the same map.
/// Actually, standard VDF: Key-Value pairs are siblings in a map.
/// So we parse a map, collecting key-value pairs. If we find "appid" and "appname", we emit a result.
/// If we find a nested map (0x00), we recurse into it. If the nested map produces a result, 
/// it's because the nested map contained the pair.
/// 
/// Wait, Steam Shortcuts.vdf:
/// "Shortcuts" { 
///   "0" { "appid" "123", "appname" "Game" } 
/// }
/// 
/// So the "0" map contains the pair. 
/// We need to collect all KV pairs in a map, and if it has both, push it.

fn parse_vdf_map(
    data: &[u8],
    cursor: &mut usize,
    results: &mut Vec<(String, u32)>,
    _parent_key: Option<String>,
    _parent_val: Option<String>,
) {
    let mut local_map: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    
    loop {
        if *cursor >= data.len() {
            return;
        }
        
        let type_byte = data[*cursor];
        *cursor += 1;

        match type_byte {
            0x00 => {
                // Nested Map
                let key = match Self::read_null_terminated(data, cursor) {
                    Some(k) => k,
                    None => return,
                };
                
                // Parse the nested map.
                // We pass the local context? No, the nested map is a distinct entity.
                // If the nested map contains appid/appname, it should be added to results.
                Self::parse_vdf_map(data, cursor, results, Some(key.clone()), None);
                
                // After returning, check if the nested map added anything?
                // The recursion handles adding to `results`.
                // We don't add `key` to `local_map` because it's a structural container,
                // unless the structure is flat. In Steam VDF, the shortcut data 
                // is inside the indexed sub-maps.
            }
            0x01 => {
                // String Value
                let key = match Self::read_null_terminated(data, cursor) {
                    Some(k) => k,
                    None => return,
                };
                let val = match Self::read_null_terminated(data, cursor) {
                    Some(v) => v,
                    None => return,
                };
                
                local_map.insert(key, val);
            }
            0x02 => {
                // 32-bit Integer
                let key = match Self::read_null_terminated(data, cursor) {
                    Some(k) => k,
                    None => return,
                };
                if *cursor + 4 > data.len() {
                    return;
                }
                let bytes = [
                    data[*cursor],
                    data[*cursor + 1],
                    data[*cursor + 2],
                    data[*cursor + 3],
                ];
                *cursor += 4;
                let val = u32::from_le_bytes(bytes);
                local_map.insert(key, val.to_string());
            }
            0x03 | 0x04 | 0x06 => {
                // 4-byte scalar
                let _key = match Self::read_null_terminated(data, cursor) {
                    Some(k) => k,
                    None => return,
                };
                if *cursor + 4 > data.len() {
                    return;
                }
                *cursor += 4;
            }
            0x07 => {
                // 64-bit scalar
                let _key = match Self::read_null_terminated(data, cursor) {
                    Some(k) => k,
                    None => return,
                };
                if *cursor + 8 > data.len() {
                    return;
                }
                *cursor += 8;
            }
            0x08 => {
                // End of Map
                // Check if this map contains a valid shortcut
                if let Some(appname) = local_map.get("appname") {
                    if !appname.is_empty() {
                        if let Some(appid_str) = local_map.get("appid") {
                            if let Ok(appid) = appid_str.parse::<u32>() {
                                // Avoid adding duplicates if the same map is parsed multiple times?
                                // The structure is tree-like, so each leaf map is parsed once.
                                results.push((appname.clone(), appid));
                            }
                        }
                    }
                }
                return;
            }
            _ => {
                // Unknown type, stop parsing
                return;
            }
        }
    }
}

fn read_null_terminated(data: &[u8], cursor: &mut usize) -> Option<String> {
    if *cursor >= data.len() {
        return None;
    }
    let start = *cursor;
    while *cursor < data.len() && data[*cursor] != 0 {
        *cursor += 1;
    }
    if *cursor >= data.len() {
        return None; // No null terminator
    }
    let slice = &data[start..*cursor];
    let s = String::from_utf8_lossy(slice).to_string();
    *cursor += 1; // Skip null
    Some(s)
}

fn discover_shortcuts(&self, games: &mut Vec<Game>, seen_appids: &mut HashSet<String>) {
    // Resolve steam_root
    let steam_root = if self.base_path.file_name().and_then(|n| n.to_str()) == Some("steamapps") {
        self.base_path.parent().map(|p| p.to_path_buf()).unwrap_or_default()
    } else {
        self.base_path.clone()
    };

    let userdata_dir = steam_root.join("userdata");
    if !userdata_dir.exists() || !userdata_dir.is_dir() {
        return;
    }

    if let Ok(user_dirs) = fs::read_dir(&userdata_dir) {
        for user_dir in user_dirs.flatten() {
            let shortcuts_path = user_dir.path().join("config").join("shortcuts.vdf");
            
            if let Ok(data) = fs::read(&shortcuts_path) {
                let shortcuts = Self::parse_binary_shortcuts_vdf(&data);
                
                for (appname, appid) in shortcuts {
                    // Check exclusions
                    if Self::is_excluded_title(&appname) {
                        continue;
                    }

                    /*
                     * WHY 64-bit CGameID?
                     * Steam internally identifies games using a 64-bit `CGameID`.
                     * For standard Steam apps, the upper 32 bits are 0.
                     * For Non-Steam shortcuts, Steam sets the upper 32 bits to include a 
                     * "shortcut" flag. Specifically:
                     * - The `appid` is a 32-bit value.
                     * - To distinguish it from a real Steam app, we OR it with `0x8000_0000` 
                     *   (setting the 31st bit of the appid part) and shift it left by 32 bits 
                     *   to place it in the upper half of the 64-bit ID.
                     * - We then OR in `0x0200_0000` in the lower 32 bits. This is the 
                     *   "shortcut" type flag (`k_EResult_SteamShortcut` or similar internal flag)
                     *   that tells the Steam client to treat this ID as a non-Steam game shortcut 
                     *   rather than a downloadable app.
                     * - The resulting 64-bit integer is what `steam://rungameid/` expects for shortcuts.
                     */
                    let rungameid: u64 = (((appid | 0x8000_0000) as u64) << 32) | 0x0200_0000;
                    let id_str = rungameid.to_string();

                    // Deduplicate
                    if seen_appids.insert(id_str.clone()) {
                        games.push(Game {
                            id: id_str,
                            title: appname,
                            source: SourceKind::Steam,
                            launch_args: vec![
                                "xdg-open".to_string(),
                                format!("steam://rungameid/{}", rungameid)
                            ],
                        });
                    }
                }
            }
        }
    }
}

}

impl GameSource for SteamSource {
fn scan(&self) -> Vec<Game> {
let mut games = Vec::new();
let library_paths = self.get_library_paths();

    // Canonicalize library paths to handle symlinks correctly.
    let mut unique_lib_paths = HashSet::new();
    let mut canonicalized_paths = Vec::new();
    for lib_path in library_paths {
        let canonical = fs::canonicalize(&lib_path).unwrap_or_else(|_| lib_path.clone());
        if unique_lib_paths.insert(canonical.clone()) {
            canonicalized_paths.push(canonical);
        }
    }

    // Track seen AppIDs to ensure a game is only added once.
    let mut seen_appids = HashSet::new();

    for lib_path in canonicalized_paths {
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
                
                if file_name_str.starts_with("appmanifest_") && file_name_str.ends_with(".acf") {
                    let file_path = entry.path();
                    if let Ok(content) = fs::read_to_string(&file_path) {
                        if let Some((appid, title, state_flags, installdir)) = Self::parse_acf(&content) {
                            if state_flags & 4 != 0 {
                                if appid == "228980" {
                                    continue;
                                }
                                
                                if !seen_appids.insert(appid.clone()) {
                                    continue;
                                }

                                if Self::is_excluded_title(&title) {
                                    continue;
                                }

                                if let Some(installdir_val) = &installdir {
                                    if !installdir_val.is_empty() {
                                        let music_path = steamapps_dir.join("music").join(installdir_val);
                                        let common_path = steamapps_dir.join("common").join(installdir_val);
                                        
                                        if music_path.exists() && !common_path.exists() {
                                            continue;
                                        }
                                    }
                                }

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

    // Discover Non-Steam shortcuts
    self.discover_shortcuts(&mut games, &mut seen_appids);

    // Sort by title for consistent output
    games.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    
    games
   }

}

