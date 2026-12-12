use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use crate::model::Game;

pub fn launch_game(game: &Game) -> Result<(), String> {
    if game.launch_args.is_empty() {
        return Err("Launch arguments are empty".to_string());
    }

    let program = &game.launch_args[0];
    let args = &game.launch_args[1..];

    if program.is_empty() {
        return Err("Executable name is empty".to_string());
    }

    let mut cmd = Command::new(program);
    cmd.args(args);

    // Redirect stdio to null
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::null());
    cmd.stderr(Stdio::null());

    // Detach from process group using safe std API
    cmd.process_group(0);

    // Spawn and ignore the Child handle (don't wait)
    cmd.spawn().map(|_| ()).map_err(|e| format!("Failed to spawn process: {}", e))
}

