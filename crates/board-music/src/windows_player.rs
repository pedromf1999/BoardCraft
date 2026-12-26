//! Asks Windows, which knows every player that shows itself when the volume
//! keys are pressed: a music program, or a video in the browser.

use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionMediaProperties as About,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::DataReader;
use windows_core::Result;

use crate::{Cover, Now, Order, Place, Song};

/// Windows counts time in tenths of a millionth of a second.
const TICKS: f64 = 10_000_000.0;
/// From 1601, where Windows starts counting, to 1970, in seconds.
const TO_1970: f64 = 11_644_473_600.0;
/// Larger covers than this are left out, in bytes.
const LARGEST_COVER: u64 = 20_000_000;
/// The name of a new song often comes before its cover, so the cover is
/// read again this many times.
const COVER_TRIES: u32 = 4;

#[derive(Default)]
pub struct System {
    manager: Option<Manager>,
    /// The session the last answer was about, which orders go to.
    session: Option<Session>,
    cover: LastCover,
    place: Option<LastPlace>,
    /// Only this player, for a test that must not touch any other.
    only: Option<String>,
}

/// What a player said of its place, and what was made of it. The same words
/// have to give the same place, or the window would draw itself for nothing.
struct LastPlace {
    said: (i64, i64),
    place: Place,
}

#[derive(Default)]
struct LastCover {
    song: [String; 3],
    tries: u32,
    bytes: Vec<u8>,
    cover: Option<Arc<Cover>>,
}

impl System {
    pub fn now(&mut self) -> Now {
        if self.manager.is_none() {
            match Manager::RequestAsync().and_then(|asked| asked.join()) {
                Ok(manager) => self.manager = Some(manager),
                Err(_) => return Now::Unavailable,
            }
        }
        self.session = self.choose();
        // A player may go away while it is being asked.
        let song = self.session.clone().map(|session| self.song(&session));
        match song {
            Some(Ok(Some(song))) => Now::Song(song),
            _ => Now::Nothing,
        }
    }

    pub fn order(&mut self, order: Order) {
        let Some(session) = &self.session else {
            return;
        };
        let asked = match order {
            Order::PlayOrPause => session.TryTogglePlayPauseAsync(),
            Order::Next => session.TrySkipNextAsync(),
            Order::Previous => session.TrySkipPreviousAsync(),
            Order::GoTo(seconds) => session.TryChangePlaybackPositionAsync(ticks(seconds)),
        };
        // One that does not listen stays as it is, and that is what the
        // next answer shows.
        let _ = asked.and_then(|asked| asked.join());
    }

    fn choose(&self) -> Option<Session> {
        let sessions = self.manager.as_ref()?.GetSessions().ok()?;
        let mut best: Option<(u8, Session)> = None;
        for session in sessions {
            let Ok(player) = session.SourceAppUserModelId() else {
                continue;
            };
            let player = player.to_string_lossy();
            if self.only.as_ref().is_some_and(|only| *only != player) {
                continue;
            }
            let status = session
                .GetPlaybackInfo()
                .and_then(|info| info.PlaybackStatus());
            let rank = rank(&player, status == Ok(Status::Playing));
            if best.as_ref().is_none_or(|(other, _)| rank > *other) {
                best = Some((rank, session));
            }
        }
        best.map(|(_, session)| session)
    }

    fn song(&mut self, session: &Session) -> Result<Option<Song>> {
        let about = session.TryGetMediaPropertiesAsync()?.join()?;
        let title = about.Title()?.to_string_lossy();
        if title.trim().is_empty() {
            return Ok(None);
        }
        let artist = about.Artist()?.to_string_lossy();
        let info = session.GetPlaybackInfo()?;
        let controls = info.Controls()?;
        let times = session.GetTimelineProperties()?;
        let start = times.StartTime()?.Duration;
        let length = (times.EndTime()?.Duration - start) as f64 / TICKS;
        let length = (length > 0.0).then_some(length);
        let seconds = (times.Position()?.Duration - start) as f64 / TICKS;
        let told = times.LastUpdatedTime()?.UniversalTime;
        let song = [
            title.clone(),
            artist.clone(),
            about.AlbumTitle()?.to_string_lossy(),
        ];
        Ok(Some(Song {
            cover: self.cover.of(song, &about),
            title,
            artist,
            length,
            place: self.place(seconds, times.Position()?.Duration, told),
            is_playing: info.PlaybackStatus()? == Status::Playing,
            has_next: controls.IsNextEnabled()?,
            has_previous: controls.IsPreviousEnabled()?,
            can_go_to: length.is_some() && controls.IsPlaybackPositionEnabled()?,
        }))
    }

