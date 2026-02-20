use crossterm::event::{self, Event, KeyEvent};
use std::time::Duration;

/// Poll de evento com timeout — retorna None se não houver evento no período
pub fn poll_event(timeout: Duration) -> std::io::Result<Option<Event>> {
    if event::poll(timeout)? {
        Ok(Some(event::read()?))
    } else {
        Ok(None)
    }
}

/// Extrai KeyEvent se for o caso
pub fn as_key_event(ev: &Event) -> Option<KeyEvent> {
    if let Event::Key(key) = ev {
        // Ignora release events (crossterm envia Press + Release)
        if key.kind == crossterm::event::KeyEventKind::Press {
            return Some(*key);
        }
    }
    None
}
