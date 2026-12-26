//! New versions: looking for one, getting it, and installing it.
//!
//! GitHub is asked once a day, and only by those who said yes to that. On
//! Windows the installer is fetched too, checked, and run by a copy of this
//! program while the window is closed. Elsewhere, and for a copy that was
//! never installed, the page to get it from opens instead.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::Command as Program;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use board_core::connect;
use eframe::egui::{self, Align2, Area, Id, Order, RichText, vec2};
use serde_json::Value;

use crate::app::App;
use crate::language::{fill, tl};
use crate::questions::After;
use crate::theme;

const LATEST: &str = "https://api.github.com/repos/pedromf1999/BoardCraft/releases/latest";
const RELEASES: &str = "https://github.com/pedromf1999/BoardCraft/releases";
/// The first word of the command line of the copy that installs.
pub const INSTALL: &str = "--install-update";
const DAY: u64 = 24 * 60 * 60;
/// Far more than GitHub says about a release.
const ANSWER_BYTES: u64 = 2_000_000;
/// More than an installer will ever be.
const INSTALLER_BYTES: u64 = 400_000_000;
/// A slow connection needs a while for it.
const INSTALLER_WAIT: Duration = Duration::from_secs(20 * 60);
/// How long the window may take to be gone.
const CLOSING_WAIT: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Version([u32; 3]);

impl Version {
    fn read(text: &str) -> Option<Self> {
        let mut numbers = text.strip_prefix('v').unwrap_or(text).split('.');
        let mut next = || numbers.next()?.parse().ok();
        let version = Self([next()?, next()?, next()?]);
        numbers.next().is_none().then_some(version)
    }

    fn this() -> Option<Self> {
        Self::read(env!("CARGO_PKG_VERSION"))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [major, minor, patch] = self.0;
        write!(formatter, "{major}.{minor}.{patch}")
    }
}

/// A version that can be had for this system.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Release {
    version: Version,
    /// The first line of its notes, which says what it is about.
    about: String,
    installer: Option<Installer>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Installer {
    address: String,
    sha256: String,
}

impl Release {
    /// What GitHub said, or `None` if that has nothing for this system: the
    /// files of a release do not all come at the same time.
    fn read(answer: &Value, system: &str) -> Option<Self> {
        let version = Version::read(answer["tag_name"].as_str()?)?;
        let ending = match system {
            "windows" => "-windows-x64.msi",
            "macos" => ".dmg",
            _ => ".tar.gz",
        };
        let mut files = answer["assets"].as_array()?.iter();
        let file = files.find(|file| {
            let name = file["name"].as_str();
            name.is_some_and(|name| name.ends_with(ending))
        })?;
        let sha256 = file["digest"].as_str();
        let sha256 = sha256.and_then(|digest| digest.strip_prefix("sha256:"));
        // The addresses are ours, and not what the answer says.
        let installer = sha256.filter(|_| system == "windows").map(|sha256| {
            let name = format!("boardcraft-{version}-windows-x64.msi");
            Installer {
                address: format!("{RELEASES}/download/v{version}/{name}"),
                sha256: sha256.to_owned(),
            }
        });
        let notes = answer["body"].as_str().unwrap_or("");
        let about = notes.lines().map(str::trim).find(|line| !line.is_empty());
        Some(Self {
            version,
            about: about.unwrap_or("").to_owned(),
            installer,
        })
    }
}

/// Tests say here what GitHub answers: a folder with `latest.json`, and the
/// installer under the name it has there.
fn pretended() -> Option<PathBuf> {
    std::env::var_os("BOARDCRAFT_UPDATES").map(PathBuf::from)
}

fn latest() -> Result<Option<Release>, String> {
    let bytes = match pretended() {
        Some(folder) => {
            std::fs::read(folder.join("latest.json")).map_err(|error| error.to_string())?
        }
        None => crate::links::get(LATEST, ANSWER_BYTES)?.bytes,
    };
    let answer = serde_json::from_slice(&bytes);
    let answer: Value = answer.map_err(|_| tl("The site stopped answering.").to_owned())?;
    let found = Release::read(&answer, std::env::consts::OS);
    Ok(found.filter(|found| Some(found.version) > Version::this()))
}