    fn place(&mut self, seconds: f64, position: i64, told: i64) -> Place {
        let said = (position, told);
        match &self.place {
            Some(last) if last.said == said => last.place,
            _ => {
                let place = place(seconds, told);
                self.place = Some(LastPlace { said, place });
                place
            }
        }
    }
}

/// The music program that plays wins, then anything that plays, then that
/// program while it waits. The last is whatever else is there.
fn rank(player: &str, is_playing: bool) -> u8 {
    let is_music = player.to_ascii_lowercase().contains("spotify");
    match (is_playing, is_music) {
        (true, true) => 3,
        (true, false) => 2,
        (false, true) => 1,
        (false, false) => 0,
    }
}

fn ticks(seconds: f64) -> i64 {
    (seconds.max(0.0) * TICKS) as i64
}

/// Where in the song it is, told now.
fn place_now(seconds: f64) -> Place {
    Place {
        seconds,
        told: Instant::now(),
    }
}

/// When the player last said where it is comes as the time of day; the
/// clock that never goes back is what the window counts with.
fn place(seconds: f64, told: i64) -> Place {
    let since_1970 = told as f64 / TICKS - TO_1970;
    let told = Duration::try_from_secs_f64(since_1970)
        .ok()
        .and_then(|since| SystemTime::UNIX_EPOCH.checked_add(since))
        .and_then(|told| SystemTime::now().duration_since(told).ok())
        .and_then(|ago| Instant::now().checked_sub(ago));
    told.map_or_else(|| place_now(seconds), |told| Place { seconds, told })
}

impl LastCover {
    fn of(&mut self, song: [String; 3], about: &About) -> Option<Arc<Cover>> {
        if self.song != song {
            // The last cover stays until the new one is there.
            self.song = song;
            self.tries = COVER_TRIES;
        }
        if self.tries > 0 {
            self.tries -= 1;
            match read_cover(about) {
                Some(bytes) if bytes != self.bytes => {
                    self.cover = Cover::read(&bytes).map(Arc::new);
                    self.bytes = bytes;
                }
                Some(_) => {}
                // It has none, or not yet.
                None if self.tries == 0 => {
                    *self = Self {
                        song: std::mem::take(&mut self.song),
                        ..Self::default()
                    }
                }
                None => {}
            }
        }
        self.cover.clone()
    }
}

