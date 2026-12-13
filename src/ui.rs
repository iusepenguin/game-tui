use crate::launcher::launch_game;
use crate::model::{Game, SourceKind};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState};
use ratatui::Frame;
use std::io::Result;

/// Entry point for the UI. 
/// Initializes the terminal properly using `ratatui::init()` which handles entering the 
/// alternate screen buffer and enabling raw mode. This is critical for preventing 
/// "terminal bleed-through" where previous shell output remains visible under the TUI.
/// The lifecycle is managed strictly: `init` -> `run_loop` -> `restore`.
/// `restore` is called unconditionally to ensure the terminal is always returned to a 
/// usable state, even if `run_loop` encounters an I/O error.
pub fn run(mut games: Vec<Game>, exit_on_launch: bool) -> Result<()> {
    // Sort alphabetically by title (case-insensitive)
    games.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));

    let mut app = AppState {
        games,
        filtered: Vec::new(),
        selected: 0,
        filter_source: None,
        search_query: String::new(),
        search_mode: false,
        status: None,
        exit: false,
        // WHY ListState:
        // `ListState` persists internal scroll offsets and selection indices across frames.
        // Unlike a plain `usize`, it allows Ratatui to manage complex list navigation (scrolling) 
        // efficiently, ensuring the user's view remains stable when the list content or size changes slightly.
        list_state: ListState::default(),
        // WHY page_size:
        // Represents the number of items visible in the list area at once.
        // Derived dynamically during rendering to account for window resizing (critical for tiling WMs).
        // Initialized to 10 as a safe fallback before the first render pass.
        page_size: 10,
    };
    
    app.refresh_filtered();

    // WHY ratatui::init():
    // This function handles the full terminal setup required for a clean TUI experience:
    // 1. Switches to the alternate screen buffer (preventing history bleed-through).
    // 2. Enables raw mode (so the OS doesn't interpret keys, allowing TUI to handle them).
    // 3. Hides the cursor.
    // NOTE: It returns `DefaultTerminal` directly, not a `Result`, so no `?` is used here.
    // It will panic if it cannot initialize the terminal, which is acceptable for a TUI app.
    let mut terminal = ratatui::init();

    // Clear the buffer immediately to ensure the first frame renders on a clean slate.
    terminal.clear()?;

    // WHY run_loop:
    // Isolating the event loop into a function allows us to capture the result.
    // By calling `ratatui::restore()` AFTER `run_loop` returns (or errors), we guarantee
    // that raw mode is disabled and the primary screen is restored, preventing a "stuck" terminal.
    let result = run_loop(&mut terminal, &mut app, exit_on_launch);
    
    // Unconditionally restore the terminal.
    ratatui::restore();

    result
}

/// Main event/render loop.
/// Handles polling for key events, updating app state, and rendering the UI frame.
/// Returns `Result<()>` to propagate I/O errors from terminal drawing or event reading.
fn run_loop(
    terminal: &mut ratatui::DefaultTerminal,
    app: &mut AppState,
    exit_on_launch: bool,
) -> Result<()> {
    while !app.exit {
        // We pass &mut app because ui() needs to update ListState (scroll/selection) via render_stateful_widget
        terminal.draw(|f| ui(f, app))?;

        if event::poll(std::time::Duration::from_millis(200))? {
            if let Event::Key(key) = event::read()? {
                // Why KeyEventKind::Press:
                // On some terminals (especially on Wayland/Kitty), key events can be 
                // duplicated as Press, Repeat, and Release. Filtering for Press only 
                // ensures single, clean action per key press.
                if key.kind != KeyEventKind::Press {
                    continue;
                }

                if key.modifiers.contains(KeyModifiers::CONTROL)
                    && key.code == KeyCode::Char('c')
                {
                    break;
                }

                let mut launched_successfully = false;

                if app.search_mode {
                    handle_search_key(app, key.code)?;
                } else {
                    handle_normal_key(app, key.code, &mut launched_successfully)?;
                    
                    if launched_successfully && exit_on_launch {
                        break;
                    }
                }
            }
        }
    }
    Ok(())
}

