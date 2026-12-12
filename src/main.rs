mod config;

use std::path::Path;
use crate::config::load_config;

fn main() {
    let config = load_config(Path::new("./config.toml"));
    println!("Loaded configuration:\n{:?}", toml::Value::Table(config));
}
