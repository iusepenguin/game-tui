mod config;
mod launcher;
mod model;
mod sources;

use model::GameSource;
use sources::{HeroicSource, LutrisSource, SteamSource};
use std::env;
use std::path::Path;

fn main() {
    let args: Vec<String> = env::args().collect();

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

    if args.len() > 1 {
        let index_str = &args[1];
        let index: usize = match index_str.parse::<usize>() {
            Ok(i) => i,
            Err(_) => {
                eprintln!("Invalid index: {}", index_str);
                return;
            }
        };

        if index >= all_games.len() {
            eprintln!("Index out of bounds: {}", index);
            return;
        }

        let game = &all_games[index];
        
        let command_str = if game.launch_args.is_empty() {
            "empty".to_string()
        } else {
            game.launch_args[0].clone()
        };

        println!("Launching: {} ({})", game.title, command_str);

        match launcher::launch_game(game) {
            Ok(()) => {
                println!("Launch initiated successfully.");
            }
            Err(e) => {
                eprintln!("Error: {}", e);
            }
        }
    } else {
        println!("Total games found: {}", all_games.len());
        
        for (i, game) in all_games.iter().enumerate() {
            println!("{}: [{:?}] [{}] {}", i, game.source, game.id, game.title);
        }
    }
}
