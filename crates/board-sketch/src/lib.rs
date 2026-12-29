//! Sketch pages: paper with layers that are painted on.
//!
//! Everything is worked out here, without a window, so that what is seen,
//! what is copied and what the command line writes are the same picture.

pub mod blend;
pub mod brush;
pub mod choose;
pub mod compose;
pub mod pixels;
pub mod placed;
pub mod sketch;
pub mod store;

pub use blend::Blend;
pub use brush::{Brush, Kind, Sample};
pub use choose::Choice;
pub use pixels::{Area, Pixels};
pub use sketch::{Layer, Sketch};

/// Does something for each part of `count` things, on as many threads as
/// the computer has room for, and gives the results in order.
pub(crate) fn share<T: Send>(count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    let threads = threads.min(count).min(16);
    if threads < 2 {
        return (0..count).map(work).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut found: Vec<(usize, T)> = std::thread::scope(|scope| {
        let run = || {
            let mut own = Vec::new();
            loop {
                let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if at >= count {
                    return own;
                }
                own.push((at, work(at)));
            }
        };
        let others: Vec<_> = (1..threads).map(|_| scope.spawn(run)).collect();
        let mut all = run();
        for other in others {
            all.extend(other.join().expect("a painting thread stopped"));
        }
        all
    });
    found.sort_unstable_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, value)| value).collect()
}
