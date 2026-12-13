use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph};
use ratatui::{DefaultTerminal, Frame};

use crate::model::{Game, SourceKind};

// Constants for UI consistency and Nerd Font support
const USE_NERD_FONTS: bool = true;
// Width reserved for the source badge column to ensure alignment
const BADGE_COLUMN_WIDTH: usize = 8;

/// Application state for the TUI game launcher.
/// 
/// Design Note: We store `filtered` as `Vec<usize>` (indices into `games`)
/// rather than cloning `Game` objects. This avoids unnecessary memory copies
/// and keeps the source of truth (`games`) immutable during the session.
struct AppState {
    games: Vec<Game>,
    filtered: Vec<usize>,
    selected: usize,
    list_state: ListState,
    page_size: usize,
    filter_source: Option<SourceKind>,
    search_query: String,
    search_mode: bool,
    status_message: Option<(String, bool)>, // (text, is_error)
    should_quit: bool,
}

impl AppState {
    /// Initialize a new AppState with the given games.
    fn new(games: Vec<Game>) -> Self {
        let mut state = Self {
            games,
            filtered: Vec::new(),
            selected: 0,
            list_state: ListState::default(),
            page_size: 10, // Fallback page size before terminal height is known
            filter_source: None,
            search_query: String::new(),
            search_mode: false,
            status_message: None,
            should_quit: false,
        };
        state.refilter();
        state
    }

    /// Re-filter the list based on current `search_query` and `filter_source`.
    /// 
    /// Design Note: We iterate over indices to avoid cloning `Game`.
    fn refilter(&mut self) {
        let query = self.search_query.to_lowercase();
        let source_filter = self.filter_source.as_ref(); // Borrow Option<&SourceKind>
        
        self.filtered.clear();
        
        for (idx, game) in self.games.iter().enumerate() {
            // Check source filter
            let source_match = match source_filter {
                Some(f) => &game.source == f,
                None => true,
            };
            
            // Check query filter
            let query_match = query.is_empty() || game.title.to_lowercase().contains(&query);
            
            if source_match && query_match {
                self.filtered.push(idx);
            }
        }
        
        // Reset selection and sync list state
        self.selected = 0;
        self.sync_list_state();
    }

    /// Synchronize `list_state` with current `selected` and `filtered` length.
    fn sync_list_state(&mut self) {
        if self.filtered.is_empty() {
            self.list_state.select(None);
        } else {
            // Clamp selected to valid range
            if self.selected >= self.filtered.len() {
                self.selected = self.filtered.len() - 1;
            }
            self.list_state.select(Some(self.selected));
        }
    }

    /// Move selection to the next item, wrapping around.
    fn move_next(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        let len = self.filtered.len();
        self.selected = (self.selected + 1) % len;
        self.sync_list_state();
    }

    /// Move selection to the previous item, wrapping around.
    fn move_prev(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        let len = self.filtered.len();
        // Handle wrap-around for previous item
        self.selected = if self.selected == 0 { len - 1 } else { self.selected - 1 };
        self.sync_list_state();
    }

    /// Select the first item in the filtered list.
    fn select_first(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        self.selected = 0;
        self.sync_list_state();
    }

    /// Select the last item in the filtered list.
    fn select_last(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        self.selected = self.filtered.len() - 1;
        self.sync_list_state();
    }

    /// Move up one page, clamped at 0.
    fn page_up(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        self.selected = self.selected.saturating_sub(self.page_size);
        self.sync_list_state();
    }

    /// Move down one page, clamped at len - 1.
    fn page_down(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        let len = self.filtered.len();
        // Use saturating_add and then min to clamp
        self.selected = (self.selected + self.page_size).min(len - 1);
        self.sync_list_state();
    }

