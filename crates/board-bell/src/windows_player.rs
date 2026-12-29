//! Windows plays the sound.

use std::sync::mpsc::Receiver;

use windows::Media::Core::MediaSource;
use windows::Media::Playback::{MediaPlayer, MediaPlayerAudioCategory};
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};
use windows_core::HSTRING;

use crate::{LONGEST, is_stopped};

/// Over and over, until it is stopped.
pub fn play(sound: &[u8], stopped: &Receiver<()>) -> windows_core::Result<()> {
    let player = started(sound, 1.0)?;
    is_stopped(stopped, LONGEST);
    player.Close()
}

fn started(sound: &[u8], volume: f64) -> windows_core::Result<MediaPlayer> {
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream)?;
    writer.WriteBytes(sound)?;
    writer.StoreAsync()?.join()?;
    writer.DetachStream()?;
    stream.Seek(0)?;
    let player = MediaPlayer::new()?;
    // It is no music: the keys for music and the players of music leave it
    // alone, and it is as loud as alerts are.
    player.CommandManager()?.SetIsEnabled(false)?;
    player.SetAudioCategory(MediaPlayerAudioCategory::Alerts)?;
    player.SetIsLoopingEnabled(true)?;
    player.SetVolume(volume)?;
    let kind = HSTRING::from("audio/wav");
    player.SetSource(&MediaSource::CreateFromStream(&stream, &kind)?)?;
    player.Play()?;
    Ok(player)
}

#[cfg(test)]
mod tests {
    use std::thread;
    use std::time::Duration;

    use windows::Media::Playback::MediaPlaybackState;

    use super::*;

    /// At no volume, and not on machines in the cloud: they have nothing to
    /// play it on.
    #[test]
    fn windows_plays_it() {
        if std::env::var_os("CI").is_some() {
            return;
        }
        let player = started(&crate::sound(), 0.0).unwrap();
        let session = player.PlaybackSession().unwrap();
        let plays = || {
            session.PlaybackState().unwrap() == MediaPlaybackState::Playing
                && session.Position().unwrap().Duration > 0
        };
        let has_played = (0..100).any(|_| {
            thread::sleep(Duration::from_millis(50));
            plays()
        });
        player.Close().unwrap();
        assert!(has_played);
    }
}
