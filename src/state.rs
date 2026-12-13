//! Lock state shared by the web server thread and the UI thread.
//!
//! Every change is saved to the registry, so a reboot or a killed process
//! does not end a lock or a running timer.

use crate::{settings, ui};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

struct State {
    locked: bool,
    /// Unix time in seconds when the countdown ends.
    deadline: Option<u64>,
    /// Lock screen text set from the web; empty means `DEFAULT_MESSAGE`.
    message: String,
    /// Lock screen colors as 0xRRGGBB.
    text_color: u32,
    background_color: u32,
}

pub const DEFAULT_MESSAGE: &str = "Go to sleep";
pub const MAX_MESSAGE_CHARS: usize = 200;
pub const DEFAULT_TEXT_COLOR: u32 = 0xFF_FFFF;
pub const DEFAULT_BACKGROUND_COLOR: u32 = 0x00_0000;

static STATE: Mutex<State> = Mutex::new(State {
    locked: false,
    deadline: None,
    message: String::new(),
    text_color: DEFAULT_TEXT_COLOR,
    background_color: DEFAULT_BACKGROUND_COLOR,
});

/// What the lock screen shows. Colors are 0xRRGGBB.
#[derive(Clone, PartialEq, Eq)]
pub struct Appearance {
    pub message: String,
    pub text_color: u32,
    pub background_color: u32,
}

#[derive(Clone, Copy)]
pub struct Status {
    pub locked: bool,
    pub remaining: Option<u64>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

fn save(s: &State) {
    settings::write_locked(s.locked);
    settings::write_deadline(s.deadline);
}

pub fn load() {
    with_state(|s| {
        s.locked = settings::read_locked();
        s.deadline = settings::read_deadline();
        s.message = settings::read_message()
            .map(|m| clean_message(&m))
            .unwrap_or_default();
        let (text, background) = settings::read_colors();
        s.text_color = text.unwrap_or(DEFAULT_TEXT_COLOR);
        s.background_color = background.unwrap_or(DEFAULT_BACKGROUND_COLOR);
    });
}

pub fn appearance() -> Appearance {
    with_state(|s| Appearance {
        message: if s.message.is_empty() {
            DEFAULT_MESSAGE.to_string()
        } else {
            s.message.clone()
        },
        text_color: s.text_color,
        background_color: s.background_color,
    })
}

/// Changes the lock screen colors. None keeps the current color.
pub fn set_colors(text: Option<u32>, background: Option<u32>) {
    with_state(|s| {
        s.text_color = text.unwrap_or(s.text_color);
        s.background_color = background.unwrap_or(s.background_color);
        settings::write_colors(s.text_color, s.background_color);
    });
    log::info!("Lock colors changed.");
    ui::notify();
}

/// Sets the lock screen text. An empty text restores the default.
pub fn set_message(text: &str) {
    let text = clean_message(text);
    with_state(|s| {
        s.message = text;
        settings::write_message(&s.message);
    });
    log::info!("Lock message changed.");
    ui::notify();
}

/// Keeps line breaks, drops other control characters, and limits the length.
fn clean_message(text: &str) -> String {
    let text: String = text
        .replace("\r\n", "\n")
        .chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .take(MAX_MESSAGE_CHARS)
        .collect();
    text.trim().to_string()
}

pub fn lock_now() {
    with_state(|s| {
        s.locked = true;
        s.deadline = None;
        save(s);
    });
    log::info!("Lock requested.");
    ui::notify();
}

pub fn unlock() {
    with_state(|s| {
        s.locked = false;
        s.deadline = None;
        save(s);
    });
    log::info!("Unlock requested.");
    ui::notify();
}

/// Also ends an active lock: the parent can grant extra minutes.
pub fn start_timer(seconds: u64) {
    with_state(|s| {
        s.locked = false;
        s.deadline = Some(now() + seconds);
        save(s);
    });
    log::info!("Timer started for {} s.", seconds);
    ui::notify();
}

pub fn cancel_timer() {
    with_state(|s| {
        s.deadline = None;
        save(s);
    });
    log::info!("Timer cancelled.");
    ui::notify();
}

/// Turns an expired timer into a lock and returns the current status.
pub fn tick() -> Status {
    with_state(|s| {
        let now = now();
        if s.deadline.is_some_and(|d| d <= now) {
            s.locked = true;
            s.deadline = None;
            save(s);
            log::info!("Timer expired, locking.");
        }
        Status {
            locked: s.locked,
            remaining: s.deadline.map(|d| d.saturating_sub(now)),
        }
    })
}