fn read_cover(about: &About) -> Option<Vec<u8>> {
    let stream = about.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > LARGEST_COVER {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    let count = reader.LoadAsync(size as u32).ok()?.join().ok()?;
    let mut bytes = vec![0; count as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use windows::Media::Core::MediaSource;
    use windows::Media::MediaPlaybackType;
    use windows::Media::Playback::{MediaPlaybackItem, MediaPlaybackList, MediaPlayer};
    use windows::Storage::Streams::{
        DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference,
    };
    use windows_core::HSTRING;

    use super::*;

    #[test]
    fn the_music_program_comes_before_a_video() {
        let program = "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify";
        assert!(rank(program, true) > rank("Chrome", true));
        assert!(rank("Chrome", true) > rank(program, false));
        assert!(rank(program, false) > rank("Chrome", false));
    }

    #[test]
    fn a_time_of_windows_is_read() {
        let ago = SystemTime::now() - Duration::from_secs(3);
        let since_1970 = ago.duration_since(SystemTime::UNIX_EPOCH).unwrap();
        let told = ((since_1970.as_secs_f64() + TO_1970) * TICKS) as i64;
        let elapsed = place(10.0, told).told.elapsed().as_secs_f64();
        assert!((elapsed - 3.0).abs() < 0.1, "{elapsed}");
        // Some players never say when.
        assert!(place(10.0, 0).told.elapsed() < Duration::from_secs(1));
    }

    /// Two minutes of silence, as a sound file.
    fn silence() -> Vec<u8> {
        const RATE: u32 = 8000;
        let length = RATE * 120;
        let mut file = Vec::new();
        file.write_all(b"RIFF").unwrap();
        file.extend((36 + length).to_le_bytes());
        file.extend(b"WAVEfmt ");
        file.extend(16u32.to_le_bytes());
        file.extend([1, 0, 1, 0]);
        file.extend(RATE.to_le_bytes());
        file.extend(RATE.to_le_bytes());
        file.extend([1, 0, 8, 0]);
        file.extend(b"data");
        file.extend(length.to_le_bytes());
        file.resize(file.len() + length as usize, 128);
        file
    }

    fn stream(bytes: &[u8]) -> InMemoryRandomAccessStream {
        let stream = InMemoryRandomAccessStream::new().unwrap();
        let writer = DataWriter::CreateDataWriter(&stream).unwrap();
        writer.WriteBytes(bytes).unwrap();
        writer.StoreAsync().unwrap().join().unwrap();
        writer.DetachStream().unwrap();
        stream.Seek(0).unwrap();
        stream
    }

    fn song(title: &str, cover: &[u8]) -> MediaPlaybackItem {
        let kind = HSTRING::from("audio/wav");
        let source = MediaSource::CreateFromStream(&stream(&silence()), &kind).unwrap();
        let item = MediaPlaybackItem::Create(&source).unwrap();
        let about = item.GetDisplayProperties().unwrap();
        about.SetType(MediaPlaybackType::Music).unwrap();
        let music = about.MusicProperties().unwrap();
        music.SetTitle(&HSTRING::from(title)).unwrap();
        music.SetArtist(&HSTRING::from("Nobody")).unwrap();
        let cover = RandomAccessStreamReference::CreateFromStream(&stream(cover)).unwrap();
        about.SetThumbnail(&cover).unwrap();
        item.ApplyDisplayProperties(&about).unwrap();
        item
    }

    fn png(color: [u8; 3]) -> Vec<u8> {
        let mut file = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(64, 64, image::Rgb(color))
            .write_to(&mut file, image::ImageFormat::Png)
            .unwrap();
        file.into_inner()
    }

    /// Asks until the answer is the right one.
    fn wait(system: &mut System, what: &str, is_right: impl Fn(&Song) -> bool) -> Song {
        let start = Instant::now();
        loop {
            let now = system.now();
            match now {
                Now::Song(song) if is_right(&song) => return song,
                _ if start.elapsed() > Duration::from_secs(8) => panic!("{what}: {now:?}"),
                _ => std::thread::sleep(Duration::from_millis(100)),
            }
        }
    }

    /// Plays silence in a player of its own and steers only that one. It
    /// needs a computer with sound.
    #[test]
    #[ignore = "it shows a player of silence in Windows for a few seconds"]
    fn a_real_player_is_seen_and_steered() {
        let list = MediaPlaybackList::new().unwrap();
        for (title, color) in [("One", [200, 40, 90]), ("Two", [40, 90, 200])] {
            list.Items()
                .unwrap()
                .Append(&song(title, &png(color)))
                .unwrap();
        }
        let player = MediaPlayer::new().unwrap();
        player.SetIsMuted(true).unwrap();
        player.SetSource(&list).unwrap();

        let mut system = System::default();
        assert_ne!(system.now(), Now::Unavailable);
        let players = |system: &System| -> Vec<String> {
            let sessions = system.manager.as_ref().unwrap().GetSessions().unwrap();
            sessions
                .into_iter()
                .filter_map(|session| Some(session.SourceAppUserModelId().ok()?.to_string_lossy()))
                .collect()
        };
        let before = players(&system);
        player.Play().unwrap();
        let start = Instant::now();
        while system.only.is_none() {
            assert!(start.elapsed() < Duration::from_secs(8), "it is not seen");
            std::thread::sleep(Duration::from_millis(100));
            system.only = players(&system).into_iter().find(|id| !before.contains(id));
        }

        let one = wait(&mut system, "the first song", |song| {
            song.title == "One" && song.is_playing && song.cover.is_some() && song.length.is_some()
        });
        assert_eq!(one.artist, "Nobody");
        assert_eq!(one.length.map(f64::round), Some(120.0));
        assert_eq!(one.cover.as_ref().unwrap().rgba[..3], [200, 40, 90]);
        assert!(one.has_next);

        if one.can_go_to {
            system.order(Order::GoTo(60.0));
            wait(&mut system, "gone to the middle", |song| {
                (58.0..70.0).contains(&song.seconds(Instant::now()))
            });
        }
        println!("can go to a place: {}", one.can_go_to);
        system.order(Order::PlayOrPause);
        let paused = wait(&mut system, "paused", |song| !song.is_playing);
        std::thread::sleep(Duration::from_millis(300));
        // Nothing changed, so the answer is the same.
        assert_eq!(system.now(), Now::Song(paused));
        system.order(Order::Next);
        let two = wait(&mut system, "the second song", |song| {
            song.title == "Two" && song.cover != one.cover
        });
        assert_eq!(two.cover.unwrap().rgba[..3], [40, 90, 200]);
        system.order(Order::Previous);
        wait(&mut system, "the first song again", |song| {
            song.title == "One"
        });
        let start = Instant::now();
        for _ in 0..20 {
            system.now();
        }
        println!("one answer takes {:?}", start.elapsed() / 20);
        player.Close().unwrap();
    }
}