struct AppState {
    games: Vec<Game>,
    // WHY Vec<usize>:
    // Stores indices into `games` to avoid cloning `Game` structs (which may not implement Clone).
    // This is memory efficient and avoids ownership issues.
    filtered: Vec<usize>,
    selected: usize,
    filter_source: Option<SourceKind>,
    search_query: String,
    search_mode: bool,
    status: Option<String>,
    exit: bool,
    // WHY ListState:
    // `ListState` persists internal scroll offsets and selection indices across frames.
    // Unlike a plain `usize`, it allows Ratatui to manage complex list navigation (scrolling) 
    // efficiently, ensuring the user's view remains stable when the list content or size changes slightly.
    list_state: ListState,
    // WHY page_size:
    // Represents the number of items visible in the list area at once.
    // Derived dynamically during rendering to account for window resizing (critical for tiling WMs).
    // Initialized to 10 as a safe fallback before the first render pass.
    page_size: usize,
}

impl AppState {
    fn refresh_filtered(&mut self) {
        let mut new_filtered = Vec::new();
        
        // .as_ref() allows borrowing the Option content without moving it out of self.
        let filter_source = self.filter_source.as_ref();
        let search_query = self.search_query.clone();

        for (idx, game) in self.games.iter().enumerate() {
            let source_ok = match filter_source {
                None => true,
                Some(f) => &game.source == f,
            };
            
            let query_ok = search_query.is_empty() 
                || game.title.to_lowercase().contains(&search_query.to_lowercase());
                
            if source_ok && query_ok {
                new_filtered.push(idx);
            }
        }

        self.filtered = new_filtered;

        // Update list_state to reflect the new filtered list
        if self.filtered.is_empty() {
            self.selected = 0;
            self.list_state.select(None);
        } else {
            // Clamp selection to the valid range
            if self.selected >= self.filtered.len() {
                self.selected = self.filtered.len() - 1;
            }
            // Sync the ListState selection with our logical `selected` index
            self.list_state.select(Some(self.selected));
        }
    }

    fn move_selection(&mut self, dir: i32) {
        if self.filtered.is_empty() {
            return;
        }
        let len = self.filtered.len() as i32;
        let current = self.selected as i32;
        let new = ((current + dir) % len + len) % len;
        self.selected = new as usize;
        // Update the state for rendering
        self.list_state.select(Some(self.selected));
    }

    fn cycle_filter(&mut self) {
        self.filter_source = match self.filter_source {
            None => Some(SourceKind::Steam),
            Some(SourceKind::Steam) => Some(SourceKind::Lutris),
            Some(SourceKind::Lutris) => Some(SourceKind::Heroic),
            Some(SourceKind::Heroic) => None,
        };
        self.refresh_filtered();
    }

    /// Selects the first item in the filtered list.
    /// WHY: Provides intuitive jump-to-top navigation (Home key).
    /// SAFE: No-op if the list is empty to prevent indexing into an empty vector.
    fn select_first(&mut self) {
        if !self.filtered.is_empty() {
            self.selected = 0;
            self.list_state.select(Some(0));
        }
    }

    /// Selects the last item in the filtered list.
    /// WHY: Provides intuitive jump-to-bottom navigation (End key).
    /// SAFE: No-op if the list is empty. Uses `saturating_sub` logic via direct assignment 
    /// since `len > 0` is guaranteed by the guard, preventing underflow.
    fn select_last(&mut self) {
        if !self.filtered.is_empty() {
            // `len` is at least 1, so `len - 1` is safe.
            self.selected = self.filtered.len() - 1;
            self.list_state.select(Some(self.selected));
        }
    }

    /// Moves selection up by one page.
    /// WHY: Clamping (via `saturating_sub`) is preferred over wrap-around for page jumps 
    /// because wrapping would cause disorienting jumps to the end of the list when 
    /// pressing PageUp at the top. Clamping keeps the user at the top (0).
    /// SAFE: No-op if list is empty. `saturating_sub` prevents integer underflow panics 
    /// in Rust when the current selection is less than `page_size`.
    fn page_up(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        let new_sel = self.selected.saturating_sub(self.page_size);
        self.selected = new_sel;
        self.list_state.select(Some(self.selected));
    }

