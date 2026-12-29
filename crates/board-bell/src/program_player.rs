//! macOS and Linux come with a small program that plays a file.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use crate::{LONGEST, is_stopped};

/// The first that is there is used.
const PROGRAMS: [&[&str]; 4] = [&["afplay"], &["pw-play"], &["paplay"], &["aplay", "-q"]];

/// Over and over, until it is stopped.
pub fn play(sound: &[u8], stopped: &Receiver<()>) {
    let name = format!("boardcraft-alarm-{}.wav", std::process::id());
    let file = std::env::temp_dir().join(name);
    if std::fs::write(&file, sound).is_ok() {
        repeat(&PROGRAMS, &file, stopped);
    }
    // Whoever finds it left behind can throw it away.
    let _ = std::fs::remove_file(&file);
}

fn repeat(programs: &[&[&str]], file: &Path, stopped: &Receiver<()>) {
    let until = Instant::now() + LONGEST;
    while Instant::now() < until {
        let Some(mut child) = programs.iter().find_map(|program| start(program, file)) else {
            return;
        };
        let started = Instant::now();
        while matches!(child.try_wait(), Ok(None)) {
            if is_stopped(stopped, Duration::from_millis(50)) {
                // It may have ended in the meantime.
                let _ = child.kill();
                let _ = child.wait();
                return;
            }
        }
        // One that fails at once is not started again and again.
        if started.elapsed() < Duration::from_millis(200) {
            return;
        }
    }
}

fn start(program: &[&str], file: &Path) -> Option<Child> {
    let (name, words) = program.split_first()?;
    Command::new(name)
        .args(words)
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_program_it_is_silent() {
        let (_stop, stopped) = std::sync::mpsc::channel();
        repeat(&[&["no-such-program-9f3"]], Path::new("x.wav"), &stopped);
    }
}
