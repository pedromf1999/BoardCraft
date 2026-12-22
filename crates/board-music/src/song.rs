//! A song, and how far it is.

use std::io::Cursor;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Players tell where they are every few seconds. In between it is worked
/// out, but no further than this past what they said: one that has hung
/// must not seem to go on.
const LONGEST_GUESS: Duration = Duration::from_secs(10);
/// The side of a cover, in pixels.
const COVER_SIDE: u32 = 128;
/// A cover comes from another program: a larger one is not opened.
const LARGEST_COVER: u32 = 8192;

#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub cover: Option<Arc<Cover>>,
    /// In seconds, when it is known.
    pub length: Option<f64>,
    pub place: Place,
    pub is_playing: bool,
    pub has_next: bool,
    pub has_previous: bool,
    /// Whether the player lets others move it along the song.
    pub can_go_to: bool,
}

impl Song {
    /// How many seconds of it have played.
    pub fn seconds(&self, now: Instant) -> f64 {
        let since = now.saturating_duration_since(self.place.told);
        let guessed = if self.is_playing {
            since.min(LONGEST_GUESS).as_secs_f64()
        } else {
            0.0
        };
        let seconds = (self.place.seconds + guessed).max(0.0);
        self.length.map_or(seconds, |length| seconds.min(length))
    }
}

/// How far a song was, and when that was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub seconds: f64,
    pub told: Instant,
}

/// The picture of a song, ready to be shown.
#[derive(Debug, PartialEq, Eq)]
pub struct Cover {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

impl Cover {
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let mut reader = image::ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .ok()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(LARGEST_COVER);
        limits.max_image_height = Some(LARGEST_COVER);
        reader.limits(limits);
        let picture = reader.decode().ok()?;
        let small = if picture.width().max(picture.height()) > COVER_SIDE {
            let smooth = image::imageops::FilterType::Triangle;
            picture.resize(COVER_SIDE, COVER_SIDE, smooth)
        } else {
            picture
        };
        Some(Self {
            size: [small.width(), small.height()],
            rgba: small.into_rgba8().into_raw(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(is_playing: bool, told: Instant) -> Song {
        Song {
            title: "A song".to_owned(),
            artist: String::new(),
            cover: None,
            length: Some(200.0),
            place: Place {
                seconds: 60.0,
                told,
            },
            is_playing,
            has_next: true,
            has_previous: true,
            can_go_to: true,
        }
    }

    #[test]
    fn a_playing_song_goes_on_between_two_answers() {
        let told = Instant::now();
        let after = |seconds| told + Duration::from_secs(seconds);
        let playing = song(true, told);
        assert_eq!(playing.seconds(after(4)), 64.0);
        // A player that says nothing more has perhaps hung.
        assert_eq!(playing.seconds(after(60)), 70.0);
        assert_eq!(song(false, told).seconds(after(4)), 60.0);
    }

    #[test]
    fn a_song_does_not_go_past_its_end() {
        let told = Instant::now();
        let mut playing = song(true, told);
        playing.place.seconds = 198.0;
        assert_eq!(playing.seconds(told + Duration::from_secs(5)), 200.0);
    }

    #[test]
    fn a_cover_is_made_small_and_a_broken_one_is_none() {
        let picture = image::RgbImage::from_pixel(600, 300, image::Rgb([200, 40, 90]));
        let mut file = Cursor::new(Vec::new());
        picture
            .write_to(&mut file, image::ImageFormat::Png)
            .unwrap();
        let cover = Cover::read(file.get_ref()).unwrap();
        assert_eq!(cover.size, [128, 64]);
        assert_eq!(cover.rgba.len(), 128 * 64 * 4);
        assert_eq!(cover.rgba[..4], [200, 40, 90, 255]);
        assert_eq!(Cover::read(b"not a picture"), None);
        assert_eq!(Cover::read(&[]), None);
    }
}
