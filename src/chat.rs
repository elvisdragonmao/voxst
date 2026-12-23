use crate::{
    net::NetClient,
    render::Framebuffer,
    ui::{GOLD, INK, LIGHT, MUTED, PANEL},
};
use crossterm::event::{KeyCode, KeyEvent};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};
use unicode_width::UnicodeWidthChar;

#[derive(Default)]
pub struct Chat {
    pub open: bool,
    input: String,
    history: VecDeque<(String, Instant)>,
    scroll: usize,
}

impl Chat {
    pub fn push(&mut self, text: String) {
        if self.history.len() >= 200 {
            self.history.pop_front();
        }
        self.history.push_back((text, Instant::now()));
    }
    pub fn start(&mut self) {
        self.open = true;
        self.scroll = 0;
    }
    pub fn insert(&mut self, text: &str) {
        self.input.extend(
            text.chars()
                .filter(|c| !c.is_control())
                .take(256usize.saturating_sub(self.input.chars().count())),
        );
    }
    pub fn key(&mut self, key: KeyEvent, net: &mut NetClient) {
        if key.kind.is_release() {
            return;
        }
        match key.code {
            KeyCode::Enter | KeyCode::Esc => {
                let msg = self.input.trim();
                if key.code == KeyCode::Enter && !msg.is_empty() && !net.send_chat(msg) {
                    self.push("Send failed".into());
                    return;
                }
                self.open = false;
                self.input.clear();
                self.scroll = 0;
            }
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Up => self.scroll += 1,
            KeyCode::Down => self.scroll = self.scroll.saturating_sub(1),
            KeyCode::PageUp => self.scroll += 6,
            KeyCode::PageDown => self.scroll = self.scroll.saturating_sub(6),
            KeyCode::Char(c) => self.insert(&c.to_string()),
            _ => {}
        }
    }

    pub fn draw(&mut self, f: &mut Framebuffer) {
        let w = f.width();
        let bottom = f.height() - 1;
        let width = w.saturating_sub(2).clamp(2, 76);
        let mut lines = Vec::new();
        for (text, time) in self.history.iter().rev() {
            if !self.open && time.elapsed() >= Duration::from_secs(8) {
                break;
            }
            let mut parts = vec![String::new()];
            let mut col = 0;
            for c in text.chars().filter(|c| !c.is_control()) {
                let n = c.width().unwrap_or(0);
                if col + n > width {
                    parts.push(String::new());
                    col = 0;
                }
                parts.last_mut().unwrap().push(c);
                col += n;
            }
            lines.extend(parts.into_iter().rev());
            if !self.open && lines.len() >= 4 {
                break;
            }
        }
        let rows = bottom.saturating_sub(1).min(if self.open { 14 } else { 4 });
        self.scroll = self.scroll.min(lines.len().saturating_sub(rows));
        for (i, line) in lines.iter().skip(self.scroll).take(rows).enumerate() {
            let y = bottom - 1 - i;
            f.stripe(0, y, width + 2, INK);
            f.text(1, y, line, LIGHT);
        }
        if self.open {
            let y = bottom.saturating_sub(1 + rows.min(lines.len()));
            f.stripe(0, y, width + 2, PANEL);
            f.text(
                1,
                y,
                "CHAT   Up/Down history   Enter send   Esc cancel",
                MUTED,
            );
            let mut remaining = w.saturating_sub(4);
            let mut start = self.input.len();
            for (i, c) in self.input.char_indices().rev() {
                let n = c.width().unwrap_or(0);
                if n > remaining {
                    break;
                }
                remaining -= n;
                start = i;
            }
            f.stripe(0, bottom, w, INK);
            f.text(0, bottom, &format!("> {}_", &self.input[start..]), GOLD);
        }
    }
}

#[test]
fn expiry_hides_but_keeps_history() {
    let mut chat = Chat::default();
    chat.history
        .push_back(("old".into(), Instant::now() - Duration::from_secs(9)));
    let mut f = Framebuffer::new(30, 8);
    for open in [false, true] {
        chat.open = open;
        chat.draw(&mut f);
        let mut bytes = Vec::new();
        f.present(&mut bytes).unwrap();
        assert_eq!(String::from_utf8(bytes).unwrap().contains("old"), open);
    }
}