    /// Moves selection down by one page.
    /// WHY: Clamping (via `min(len - 1)`) is preferred over wrap-around to prevent 
    /// jumping to the start of the list when pressing PageDown at the bottom.
    /// SAFE: No-op if list is empty. Uses `min` to ensure the index never exceeds 
    /// the last valid index, preventing out-of-bounds access or underflow in subsequent logic.
    fn page_down(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        let len = self.filtered.len();
        let new_sel = (self.selected as usize).saturating_add(self.page_size).min(len - 1);
        self.selected = new_sel;
        self.list_state.select(Some(self.selected));
    }
}

fn handle_normal_key(app: &mut AppState, code: KeyCode, launched_successfully: &mut bool) -> Result<()> {
    *launched_successfully = false;

    match code {
        KeyCode::Char('q') => {
            app.exit = true;
        }
        KeyCode::Char('j') | KeyCode::Down => {
            app.move_selection(1);
        }
        KeyCode::Char('k') | KeyCode::Up => {
            app.move_selection(-1);
        }
        // WHY PageUp/PageDown/Home/End:
        // These keys allow for faster navigation in long lists.
        // They are handled in both Normal and Search modes as they are non-printable 
        // navigation keys that do not interfere with text input.
        KeyCode::PageUp => {
            app.page_up();
        }
        KeyCode::PageDown => {
            app.page_down();
        }
        KeyCode::Home => {
            app.select_first();
        }
        KeyCode::End => {
            app.select_last();
        }
        KeyCode::Tab => {
            app.cycle_filter();
        }
        KeyCode::Char('/') => {
            app.search_mode = true;
        }
        KeyCode::Esc => {
            if !app.search_query.is_empty() {
                app.search_query.clear();
                app.refresh_filtered();
            }
        }
        KeyCode::Enter => {
            if let Some(&game_idx) = app.filtered.get(app.selected) {
                let game = &app.games[game_idx];
                match launch_game(game) {
                    Ok(()) => {
                        app.status = Some(format!("Launched: {}", game.title));
                        *launched_successfully = true;
                    }
                    Err(e) => {
                        app.status = Some(format!("Error: {}", e));
                    }
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn handle_search_key(app: &mut AppState, code: KeyCode) -> Result<()> {
    match code {
        KeyCode::Backspace => {
            app.search_query.pop();
            app.refresh_filtered();
        }
        KeyCode::Char(c) if c.is_ascii_alphanumeric() || c.is_ascii_punctuation() || c.is_ascii_whitespace() => {
            app.search_query.push(c);
            app.refresh_filtered();
        }
        KeyCode::Down => {
            app.move_selection(1);
        }
        KeyCode::Up => {
            app.move_selection(-1);
        }
        // WHY PageUp/PageDown/Home/End in Search Mode:
        // Users often search for items in long lists. Allowing navigation keys during 
        // search prevents the need to exit search mode to jump to top/bottom or page up/down,
        // improving efficiency and discoverability.
        KeyCode::PageUp => {
            app.page_up();
        }
        KeyCode::PageDown => {
            app.page_down();
        }
        KeyCode::Home => {
            app.select_first();
        }
        KeyCode::End => {
            app.select_last();
        }
        KeyCode::Enter => {
            app.search_mode = false;
        }
        KeyCode::Esc => {
            app.search_query.clear();
            app.search_mode = false;
            app.refresh_filtered();
        }
        _ => {}
    }
    Ok(())
}

fn ui(f: &mut Frame, app: &mut AppState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(f.area());

    // WHY dynamic page_size update:
    // We calculate the visible height of the list area (excluding borders) to determine
    // how many items fit on screen. This is critical for tiling WMs (like Sway/i3) where 
    // window dimensions change dynamically. Using a static value would result in 
    // inaccurate page jumps.
    // `chunks[1]` is the middle section containing the game list.
    // We subtract 2 to account for the top and bottom borders of the Block widget.
    // `saturating_sub` and `max(1)` ensure we never have a zero or negative page size,
    // preventing division-by-zero or invalid navigation steps.
    app.page_size = chunks[1].height.saturating_sub(2).max(1) as usize;

    // Top Bar
    let filter_label = match app.filter_source {
        None => "All",
        Some(SourceKind::Steam) => "Steam",
        Some(SourceKind::Lutris) => "Lutris",
        Some(SourceKind::Heroic) => "Heroic",
    };

    let active_style = Style::default().add_modifier(Modifier::REVERSED);
    let inactive_style = Style::default().fg(Color::Gray);

    let mut spans = vec![
        Span::styled(
            format!(" [{}] ", filter_label),
            if app.filter_source.is_none() { active_style } else { inactive_style },
        ),
    ];

    let steam_style = if matches!(app.filter_source, Some(SourceKind::Steam)) { active_style } else { inactive_style };
    let lutris_style = if matches!(app.filter_source, Some(SourceKind::Lutris)) { active_style } else { inactive_style };
    let heroic_style = if matches!(app.filter_source, Some(SourceKind::Heroic)) { active_style } else { inactive_style };

    spans.push(Span::styled(" Steam ", steam_style));
    spans.push(Span::styled(" Lutris ", lutris_style));
    spans.push(Span::styled(" Heroic ", heroic_style));
    
    spans.push(Span::styled(
        format!("  {} games", app.filtered.len()),
        Style::default().fg(Color::White),
    ));

    if app.search_mode {
        spans.push(Span::styled(
            format!("  Search: {}", app.search_query),
            Style::default().fg(Color::Yellow),
        ));
    }

    let top_block = Block::default()
        .borders(Borders::ALL)
        .style(
            if app.search_mode {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            }
        )
        .title(Line::from(spans));

    f.render_widget(top_block, chunks[0]);

    // Main List
    let items: Vec<ListItem> = app
        .filtered
        .iter()
        .map(|&idx| {
            let game = &app.games[idx];
            let color = match game.source {
                SourceKind::Steam => Color::Cyan,
                SourceKind::Lutris => Color::Green,
                SourceKind::Heroic => Color::Red,
            };
            let tag = match game.source {
                SourceKind::Steam => "Steam",
                SourceKind::Lutris => "Lutris",
                SourceKind::Heroic => "Heroic",
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("[{}]", tag),
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                ),
                Span::raw(format!("  {}", game.title)),
            ]))
        })
        .collect();

    let list = List::default()
        .items(items)
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD))
        .highlight_symbol("> ");

    // Sync the ListState with the current selection before rendering.
    // WHY: `ListState` needs to know which item is selected to apply the highlight style
    // and manage scrolling. We ensure it matches our logical `selected` index.
    if app.filtered.is_empty() {
        app.list_state.select(None);
    } else {
        app.list_state.select(Some(app.selected));
    }

    // Render using stateful widget to persist scroll offset and selection across frames
    f.render_stateful_widget(list, chunks[1], &mut app.list_state);

    // Bottom Bar
    let status_text = app.status.as_deref().unwrap_or(" ");
    // WHY surface Esc:
    // Surfacing the `Esc` shortcut in the footer improves discoverability of the search-clearing behavior
    // without introducing redundant keybindings or cluttering the top bar, keeping the UI minimal and intuitive.
    let hints = "j/k ↑/↓ Move | PgUp/PgDn Page | Home/End Jump | / Search | Esc Clear | Tab Filter | Enter Launch | q Quit";
    
    let bottom_block = Block::default()
        .borders(Borders::ALL)
        .title(Line::from(vec![
            Span::styled(status_text, Style::default().fg(Color::White)),
            Span::raw(format!("  {}", hints)),
        ]));

    f.render_widget(bottom_block, chunks[2]);
}
