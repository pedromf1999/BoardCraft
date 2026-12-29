//! The pictures that changes to a board ask for: files, and what is on the
//! internet.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use board_core::changes::Pictures;
use board_core::picture;
use board_web::{Problem, Reach, Way};
use serde_json::Value;

/// How many are asked for at the same time.
const TOGETHER: usize = 6;
/// AI apps give up on an answer after a minute.
const LONGEST_WAIT: Duration = Duration::from_secs(40);
const WAIT: Duration = Duration::from_secs(12);
/// What is kept in memory for the changes that follow.
const MOST_KEPT: usize = 200_000_000;
const MOST_FILE: u64 = 40_000_000;

/// Pictures that came before, by what was asked for: they are looked at
/// first and put on the board after that.
#[derive(Default)]
pub struct Fetched {
    kept: RefCell<Pictures>,
}

/// What came of each one that was asked for.
pub type Found = Vec<(String, Result<Arc<[u8]>, String>)>;

pub fn is_address(name: &str) -> bool {
    let start = name.get(..8).unwrap_or(name).to_ascii_lowercase();
    start.starts_with("http://") || start.starts_with("https://")
}

/// The pictures that a list of changes names, once each.
pub fn named_in(changes: &[Value]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for change in changes {
        if change["do"] == "add_picture"
            && let Some(name) = change["picture"].as_str()
            && !names.iter().any(|other| other == name)
        {
            names.push(name.to_owned());
        }
    }
    names
}

fn told(problem: Problem) -> String {
    match problem {
        Problem::Refused(code) => format!("the site refused with number {code}"),
        Problem::Unreachable => "the site could not be reached".to_owned(),
        Problem::Stopped => "the site stopped answering".to_owned(),
        Problem::BadPdf => "the PDF cannot be read".to_owned(),
        Problem::BadPicture => {
            "it is no picture that BoardCraft reads: PNG, JPEG, GIF, WebP, BMP or PDF".to_owned()
        }
        Problem::NoPicture => "the page names no picture of its own".to_owned(),
    }
}

fn read(path: &Path) -> Result<Arc<[u8]>, String> {
    let details = std::fs::metadata(path).map_err(|error| error.to_string())?;
    if details.len() > MOST_FILE {
        return Err("the file is too large".to_owned());
    }
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    if picture::size_of(&bytes, 0).is_none() {
        return Err(told(Problem::BadPicture));
    }
    Ok(bytes.into())
}

/// Several at once, and none is waited for longer than all may take.
fn download(addresses: Vec<String>) -> Found {
    let way = Way {
        wait: WAIT,
        reach: Reach::Public,
    };
    let (sender, came) = mpsc::channel();
    let left = Arc::new(Mutex::new(VecDeque::from(addresses.clone())));
    for _ in 0..addresses.len().min(TOGETHER) {
        let (left, sender) = (left.clone(), sender.clone());
        thread::spawn(move || {
            loop {
                let next = left.lock().ok().and_then(|mut left| left.pop_front());
                let Some(address) = next else { break };
                let result = board_web::preview(&address, way);
                let result = result.map(|found| found.picture.into()).map_err(told);
                if sender.send((address, result)).is_err() {
                    break;
                }
            }
        });
    }
    drop(sender);
    let end = Instant::now() + LONGEST_WAIT;
    let mut found = Pictures::new();
    let mut problems = Vec::new();
    while let Ok((address, result)) =
        came.recv_timeout(end.saturating_duration_since(Instant::now()))
    {
        match result {
            Ok(bytes) => drop(found.insert(address, bytes)),
            Err(problem) => problems.push((address, problem)),
        }
    }
    let result_of = |address: String| {
        let problem = problems.iter().find(|(other, _)| *other == address);
        let result = match (found.get(&address), problem) {
            (Some(bytes), _) => Ok(bytes.clone()),
            (None, Some((_, problem))) => Err(problem.clone()),
            (None, None) => Err("the site took too long".to_owned()),
        };
        (address, result)
    };
    addresses.into_iter().map(result_of).collect()
}

impl Fetched {
    /// `file` says where a name that is no address leads, if it may be read.
    pub fn get(&self, names: &[String], file: impl Fn(&str) -> Result<PathBuf, String>) -> Found {
        let mut kept = self.kept.borrow_mut();
        let is_new = |name: &&String| is_address(name) && !kept.contains_key(*name);
        let mut came = download(names.iter().filter(is_new).cloned().collect());
        let found = names.iter().map(|name| {
            if !is_address(name) {
                return (name.clone(), file(name).and_then(|path| read(&path)));
            }
            if let Some(bytes) = kept.get(name) {
                return (name.clone(), Ok(bytes.clone()));
            }
            let at = came.iter().position(|(other, _)| other == name);
            let result = at.map(|at| came.swap_remove(at).1);
            let result = result.unwrap_or_else(|| Err("it was asked for twice".to_owned()));
            (name.clone(), result)
        });
        let found: Found = found.collect();
        let size: usize = kept.values().map(|bytes| bytes.len()).sum();
        if size > MOST_KEPT {
            kept.clear();
        }
        for (name, result) in &found {
            if let Ok(bytes) = result
                && is_address(name)
            {
                kept.insert(name.clone(), bytes.clone());
            }
        }
        found
    }

    /// All that these changes need, or what is wrong with each that did not
    /// come.
    pub fn all(
        &self,
        changes: &[Value],
        file: impl Fn(&str) -> Result<PathBuf, String>,
    ) -> Result<Pictures, String> {
        let mut pictures = Pictures::new();
        let mut problems = Vec::new();
        for (name, result) in self.get(&named_in(changes), file) {
            match result {
                Ok(bytes) => drop(pictures.insert(name, bytes)),
                Err(problem) => problems.push(format!("- {name}: {problem}")),
            }
        }
        if problems.is_empty() {
            Ok(pictures)
        } else {
            Err(format!(
                "these pictures did not come. Leave them out or name others:\n{}",
                problems.join("\n")
            ))
        }
    }
}
