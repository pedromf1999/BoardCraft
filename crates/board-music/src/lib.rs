//! What music plays on this computer, and the buttons to steer it.
//!
//! The system is asked, not the player's company: there is no account, no
//! signing in and nothing goes over the internet. Asking may take a while,
//! so it is done in a thread of its own and the window never waits for it.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

mod song;
#[cfg(windows)]
mod windows_player;

pub use song::{Cover, Place, Song};

#[cfg(windows)]
use windows_player::System;

/// How often the system is asked while the window is in use, and while
/// another one is.
const IN_USE: Duration = Duration::from_secs(1);
const NOT_IN_USE: Duration = Duration::from_secs(4);
/// A player needs a moment to do as it is told.
const AFTER_AN_ORDER: Duration = Duration::from_millis(150);

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Now {
    /// Not asked yet.
    #[default]
    Unknown,
    /// This system has no way to tell.
    Unavailable,
    Nothing,
    Song(Song),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    PlayOrPause,
    Next,
    Previous,
    /// To this many seconds from the start.
    GoTo(f64),
}

enum Word {
    Order(Order),
    InUse(bool),
}

/// Asks what plays, from when it is made until it is dropped.
pub struct Listener {
    now: Arc<Mutex<Now>>,
    words: Sender<Word>,
    is_in_use: bool,
}

impl Listener {
    /// `wake` is called when something else plays, or plays differently.
    pub fn start(wake: impl Fn() + Send + 'static) -> Self {
        let now = Arc::new(Mutex::new(Now::Unknown));
        let (words, heard) = channel();
        let theirs = Arc::clone(&now);
        let thread = std::thread::Builder::new().name("music".to_owned());
        let started = thread.spawn(move || listen(&heard, &theirs, &wake));
        if started.is_err() {
            *now.lock().unwrap_or_else(PoisonError::into_inner) = Now::Unavailable;
        }
        Self {
            now,
            words,
            is_in_use: true,
        }
    }

    pub fn now(&self) -> Now {
        let now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        now.clone()
    }

    pub fn order(&self, order: Order) {
        // Without the thread, nothing plays that could be steered.
        let _ = self.words.send(Word::Order(order));
    }

    /// Whether the window is the one being used: it is asked less often
    /// when it is not.
    pub fn set_in_use(&mut self, is_in_use: bool) {
        if self.is_in_use != is_in_use {
            self.is_in_use = is_in_use;
            let _ = self.words.send(Word::InUse(is_in_use));
        }
    }
}

fn listen(heard: &Receiver<Word>, now: &Mutex<Now>, wake: &dyn Fn()) {
    let mut system = System::default();
    let mut every = IN_USE;
    loop {
        let new = system.now();
        let is_over = new == Now::Unavailable;
        let has_changed = {
            let mut now = now.lock().unwrap_or_else(PoisonError::into_inner);
            let has_changed = *now != new;
            *now = new;
            has_changed
        };
        if has_changed {
            wake();
        }
        if is_over {
            return;
        }
        match heard.recv_timeout(every) {
            Ok(Word::InUse(is_in_use)) => every = if is_in_use { IN_USE } else { NOT_IN_USE },
            Ok(Word::Order(order)) => {
                system.order(order);
                std::thread::sleep(AFTER_AN_ORDER);
            }
            Err(RecvTimeoutError::Timeout) => {}
            // The listener was dropped.
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Where in the song it is, told now.
#[cfg(windows)]
fn place_now(seconds: f64) -> Place {
    Place {
        seconds,
        told: Instant::now(),
    }
}

/// Systems that are not asked yet.
#[cfg(not(windows))]
#[derive(Default)]
struct System {}

#[cfg(not(windows))]
impl System {
    fn now(&mut self) -> Now {
        Now::Unavailable
    }

    fn order(&mut self, _: Order) {}
}
