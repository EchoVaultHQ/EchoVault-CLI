mod app;
mod audio;
mod db;
mod ui;

use crossterm::event::{self, Event, KeyEventKind};
use std::time::Duration;

fn main() -> anyhow::Result<()> {
    let mut app = app::App::new();
    let mut term = ratatui::init();
    while !app.quit {
        app.tick();
        term.draw(|f| ui::draw(f, &mut app))?;
        if event::poll(Duration::from_millis(50))? {
            if let Event::Key(k) = event::read()? {
                if k.kind != KeyEventKind::Release { app.key(k) }
            }
        }
    }
    ratatui::restore();
    Ok(())
}