/// Gets the installer, and keeps it only if it is what it should be.
fn fetch(installer: &Installer) -> Result<PathBuf, String> {
    let name = installer.address.rsplit('/').next().unwrap_or("new.msi");
    let bytes = match pretended() {
        Some(folder) => std::fs::read(folder.join(name)).map_err(|error| error.to_string())?,
        None => {
            crate::links::get_within(&installer.address, INSTALLER_BYTES, INSTALLER_WAIT)?.bytes
        }
    };
    if crate::spelling::sha256(&bytes) != installer.sha256 {
        return Err(tl("What came is not the installer, so it was not kept.").to_owned());
    }
    let failed = |error: std::io::Error| {
        fill(
            "The installer could not be saved: {error}",
            &[("error", &error.to_string())],
        )
    };
    let missing = || std::io::Error::from(std::io::ErrorKind::NotFound);
    let folder = folder().ok_or_else(missing).map_err(failed)?;
    std::fs::create_dir_all(&folder).map_err(failed)?;
    let file = folder.join(name);
    std::fs::write(&file, bytes).map_err(failed)?;
    Ok(file)
}

/// Where the installer and the copy that runs it are, for as long as it takes.
fn folder() -> Option<PathBuf> {
    Some(connect::local_folder()?.join("update"))
}

/// Whether this is the program that the Windows installer put in its place.
fn is_installed() -> bool {
    let installed = connect::installed_folder();
    let this = std::env::current_exe().ok();
    let this = this.as_deref().and_then(Path::parent);
    let whole = |folder: &Path| folder.canonicalize().ok();
    match (installed.as_deref().and_then(whole), this.and_then(whole)) {
        (Some(installed), Some(this)) => installed == this,
        _ => false,
    }
}

#[derive(Default)]
enum Stage {
    #[default]
    Nothing,
    Looking {
        answer: Receiver<Result<Option<Release>, String>>,
        /// The person is waiting for it, and is told also when there is none.
        is_asked: bool,
    },
    Found(Release),
    Getting(Release, Receiver<Result<PathBuf, String>>),
    /// Here and checked. It waits for the board to be left.
    Ready(Release, PathBuf),
}

#[derive(Default)]
pub struct Updates {
    stage: Stage,
    /// Once in a while is enough, also when it failed.
    looked: Option<Instant>,
    is_put_off: bool,
    /// Held as long as this window is open, so that another one knows.
    open: Option<File>,
}

impl Updates {
    pub fn new(is_alone: bool) -> Self {
        let mut updates = Self::default();
        if !is_alone && is_installed() {
            updates.open = hold_open();
            thread::spawn(tidy);
        }
        updates
    }
}

fn open_file() -> Option<File> {
    let folder = connect::local_folder()?;
    std::fs::create_dir_all(&folder).ok()?;
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    options.open(folder.join("open.lock")).ok()
}

fn hold_open() -> Option<File> {
    let file = open_file()?;
    file.try_lock_shared().ok()?;
    Some(file)
}

/// Whether another window of the installed program is open. Its file could
/// not be replaced then.
fn has_other_window(own: &mut Option<File>) -> bool {
    *own = None;
    let is_free = open_file().is_none_or(|file| file.try_lock().is_ok());
    *own = hold_open();
    !is_free
}

/// After an update: what was needed for it goes, and the AI apps get the new
/// program that reads boards.
fn tidy() {
    // The copy that installed may still be closing. Then it goes next time.
    if let Some(folder) = folder().filter(|folder| folder.is_dir()) {
        let _ = std::fs::remove_dir_all(folder);
    }
    if let Some(folder) = connect::installed_folder() {
        connect::remove_old(&folder);
    }
    connect::refresh_copy();
}

fn seconds_now() -> u64 {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    now.map_or(0, |now| now.as_secs())
}

