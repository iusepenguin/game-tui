mod config;
mod launcher;
mod model;
mod sources;
mod ui;

use model::GameSource;
use sources::{HeroicSource, LutrisSource, SteamSource};
use std::env;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();

    // Check for --list flag for headless debugging
    if args.iter().any(|a| a == "--list") {
        return run_cli_list();
    }

    let config_path = Path::new("config.toml");
    let cfg = if config_path.exists() {
        config::load_config(config_path)
    } else {
        toml::map::Map::new()
    };

    // Read optional boolean exit_on_launch from cfg (default false)
    // Assuming cfg is a toml::map::Map<String, toml::Value>
    let exit_on_launch = cfg
        .get("exit_on_launch")
        .and_then(|v| v.as_str())
        .map(|s| s == "true")
        .unwrap_or(false);

    let steam = SteamSource::new(config_path);
    let lutris = LutrisSource::new(&cfg);
    let heroic = HeroicSource::new(&cfg);

    let mut all_games = Vec::new();
    
    // Collect from all sources
    all_games.extend(steam.scan());
    all_games.extend(lutris.scan());
    all_games.extend(heroic.scan());

    // Launch the interactive TUI
    if let Err(e) = ui::run(all_games, exit_on_launch) {
        eprintln!("TUI Error: {}", e);
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

/// Runs the application in CLI list mode for quick debugging.
fn run_cli_list() -> ExitCode {
    let config_path = Path::new("config.toml");
    let cfg = if config_path.exists() {
        config::load_config(config_path)
    } else {
        toml::map::Map::new()
    };

    let steam = SteamSource::new(config_path);
    let lutris = LutrisSource::new(&cfg);
    let heroic = HeroicSource::new(&cfg);

    let mut all_games = Vec::new();
    all_games.extend(steam.scan());
    all_games.extend(lutris.scan());
    all_games.extend(heroic.scan());

    println!("Total games found: {}", all_games.len());
    
    for (i, game) in all_games.iter().enumerate() {
        println!("{}: [{:?}] [{}] {}", i, game.source, game.id, game.title);
    }

    ExitCode::SUCCESS
}
