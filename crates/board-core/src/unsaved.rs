//! Lets other programs know that a window has changes to a board that are
//! not in its file yet: whoever changes the file then would undo the work of
//! one or the other.
//!
//! The sign is a locked file. The system lets go of it when the window ends,
//! however that happens, so none is ever left behind that counts.

use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};

/// Where the settings of whoever uses this computer are kept: the usual
/// folder of each system.
pub fn settings_folder() -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os("BOARDCRAFT_SETTINGS") {
        return Some(PathBuf::from(folder));
    }
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().map(|home| home.join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| home().map(|home| home.join(".config")))
    };
    base.map(|base| base.join("BoardCraft"))
}

/// As long as this is there, the board has changes that are not saved.
#[derive(Debug)]
pub struct Sign {
    /// Closed before the file is removed.
    file: Option<File>,
    path: PathBuf,
}

impl Sign {
    /// `None` when another window has put one, or it cannot be written.
    pub fn put(board: &Path) -> Option<Self> {
        Self::put_in(&settings_folder()?, board)
    }

    /// As `put`, with the settings in this folder.
    pub fn put_in(folder: &Path, board: &Path) -> Option<Self> {
        let path = place(folder, board)?;
        fs::create_dir_all(path.parent()?).ok()?;
        let file = File::create(&path).ok()?;
        file.try_lock().ok()?;
        Some(Self {
            file: Some(file),
            path,
        })
    }
}

impl Drop for Sign {
    fn drop(&mut self) {
        drop(self.file.take());
        let _ = fs::remove_file(&self.path);
    }
}

/// Whether a window has changes to this board that are not in its file.
pub fn is_unsaved(board: &Path) -> bool {
    settings_folder().is_some_and(|folder| is_unsaved_in(&folder, board))
}

fn is_unsaved_in(folder: &Path, board: &Path) -> bool {
    let Some(path) = place(folder, board) else {
        return false;
    };
    // Only to read: an AI app that Windows keeps apart would get a copy of
    // its own to write in, which nobody holds.
    let Ok(file) = File::open(&path) else {
        return false;
    };
    let is_held = matches!(file.try_lock(), Err(TryLockError::WouldBlock));
    drop(file);
    if !is_held {
        // Of a window that ended without taking it away.
        let _ = fs::remove_file(path);
    }
    is_held
}

/// The same for every way to write the path of a board. Its name does not
/// say which board it is.
fn place(folder: &Path, board: &Path) -> Option<PathBuf> {
    let whole = fs::canonicalize(board).ok()?;
    let whole = whole.to_string_lossy();
    let whole = if cfg!(windows) {
        whole.to_lowercase()
    } else {
        whole.into_owned()
    };
    // FNV-1a: the window and the command line may be of different versions,
    // and have to come to the same number.
    let number = whole
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |number, byte| {
            (number ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    Some(folder.join("unsaved").join(format!("{number:016x}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_counts_while_its_window_is_there() {
        let folder = std::env::temp_dir().join("boardcraft-unsaved");
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let (one, other) = (folder.join("one.bcraft"), folder.join("other.bcraft"));
        fs::write(&one, "").unwrap();
        fs::write(&other, "").unwrap();
        assert!(!is_unsaved_in(&folder, &one));
        let sign = Sign::put_in(&folder, &one).unwrap();
        assert!(is_unsaved_in(&folder, &folder.join("./one.bcraft")));
        assert!(!is_unsaved_in(&folder, &other));
        assert!(Sign::put_in(&folder, &one).is_none());
        drop(sign);
        assert!(!is_unsaved_in(&folder, &one));
        // Left behind when the power went.
        fs::write(place(&folder, &one).unwrap(), "").unwrap();
        assert!(!is_unsaved_in(&folder, &one));
        assert!(!place(&folder, &one).unwrap().exists());
        fs::remove_dir_all(&folder).unwrap();
    }
}
