# Implementation Roadmap

Rule: implement one stage at a time. Every stage ends with a passing `cargo check` / `cargo run` and a Git commit.

- [x] **Stage 0: Project skeleton and data model**
  Initialize Cargo project, directory structure (`src/model.rs`, `src/config.rs`, `src/sources/`, `src/launcher.rs`, `src/ui.rs`), define `Game`, `SourceKind`, `GameSource` trait, and load `config.toml` with sensible defaults.

- [ ] **Stage 1: Steam source (CLI verification, no TUI)**
  Implement `SteamSource`: parse `libraryfolders.vdf`, scan `appmanifest_*.acf`, filter out Proton/runtimes. Print discovered games in `main.rs` via `println!` to verify parsing.

- [ ] **Stage 2: Lutris and Heroic sources (CLI verification)**
  Implement `LutrisSource` (read-only SQLite) and `HeroicSource` (JSON files). Missing launchers or files must not error or panic—return an empty `Vec`.

- [ ] **Stage 3: Game launcher (`launcher.rs`)**
  Spawn selected game as a detached background process (`Command::new` with null `stdin`/`stdout`/`stderr`). Verify on one game per source that main launcher windows do not pop up.

- [ ] **Stage 4: TUI interface (Ratatui)**
  Wire the game list into Ratatui: keyboard navigation, live search bar (`/`), source filter toggle (`Tab`), launch on `Enter`, clean exit on `q`.

- [ ] **Stage 5: Polish and ergonomics**
  Hide unwanted entries via `config.toml`, sorting / recently played tracking, graceful handling of missing `config.toml` on first run.