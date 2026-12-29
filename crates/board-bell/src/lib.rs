//! The sound of an alarm, until somebody stops it.
//!
//! The sound is made here, and the system plays it: Windows itself, or the
//! small program for sounds that macOS and Linux come with.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

#[cfg(any(not(windows), test))]
#[cfg_attr(windows, expect(dead_code, reason = "only its test runs on Windows"))]
mod program_player;
#[cfg(windows)]
mod windows_player;

/// Nobody may be there to stop it.
const LONGEST: Duration = Duration::from_secs(60);

/// Rings until it is dropped, or for a minute.
pub struct Bell {
    /// Whoever plays it stops when this is gone.
    _stop: Sender<()>,
}

impl Bell {
    pub fn ring() -> Self {
        let (stop, stopped) = channel();
        // Starting a sound can take a while. Without any, the window still
        // says what it is about.
        thread::spawn(move || {
            #[cfg(windows)]
            let _ = windows_player::play(&sound(), &stopped);
            #[cfg(not(windows))]
            program_player::play(&sound(), &stopped);
        });
        Self { _stop: stop }
    }
}

/// Waits this long, or less when it is stopped. Returns whether it was.
fn is_stopped(stopped: &Receiver<()>, wait: Duration) -> bool {
    use std::sync::mpsc::RecvTimeoutError::Timeout;
    stopped.recv_timeout(wait) != Err(Timeout)
}

const RATE: u32 = 44_100;

/// Three soft strokes and a rest, as a WAV file. It can go round.
fn sound() -> Vec<u8> {
    const STROKES: [(f32, f32); 3] = [(0.0, 880.0), (0.22, 880.0), (0.44, 1174.7)];
    const LENGTH: f32 = 1.8;
    let count = (LENGTH * RATE as f32) as u32;
    let samples = (0..count).map(|at| {
        let time = at as f32 / RATE as f32;
        let one = |(start, pitch): (f32, f32)| {
            let since = time - start;
            if since < 0.0 {
                return 0.0;
            }
            let wave = |times: f32| (since * pitch * times * std::f32::consts::TAU).sin();
            // It starts at once but without a click, and fades away.
            let loud = (since * 200.0).min(1.0) * (-since * 7.0).exp();
            (wave(1.0) + 0.35 * wave(2.0) + 0.12 * wave(3.0)) * loud
        };
        let all: f32 = STROKES.into_iter().map(one).sum();
        let end = ((LENGTH - time) * 20.0).clamp(0.0, 1.0);
        (all * end * 0.35 * f32::from(i16::MAX)) as i16
    });

    let bytes = count * 2;
    let mut file = Vec::with_capacity(44 + bytes as usize);
    file.extend(b"RIFF");
    file.extend((36 + bytes).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    // Plain numbers, one channel.
    file.extend([1, 0, 1, 0]);
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 2).to_le_bytes());
    file.extend([2, 0, 16, 0]);
    file.extend(b"data");
    file.extend(bytes.to_le_bytes());
    file.extend(samples.flat_map(i16::to_le_bytes));
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sound_is_a_whole_file_and_never_too_loud() {
        let file = sound();
        let number = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap());
        assert_eq!(&file[..4], b"RIFF");
        assert_eq!(number(4) as usize, file.len() - 8);
        assert_eq!(number(40) as usize, file.len() - 44);
        let samples = file[44..].as_chunks::<2>().0;
        let loudest = samples
            .iter()
            .map(|two| i16::from_le_bytes(*two).unsigned_abs());
        let loudest = loudest.max().unwrap();
        assert!((8000..30_000).contains(&loudest), "{loudest}");
        // It goes round without a click.
        assert!(i16::from_le_bytes(*samples.last().unwrap()).abs() < 60);
    }
}