impl App {
    /// Whether anything about new versions happens at all in this window.
    fn has_updates(&self) -> bool {
        !self.is_alone || pretended().is_some()
    }

    pub fn look_for_update(&mut self, ctx: &egui::Context, is_asked: bool) {
        if !self.has_updates() {
            return;
        }
        self.updates.is_put_off = false;
        if !matches!(self.updates.stage, Stage::Nothing | Stage::Found(_)) {
            return;
        }
        let (sender, answer) = channel();
        self.updates.looked = Some(Instant::now());
        self.updates.stage = Stage::Looking { answer, is_asked };
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = sender.send(latest());
            ctx.request_repaint();
        });
    }

    /// Looks once a day, and takes what came.
    pub fn keep_updates(&mut self, ctx: &egui::Context) {
        if !self.has_updates() {
            return;
        }
        let is_due = seconds_now().abs_diff(self.settings.update_looked) >= DAY;
        let has_waited = |at: Instant| at.elapsed().as_secs() >= DAY;
        if self.settings.update_looks == Some(true)
            && is_due
            && self.updates.looked.is_none_or(has_waited)
            && matches!(self.updates.stage, Stage::Nothing)
        {
            self.look_for_update(ctx, false);
        }
        match std::mem::take(&mut self.updates.stage) {
            Stage::Looking { answer, is_asked } => match answer.try_recv() {
                Err(TryRecvError::Empty) => {
                    self.updates.stage = Stage::Looking { answer, is_asked };
                }
                Err(TryRecvError::Disconnected) => {}
                Ok(Ok(found)) => {
                    self.settings.update_looked = seconds_now();
                    self.settings_changed = true;
                    match found {
                        Some(release) => self.updates.stage = Stage::Found(release),
                        None if is_asked => self.say(tl("You have the newest version.")),
                        None => {}
                    }
                }
                Ok(Err(error)) if is_asked => self.say(&error),
                // Nobody asked: without internet it just looks another time.
                Ok(Err(_)) => {}
            },
            Stage::Getting(release, file) => match file.try_recv() {
                Err(TryRecvError::Empty) => self.updates.stage = Stage::Getting(release, file),
                Err(TryRecvError::Disconnected) => self.updates.stage = Stage::Found(release),
                Ok(Ok(file)) => {
                    self.updates.stage = Stage::Ready(release, file);
                    self.finish_naming();
                    self.finish_writing(ctx);
                    self.leave_board(ctx, After::Update);
                }
                Ok(Err(error)) => {
                    self.say(&error);
                    self.updates.stage = Stage::Found(release);
                }
            },
            stage => self.updates.stage = stage,
        }
    }

    /// Offers the new version, or asks whether to look for them at all.
    pub fn update_bar(&mut self, ctx: &egui::Context) {
        if !self.has_updates() || self.updates.is_put_off || self.question.is_some() {
            return;
        }
        let asks = self.settings.update_looks.is_none();
        if matches!(self.updates.stage, Stage::Nothing | Stage::Looking { .. }) && !asks {
            return;
        }
        // Low, away from the toolbar and the starting screen, and over the
        // place of messages.
        let at = self.canvas_area.center_bottom() - vec2(0.0, 64.0);
        Area::new(Id::unique("update"))
            .order(Order::Foreground)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(at)
            .show(ctx, |ui| {
                theme::floating()
                    .inner_margin(10.0)
                    .show(ui, |ui| self.update_fields(ui));
            });
    }

    fn update_fields(&mut self, ui: &mut egui::Ui) {
        ui.set_max_width(520.0_f32.min(self.canvas_area.width() - 60.0));
        let main = |words: &str| egui::Button::new(words).fill(theme::accent().gamma_multiply(0.6));
        match &self.updates.stage {
            Stage::Nothing | Stage::Looking { .. } => {
                ui.label(tl("Look for new versions of BoardCraft once a day?"));
                let words = tl("It asks GitHub, and tells nothing about you or your boards.");
                ui.label(RichText::new(words).small().color(theme::faint()));
                ui.horizontal(|ui| {
                    let yes = ui.add(main(tl("Yes"))).clicked();
                    if yes || ui.button(tl("No")).clicked() {
                        self.settings.update_looks = Some(yes);
                        self.settings_changed = true;
                    }
                });
            }
            Stage::Found(release) | Stage::Ready(release, _) => {
                let release = release.clone();
                let version = release.version.to_string();
                let words = fill("BoardCraft {version} is out.", &[("version", &version)]);
                ui.label(RichText::new(words).strong());
                if !release.about.is_empty() {
                    ui.label(RichText::new(&release.about).color(theme::faint()));
                }
                let installer = release.installer.clone();
                let installer = installer.filter(|_| is_installed() || pretended().is_some());
                let page = format!("{RELEASES}/tag/v{version}");
                ui.horizontal(|ui| {
                    if let Some(installer) = installer {
                        let hint = tl("The window closes, and opens again with the same board.");
                        if ui.add(main(tl("Update"))).on_hover_text(hint).clicked() {
                            self.get_update(ui.ctx(), release, installer);
                        }
                        if ui.button(tl("What Is New")).clicked() {
                            self.open_link(&page);
                        }
                    } else if ui.add(main(tl("Open Its Page"))).clicked() {
                        self.open_link(&page);
                    }
                    if ui.button(tl("Not Now")).clicked() {
                        self.updates.is_put_off = true;
                    }
                });
            }
            Stage::Getting(release, _) => {
                let name = format!("BoardCraft {}", release.version);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(fill("Getting {name}…", &[("name", &name)]));
                });
            }
        }
    }

    fn get_update(&mut self, ctx: &egui::Context, release: Release, installer: Installer) {
        if matches!(self.updates.stage, Stage::Ready(..)) {
            self.finish_naming();
            self.finish_writing(ctx);
            self.leave_board(ctx, After::Update);
            return;
        }
        let (sender, file) = channel();
        self.updates.stage = Stage::Getting(release, file);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = sender.send(fetch(&installer));
            ctx.request_repaint();
        });
    }

    /// Hands over to the copy that installs, and closes.
    pub fn install_update(&mut self, ctx: &egui::Context) {
        let Stage::Ready(release, installer) = &self.updates.stage else {
            return;
        };
        if has_other_window(&mut self.updates.open) {
            self.say(tl("Close the other BoardCraft windows first."));
            return;
        }
        let board = self.doc.path.as_deref();
        match hand_over(installer, release.version, board) {
            Ok(()) => self.close(ctx),
            Err(error) => self.say(&fill(
                "The update could not be started: {error}",
                &[("error", &error.to_string())],
            )),
        }
    }

    /// Says how the update went, in the window that opens after it.
    pub fn tell_updated(&mut self, meant: &str) {
        let this = env!("CARGO_PKG_VERSION");
        if meant == this {
            self.say(&fill(
                "BoardCraft is now version {version}.",
                &[("version", this)],
            ));
        } else {
            self.say(tl("The update was not installed. BoardCraft is as it was."));
        }
    }
}