    /// Cycle through source filters: None -> Steam -> Lutris -> Heroic -> None
    fn cycle_filter(&mut self) {
        self.filter_source = match self.filter_source {
            None => Some(SourceKind::Steam),
            Some(SourceKind::Steam) => Some(SourceKind::Lutris),
            Some(SourceKind::Lutris) => Some(SourceKind::Heroic),
            Some(SourceKind::Heroic) => None,
        };
        self.refilter();
        // Reset selection to 0 as per requirements
        self.selected = 0;
        self.sync_list_state();
    }
}

/// Entry point for the TUI launcher.
/// 
/// Design Note: This function handles terminal initialization and restoration,
/// ensuring the terminal state is always restored even on error.
pub fn run(mut games: Vec<Game>, exit_on_launch: bool) -> std::io::Result<()> {
    // Sort games alphabetically by title (case-insensitive)
    games.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));

    // Initialize the terminal. ratatui::init() takes ownership of the terminal
    // and sets up the event loop. It returns a DefaultTerminal which we use for drawing.
    let mut terminal = ratatui::init();
    
    // Clear the screen immediately after initialization
    terminal.clear()?;

    // Run the main loop
    let result = run_loop(&mut terminal, games, exit_on_launch);

    // Unconditionally restore the terminal state to prevent corruption
    ratatui::restore();

    result
}

/// Main event loop for the TUI.
/// WHY: `ratatui::init()` returns a `DefaultTerminal` (a type alias for `Terminal<Crossterm>` with default settings),
/// so this function must accept `&mut DefaultTerminal` to match the return type exactly and avoid E0425/E0308 errors.
fn run_loop(
    terminal: &mut DefaultTerminal,
    games: Vec<Game>,
    exit_on_launch: bool,
) -> std::io::Result<()> {
    let mut app = AppState::new(games);
    let tick_rate = std::time::Duration::from_millis(100); // 10 FPS for UI updates

    while !app.should_quit {
        // Draw the UI
        terminal.draw(|f| draw_ui(f, &mut app))?;

        // Poll for events with a timeout to allow for periodic UI updates if needed
        if event::poll(tick_rate)? {
            let evt = event::read()?;

            if let Event::Key(key) = evt {
                // Only process Press events to prevent duplicates on Wayland/Kitty
                if key.kind == KeyEventKind::Press {
                    handle_key_event(&mut app, key, exit_on_launch)?;
                }
            }
        }
    }

    Ok(())
}

/// Handle a single key event, updating application state accordingly.
fn handle_key_event(
    app: &mut AppState,
    key: KeyEvent,
    exit_on_launch: bool,
) -> std::io::Result<()> {
    // Global quit key: Ctrl+C
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        app.should_quit = true;
        return Ok(());
    }

    if app.search_mode {
        handle_search_key_event(app, key)
    } else {
        handle_normal_key_event(app, key, exit_on_launch)
    }
}

/// Handle key events when in Normal mode.
fn handle_normal_key_event(
    app: &mut AppState,
    key: KeyEvent,
    exit_on_launch: bool,
) -> std::io::Result<()> {
    match key.code {
        KeyCode::Char('q') => {
            app.should_quit = true;
        }
        KeyCode::Char('j') | KeyCode::Down => {
            app.move_next();
        }
        KeyCode::Char('k') | KeyCode::Up => {
            app.move_prev();
        }
        KeyCode::Home => {
            app.select_first();
        }
        KeyCode::End => {
            app.select_last();
        }
        KeyCode::PageUp => {
            app.page_up();
        }
        KeyCode::PageDown => {
            app.page_down();
        }
        KeyCode::Tab => {
            app.cycle_filter();
        }
        KeyCode::Char('/') => {
            app.search_mode = true;
            // Keep existing search_query so user can refine it
        }
        KeyCode::Esc => {
            if !app.search_query.is_empty() {
                app.search_query.clear();
                app.refilter();
            }
            // NEVER quit the app on Esc
        }
        KeyCode::Enter => {
            // Safely look up the selected game
            if let Some(&idx) = app.filtered.get(app.selected) {
                let game = &app.games[idx];
                match crate::launcher::launch_game(game) {
                    Ok(()) => {
                        let title = game.title.clone();
                        app.status_message = Some((format!("Launched: {}", title), false));
                        if exit_on_launch {
                            app.should_quit = true;
                        }
                    }
                    Err(e) => {
                        app.status_message = Some((format!("Error: {}", e), true));
                    }
                }
            }
        }
        _ => {}
    }

    Ok(())
}

