use std::fs;
use std::path::Path;
use toml::map::Map;
use toml::Value;

pub fn load_config(path: &Path) -> Map<String, Value> {
    let contents = fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("Failed to read config file {}: {err}", path.display()));

    let value: Value = toml::from_str(&contents)
        .unwrap_or_else(|err| panic!("Failed to parse config file {}: {err}", path.display()));

    match value {
        Value::Table(table) => table,
        other => panic!("Expected top-level TOML table in {}, got: {other:?}", path.display()),
    }
}