/// Starts a copy of this program that installs: the installer cannot replace
/// a program that is running.
fn hand_over(installer: &Path, version: Version, board: Option<&Path>) -> std::io::Result<()> {
    let this = std::env::current_exe()?;
    let copy = installer.with_file_name("installing.exe");
    std::fs::copy(&this, &copy)?;
    let mut program = Program::new(copy);
    program.arg(INSTALL).arg(installer).arg(&this);
    program.arg(version.to_string()).args(board);
    program.spawn().map(drop)
}

/// The whole work of that copy: `INSTALLER PROGRAM VERSION [BOARD]`.
pub fn install(mut words: impl Iterator<Item = std::ffi::OsString>) {
    let (Some(installer), Some(program), Some(version)) =
        (words.next(), words.next(), words.next())
    else {
        return;
    };
    let board = words.next();
    let program = PathBuf::from(program);
    replace(&program, CLOSING_WAIT, || {
        let mut run = Program::new("msiexec");
        run.arg("/i")
            .arg(&installer)
            .args(["/passive", "/norestart"]);
        run.status().is_ok_and(|status| status.success())
    });
    // Also when it failed: the program that was there still is.
    let mut open = Program::new(program);
    open.arg("--after-update").arg(version).args(board);
    if let Err(error) = open.spawn() {
        eprintln!("boardcraft: {error}");
    }
}