/// Handle key events when in Search mode.
fn handle_search_key_event(app: &mut AppState, key: KeyEvent) -> std::io::Result<()> {
    match key.code {
        KeyCode::Enter => {
            app.search_mode = false;
            // KEEP the active search_query filter
        }
        KeyCode::Esc => {
            app.search_query.clear();
            app.refilter();
            app.search_mode = false;
        }
        KeyCode::Backspace => {
            app.search_query.pop();
            app.refilter();
        }
        // Any character key: push to search query
        KeyCode::Char(c) => {
            app.search_query.push(c);
            app.refilter();
            // Reset selected to 0 as per requirements
            app.selected = 0;
            app.sync_list_state();
        }
        // Allow navigation even in search mode.
        // WHY: 'j' and 'k' are intentionally excluded from these arms because in Search mode,
        // character keys must be captured by `KeyCode::Char(c)` to allow typing game titles.
        // Only dedicated arrow keys (Up/Down) are reserved for navigation.
        KeyCode::Up => {
            app.move_prev();
        }
        KeyCode::Down => {
            app.move_next();
        }
        KeyCode::Home => {
            app.select_first();
        }
        KeyCode::End => {
            app.select_last();
        }
        KeyCode::PageUp => {
            app.page_up();
        }
        KeyCode::PageDown => {
            app.page_down();
        }
        _ => {}
    }

    Ok(())
}

/// Format a source badge with consistent width and color.
fn format_source_badge(source: &SourceKind, use_icons: bool) -> (String, Color) {
    match source {
        SourceKind::Steam => {
            let icon = if use_icons { "\u{f1b6}" } else { "" };
            (format!("[Steam{}]", icon), Color::Cyan)
        }
        SourceKind::Lutris => (String::from("[Lutris]"), Color::Green),
        SourceKind::Heroic => (String::from("[Heroic]"), Color::Magenta),
    }
}

/// Draw the main UI layout.
/// WHY: `draw_ui` requires `&mut AppState` because `draw_main_list` needs to mutate
/// `app.list_state` (for scroll position) and `app.page_size` (dynamic calculation based on terminal height).
fn draw_ui(f: &mut Frame, app: &mut AppState) {
    let area = f.area();

    // Create vertical layout: Top bar (3 lines), Main list (min 1), Bottom bar (2 lines)
    let chunks = Layout::default()
        .direction(ratatui::layout::Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(1),
            Constraint::Length(2),
        ])
        .split(area);

    // Draw top bar
    draw_top_bar(f, app, chunks[0]);
    
    // Draw main list
    draw_main_list(f, app, chunks[1]);
    
    // Draw bottom bar
    draw_bottom_bar(f, app, chunks[2]);
}

