mod config;
mod model;
mod sources;

use crate::model::GameSource;
use sources::steam::SteamSource;
use std::path::Path;

fn main() {
    // Default config path
    let config_path = Path::new(
        std::env::var("HOME")
            .unwrap_or_else(|_| String::from("."))
            .as_str(),
    )
    .join(".config/game-tui/config.toml");

    let source = SteamSource::new(&config_path);
    let games = source.scan();

    println!("Found {} Steam games", games.len());
    
    for game in &games {
        println!("[{}] {}", game.id, game.title);
    }
}
