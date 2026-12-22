//! How a 3D mouse, such as a SpaceMouse, is being pushed.
//!
//! It is read as the plain device it is, so its maker's program need not be
//! installed. It can be plugged in and out at any time.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

#[cfg(windows)]
mod windows_device;
#[cfg(windows)]
use windows_device::Watch;

/// How far the cap is from its middle, each from -1 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Push {
    pub right: f64,
    /// Towards the person.
    pub back: f64,
    pub down: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Status {
    /// This system has no way to read it yet.
    Unavailable,
    #[default]
    NotPluggedIn,
    /// It is there, and Windows does not let it be read.
    Refused,
    /// What it is called.
    Ready(String),
}

/// What the device says when the cap is pushed as far as it goes.
const FULL: f64 = 350.0;
/// While it is pushed, it says so many times a second. After this long
/// without a word it is gone, or let go.
const SILENCE: Duration = Duration::from_millis(500);

#[derive(Default)]
struct Shared {
    status: Status,
    push: Push,
    told: Option<Instant>,
}

/// Reads the device from when it is made until it is dropped.
pub struct Puck {
    shared: Arc<Mutex<Shared>>,
    is_in_use: Arc<AtomicBool>,
    #[cfg(windows)]
    _watch: Option<Watch>,
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Puck {
    /// `wake` is called when the cap is moved, and when a device comes or
    /// goes.
    pub fn start(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let is_in_use = Arc::new(AtomicBool::new(true));
        #[cfg(windows)]
        {
            let teller = Teller {
                shared: Arc::clone(&shared),
                is_in_use: Arc::clone(&is_in_use),
                wake: Arc::new(wake),
            };
            let watch = Watch::start(teller);
            if watch.is_none() {
                lock(&shared).status = Status::Unavailable;
            }
            Self {
                shared,
                is_in_use,
                _watch: watch,
            }
        }
        #[cfg(not(windows))]
        {
            drop(wake);
            lock(&shared).status = Status::Unavailable;
            Self { shared, is_in_use }
        }
    }

    pub fn status(&self) -> Status {
        lock(&self.shared).status.clone()
    }

    pub fn push(&self) -> Push {
        let shared = lock(&self.shared);
        let is_fresh = shared.told.is_some_and(|told| told.elapsed() < SILENCE);
        if is_fresh {
            shared.push
        } else {
            Push::default()
        }
    }

    /// Whether the window is the one being used. The device also speaks
    /// while another program is, and then nobody is woken.
    pub fn set_in_use(&self, is_in_use: bool) {
        self.is_in_use.store(is_in_use, Ordering::Relaxed);
    }
}

/// Takes what the device says to the window.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone)]
struct Teller {
    shared: Arc<Mutex<Shared>>,
    is_in_use: Arc<AtomicBool>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Teller {
    fn status(&self, status: Status) {
        let mut shared = lock(&self.shared);
        if shared.status != status {
            shared.status = status;
            shared.push = Push::default();
            drop(shared);
            (self.wake)();
        }
    }

    fn report(&self, report: &[u8]) {
        let mut shared = lock(&self.shared);
        let before = shared.push;
        if !read(report, &mut shared.push) {
            return;
        }
        shared.told = Some(Instant::now());
        let is_still = before == Push::default() && shared.push == before;
        drop(shared);
        if !is_still && self.is_in_use.load(Ordering::Relaxed) {
            (self.wake)();
        }
    }
}

/// One report of the device: which kind it is, then two bytes for each
/// axis. Older ones tell of moving and turning apart; newer ones have the
/// turning after the moving, which is not used here. `false` when it says
/// nothing about moving.
#[cfg_attr(not(windows), allow(dead_code))]
fn read(report: &[u8], push: &mut Push) -> bool {
    const MOVING: u8 = 1;
    let &[MOVING, a, b, c, d, e, f, ..] = report else {
        return false;
    };
    let part = |low: u8, high: u8| {
        let value = f64::from(i16::from_le_bytes([low, high]));
        (value / FULL).clamp(-1.0, 1.0)
    };
    *push = Push {
        right: part(a, b),
        back: part(c, d),
        down: part(e, f),
    };
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn report(kind: u8, axes: &[i16]) -> Vec<u8> {
        let axes = axes.iter().flat_map(|axis| axis.to_le_bytes());
        std::iter::once(kind).chain(axes).collect()
    }

    #[test]
    fn old_and_new_devices_say_how_they_are_moved() {
        let mut push = Push::default();
        assert!(read(&report(1, &[350, -175, 0]), &mut push));
        let wanted = Push {
            right: 1.0,
            back: -0.5,
            down: 0.0,
        };
        assert_eq!(push, wanted);
        // Turning and buttons change nothing.
        assert!(!read(&report(2, &[100, 100, 100]), &mut push));
        assert!(!read(&[3, 1, 0], &mut push) && !read(&[], &mut push));
        assert_eq!(push, wanted);
        // Harder than usual, with the turning in the same report.
        assert!(read(&report(1, &[-500, 0, 35, 9, 9, 9]), &mut push));
        assert_eq!((push.right, push.down), (-1.0, 0.1));
    }

    #[test]
    fn only_a_window_in_use_is_woken_and_silence_is_letting_go() {
        let woken = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&woken);
        let teller = Teller {
            shared: Arc::default(),
            is_in_use: Arc::new(AtomicBool::new(true)),
            wake: Arc::new(move || {
                count.fetch_add(1, Ordering::Relaxed);
            }),
        };
        let puck = Puck {
            shared: Arc::clone(&teller.shared),
            is_in_use: Arc::clone(&teller.is_in_use),
            #[cfg(windows)]
            _watch: None,
        };
        teller.report(&report(1, &[0, 0, 0]));
        assert_eq!(woken.load(Ordering::Relaxed), 0);
        teller.report(&report(1, &[70, 0, 0]));
        assert_eq!(woken.load(Ordering::Relaxed), 1);
        assert_eq!(puck.push().right, 0.2);
        puck.set_in_use(false);
        teller.report(&report(1, &[140, 0, 0]));
        assert_eq!(woken.load(Ordering::Relaxed), 1);
        lock(&puck.shared).told = Instant::now().checked_sub(SILENCE);
        assert_eq!(puck.push(), Push::default());
    }
}