/// Draw the top bar with filter status and search input.
fn draw_top_bar(f: &mut Frame, app: &AppState, area: Rect) {
    // Determine border style based on search mode
    let border_style = if app.search_mode {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    // Build the title string showing active filter and count
    let total_count = app.games.len();
    let filtered_count = app.filtered.len();
    
    let filter_status = match app.filter_source {
        None => String::from("[All]"),
        Some(SourceKind::Steam) => String::from("[Steam]"),
        Some(SourceKind::Lutris) => String::from("[Lutris]"),
        Some(SourceKind::Heroic) => String::from("[Heroic]"),
    };
    
    let title_text = format!("{} | {} games", filter_status, filtered_count);
    let _ = total_count; // Used for potential display, but requirement shows "94 games" (filtered)

    // Build search input line
    let search_line = if app.search_mode || !app.search_query.is_empty() {
        let query = if app.search_query.is_empty() {
            String::from("")
        } else {
            app.search_query.clone()
        };
        Line::from(vec![
            Span::raw("/ ").style(Style::default().fg(Color::Yellow)),
            Span::raw(query).style(Style::default().fg(Color::White)),
        ])
    } else {
        Line::from(Span::raw("/ to search").style(Style::default().fg(Color::DarkGray)))
    };

    // Create block with title and inner paragraph
    let block = Block::bordered()
        .title(title_text)
        .border_style(border_style);

    let paragraph = Paragraph::new(search_line)
        .alignment(Alignment::Left);

    f.render_widget(block, area);
    f.render_widget(paragraph, area.inner(margin::BOTTOM));
}

/// Draw the main list of games.
fn draw_main_list(f: &mut Frame, app: &mut AppState, area: Rect) {
    // Update page size based on terminal height
    // Subtract 2 if the list block has borders
    let available_height = area.height as usize;
    app.page_size = available_height.saturating_sub(2).max(1);

    if app.filtered.is_empty() {
        // Render empty state
        let empty_msg = Line::from(Span::raw("No games found").style(Style::default().fg(Color::Gray)));
        let paragraph = Paragraph::new(empty_msg)
            .alignment(Alignment::Center);
        f.render_widget(paragraph, area);
        return;
    }

    // Build list items
    let items: Vec<ListItem> = app.filtered.iter().map(|&idx| {
        let game = &app.games[idx];
        let (badge, color) = format_source_badge(&game.source, USE_NERD_FONTS);
        
        // Measure display width with badge_span.width() (NOT .len())
        let badge_span = Span::raw(badge).style(Style::default().fg(color));
        let pad_len = BADGE_COLUMN_WIDTH.saturating_sub(badge_span.width()) + 2;
        
        // Build each row as Line::from(vec![badge_span, padding, title])
        // NO extra leading space before the title
        let row = Line::from(vec![
            badge_span,
            Span::raw(" ".repeat(pad_len)),
            Span::raw(game.title.as_str()),
        ]);
        
        ListItem::new(row)
    }).collect();

    // Create list widget
    // IMPORTANT: Do NOT manually style individual ListItems based on app.selected!
    // Rely exclusively on List::highlight_style and List::highlight_symbol
    let list = List::new(items)
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD))
        .highlight_symbol("> ")
        .block(Block::bordered().title("Games").border_style(Style::default().fg(Color::DarkGray)));

    // Render stateful widget
    f.render_stateful_widget(list, area, &mut app.list_state);
}

/// Draw the bottom bar with status message and keybinding hints.
fn draw_bottom_bar(f: &mut Frame, app: &AppState, area: Rect) {
    // Build status line
    let status_line = if let Some((msg, is_error)) = &app.status_message {
        let color = if *is_error { Color::Red } else { Color::Green };
        Line::from(Span::raw(msg.as_str()).style(Style::default().fg(color)))
    } else {
        Line::from(Span::raw("").style(Style::default().fg(Color::DarkGray)))
    };

    // Build keybinding hints line
    let hints_line = Line::from(Span::raw(
        "j/k ↑/↓ Move | PgUp/PgDn | Home/End | / Search | Esc Clear | Tab Filter | Enter Launch | q Quit"
    ).style(Style::default().fg(Color::DarkGray)));

    // Create paragraph with both lines
    let paragraph = Paragraph::new(vec![status_line, hints_line])
        .alignment(Alignment::Left);

    // Render borderless Paragraph (NEVER a bordered Block inside height 1!)
    f.render_widget(paragraph, area);
}

// Helper module for margins
mod margin {
    pub const BOTTOM: ratatui::layout::Margin = ratatui::layout::Margin {
        vertical: 1,
        horizontal: 1,
    };
}
