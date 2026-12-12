# Project: Terminal Game Launcher (`game-tui`)

## Goal
A lightweight, native terminal user interface (TUI) game launcher for Linux. It aggregates **installed** games only from Steam, Lutris, and Heroic Games Launcher into a single fast, searchable list and launches them in the background without opening the main launcher GUI windows.

## Tech Stack
- Language: Rust (edition 2021/2024)
- TUI: `ratatui` + `crossterm`
- Configuration: declarative `~/.config/game-tui/config.toml` (`serde` + `toml`)
- Data readers: custom lightweight VDF/ACF parser (Steam), `rusqlite` in read-only mode (Lutris), `serde_json` (Heroic)

## Data Sources (local only, read-only)
1. **Steam**
   - Base path: `~/.local/share/Steam/steamapps/` (configurable in `config.toml`)
   - Parse `libraryfolders.vdf` to discover all library paths/disks
   - Parse `appmanifest_*.acf` files (`appid`, `name`, `StateFlags` installed bit)
   - Filter out non-game tools (e.g. Proton, Steam Linux Runtime, Steamworks Common Redistributables, SteamVR)
   - Launch command: `steam -silent -applaunch <appid>`
2. **Lutris**
   - SQLite database: `~/.local/share/lutris/pga.db` (opened read-only)
   - Query `games` table where `installed = 1` (`id`, `name`, `slug`, `runner`)
   - Launch command: `lutris lutris:rungameid/<id>`
3. **Heroic**
   - Config directory: `~/.config/heroic/` (configurable in `config.toml`)
   - Installed games JSON files: Epic (`legendaryConfig/legendary/installed.json`), GOG (`gog_store/installed.json`), Amazon (`nile_config/nile/installed.json`), Sideload (`sideload_apps/library.json`)
   - Launch command: `heroic --no-gui heroic://launch/<runner>/<app_name>`

## Common Data Model
Each source implements a shared `GameSource` trait returning `Vec<Game>`:
- `id: String`
- `title: String`
- `source: SourceKind` (`Steam` | `Lutris` | `Heroic`)
- `launch_args: Vec<String>` (or target launch command structure)

## MVP Scope (v0.1)
- Scan installed games from configured sources on startup.
- Minimalist keyboard-driven TUI (`j`/`k` or arrows to navigate, `/` live search filter, `Tab` filter by source, `Enter` launch game, `q` quit).
- Launch games as detached background processes (`stdin`/`stdout`/`stderr` redirected to null), with optional TUI exit after launch (configurable in `config.toml`).
- Support `config.toml` (launcher paths, hidden game IDs/names, post-launch behavior).

## Out of Scope for MVP
- Downloading, installing, or updating games.
- Steam Web API integration or account login.
- Terminal cover art / image rendering.
- Proton/Wine prefix management.