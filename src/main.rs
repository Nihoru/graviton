mod agent;
mod app;
mod atom;
mod model;
mod persistence;
mod theme;
mod ui;
mod workspace;

use anyhow::Result;
use app::App;
use atom::AtomSkinId;
use clap::Parser;
use crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    Event,
};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, SetTitle, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Parser, Debug)]
#[command(name = "graviton", about = "Graviton — Antigravity 2.0 TUI workspace with Atom mascot")]
struct Args {
    /// Initial workspace / project directory
    #[arg(short, long)]
    project: Option<PathBuf>,

    /// Initial Atom mascot skin (v2, atom, chibi, base-qt, neon-cat)
    #[arg(short, long)]
    skin: Option<String>,

    /// Theme name (monochrome, atom-slate, or installed custom theme)
    #[arg(short, long)]
    theme: Option<String>,

    /// Install a custom .conf theme file into ~/.config/graviton/themes/ and equip it
    #[arg(long)]
    install_theme: Option<PathBuf>,

    /// Start with live `agy -p` CLI backend enabled
    #[arg(long)]
    live: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let project_dir = args
        .project
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let skin_override = args.skin.as_deref().and_then(AtomSkinId::from_str);

    let mut theme_override = args.theme.clone();
    if let Some(src_theme) = args.install_theme.as_deref()
        && let Some(themes_dir) = theme::default_themes_dir()
    {
        match theme::install_theme_file(src_theme, &themes_dir) {
            Ok(installed) => {
                theme_override = Some(installed.id);
            }
            Err(e) => {
                eprintln!("Theme install error: {}", e);
            }
        }
    }

    let mut app = App::new(
        project_dir,
        skin_override,
        theme_override,
        args.live,
        persistence::default_state_path(),
        theme::default_themes_dir(),
    );

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(
        stdout,
        EnterAlternateScreen,
        EnableMouseCapture,
        EnableBracketedPaste,
        SetTitle("Graviton")
    )?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    let res = run_event_loop(&mut terminal, &mut app);
    app.save_ui_state();

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture,
        DisableBracketedPaste
    )?;
    terminal.show_cursor()?;

    res
}

fn run_event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> Result<()> {
    let tick_rate = Duration::from_millis(65);
    let mut last_tick = Instant::now();

    loop {
        terminal.draw(|frame| ui::render(frame, app))?;

        let timeout = tick_rate
            .checked_sub(last_tick.elapsed())
            .unwrap_or(Duration::ZERO);

        if event::poll(timeout)? {
            match event::read()? {
                Event::Key(key) => app.handle_key(key),
                Event::Mouse(mouse) => app.handle_mouse(mouse),
                Event::Paste(pasted) => {
                    for ch in pasted.chars() {
                        if ch != '\r' {
                            app.handle_key(crossterm::event::KeyEvent::from(
                                crossterm::event::KeyCode::Char(ch),
                            ));
                        }
                    }
                }
                Event::Resize(_, _) => {}
                Event::FocusGained | Event::FocusLost => {}
            }
        }

        if last_tick.elapsed() >= tick_rate {
            app.on_tick();
            last_tick = Instant::now();
        }

        if app.should_quit {
            break;
        }
    }
    Ok(())
}