/// Runs the installer once nothing holds the program. An AI app may hold the
/// one that reads boards for days, so that one is moved out of the way.
fn replace(program: &Path, wait: Duration, install: impl FnOnce() -> bool) -> bool {
    let start = Instant::now();
    while !connect::is_free(program) {
        if start.elapsed() > wait {
            return false;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let reader = program.with_file_name(connect::PROGRAM);
    let moved = connect::move_aside(&reader);
    let is_done = install();
    if let Some(moved) = moved
        && !reader.exists()
    {
        let _ = std::fs::rename(moved, reader);
    }
    is_done
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answer(tag: &str) -> Value {
        json!({
            "tag_name": tag,
            "body": "\r\nMais rápido.\r\n\r\n## O que mudou",
            "assets": [
                { "name": "SHA256SUMS.txt", "digest": "sha256:00" },
                { "name": "boardcraft-0.4.0-windows-x64.msi", "digest": "sha256:ab",
                  "browser_download_url": "https://example.com/other.msi" },
            ],
        })
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        let version = |text| Version::read(text).unwrap();
        assert!(version("v0.10.0") > version("0.9.9"));
        assert!(version("1.0.0") > version("0.99.0"));
        assert_eq!(version("v0.3.2").to_string(), "0.3.2");
        for nonsense in ["", "v1.2", "1.2.3.4", "1.2.3-beta", "1.2.x"] {
            assert_eq!(Version::read(nonsense), None, "{nonsense}");
        }
        assert!(Version::this().is_some());
    }

    #[test]
    fn a_release_is_read() {
        let release = Release::read(&answer("v0.4.0"), "windows").unwrap();
        assert_eq!(release.version, Version([0, 4, 0]));
        assert_eq!(release.about, "Mais rápido.");
        let installer = release.installer.unwrap();
        assert_eq!(installer.sha256, "ab");
        // Only from our own page, whatever the answer says.
        assert_eq!(
            installer.address,
            "https://github.com/pedromf1999/BoardCraft/releases/download/v0.4.0/\
             boardcraft-0.4.0-windows-x64.msi"
        );
    }

    #[test]
    fn a_release_without_files_for_a_system_is_not_offered_there() {
        assert_eq!(Release::read(&answer("v0.4.0"), "macos"), None);
        assert_eq!(Release::read(&answer("v0.4.0"), "linux"), None);
        assert_eq!(Release::read(&answer("newest"), "windows"), None);
        assert_eq!(Release::read(&json!({}), "windows"), None);
    }

    /// `cargo test -p boardcraft github -- --ignored`
    #[test]
    #[ignore = "asks the internet"]
    fn github_answers_as_expected() {
        let answer = crate::links::get(LATEST, ANSWER_BYTES).unwrap().bytes;
        let answer: Value = serde_json::from_slice(&answer).unwrap();
        let release = Release::read(&answer, "windows").unwrap();
        println!("{release:?}");
        let file = fetch(&release.installer.unwrap()).unwrap();
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn the_reader_of_boards_comes_back_if_nothing_was_installed() {
        let folder = std::env::temp_dir().join("boardcraft-replace");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("boardcraft.exe");
        let reader = folder.join(connect::PROGRAM);
        std::fs::write(&program, "window").unwrap();
        std::fs::write(&reader, "old").unwrap();

        assert!(!replace(&program, Duration::ZERO, || false));
        assert_eq!(std::fs::read(&reader).unwrap(), b"old");

        let is_done = replace(&program, Duration::ZERO, || {
            std::fs::write(&reader, "new").is_ok()
        });
        assert!(is_done);
        assert_eq!(std::fs::read(&reader).unwrap(), b"new");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
