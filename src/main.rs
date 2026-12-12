mod config;
mod model;
mod sources;

use model::GameSource;
use sources::{HeroicSource, LutrisSource, SteamSource};
use std::path::Path;

fn main() {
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
    
    // Collect from all sources
    all_games.extend(steam.scan());
    all_games.extend(lutris.scan());
    all_games.extend(heroic.scan());

    println!("Total games found: {}", all_games.len());
    
    for game in &all_games {
        println!("[{:?}] [{}] {}", game.source, game.id, game.title);
    }
}
