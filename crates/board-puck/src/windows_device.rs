//! Reads the device through the part of Windows that is made for modern
//! programs. It watches for devices itself, so nothing is asked over and
//! over.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

use windows::Devices::Enumeration::{DeviceInformation, DeviceInformationUpdate, DeviceWatcher};
use windows::Devices::HumanInterfaceDevice::{HidDevice, HidInputReportReceivedEventArgs};
use windows::Foundation::TypedEventHandler;
use windows::Storage::FileAccessMode;
use windows::Storage::Streams::DataReader;
use windows_core::{HSTRING, Result};

use crate::{Status, Teller};

/// What every 3D mouse says it is: a controller with many axes.
const DESKTOP: u16 = 0x01;
const MANY_AXES: u16 = 0x08;
/// 3Dconnexion, and Logitech, which made them before.
const MAKERS: [u16; 2] = [0x256f, 0x046d];
/// A device that is refused may only be taken for a moment.
const TRY_AGAIN: Duration = Duration::from_secs(3);

enum Word {
    Came(HSTRING, String),
    Went(HSTRING),
    Stop,
}

pub struct Watch {
    words: Sender<Word>,
    watcher: DeviceWatcher,
}

impl Watch {
    pub fn start(teller: Teller) -> Option<Self> {
        let (words, heard) = channel();
        let watcher = watch(&words).ok()?;
        let thread = thread::Builder::new().name("puck".to_owned());
        thread.spawn(move || listen(&heard, &teller)).ok()?;
        watcher.Start().ok()?;
        Some(Self { words, watcher })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // Neither can fail in a way that matters: it all goes away.
        let _ = self.watcher.Stop();
        let _ = self.words.send(Word::Stop);
    }
}

fn watch(words: &Sender<Word>) -> Result<DeviceWatcher> {
    let which = HidDevice::GetDeviceSelector(DESKTOP, MANY_AXES)?;
    let watcher = DeviceInformation::CreateWatcherAqsFilter(&which)?;
    let came = words.clone();
    watcher.Added(&TypedEventHandler::new(
        move |_, device: windows_core::Ref<'_, DeviceInformation>| {
            let device = device.ok()?;
            let name = device.Name().unwrap_or_default().to_string();
            let _ = came.send(Word::Came(device.Id()?, name));
            Ok(())
        },
    ))?;
    let went = words.clone();
    watcher.Removed(&TypedEventHandler::new(
        move |_, device: windows_core::Ref<'_, DeviceInformationUpdate>| {
            let _ = went.send(Word::Went(device.ok()?.Id()?));
            Ok(())
        },
    ))?;
    Ok(watcher)
}

struct Found {
    name: String,
    /// `None` while Windows does not let it be read.
    device: Option<HidDevice>,
}

fn listen(heard: &Receiver<Word>, teller: &Teller) {
    let mut found: HashMap<String, Found> = HashMap::new();
    loop {
        let is_refused = found.values().any(|found| found.device.is_none());
        let word = if is_refused {
            heard.recv_timeout(TRY_AGAIN)
        } else {
            heard.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match word {
            Ok(Word::Came(id, name)) => {
                let device = open(&id, teller).ok();
                // Another maker's: not one of these.
                let is_other = device.as_ref().is_some_and(|device| {
                    let maker = device.VendorId().unwrap_or_default();
                    !MAKERS.contains(&maker)
                });
                if !is_other {
                    found.insert(id.to_string(), Found { name, device });
                }
            }
            Ok(Word::Went(id)) => {
                if let Some(Some(device)) = found.remove(&id.to_string()).map(|it| it.device) {
                    let _ = device.Close();
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                for (id, found) in &mut found {
                    if found.device.is_none() {
                        found.device = open(&HSTRING::from(id), teller).ok();
                    }
                }
            }
            Ok(Word::Stop) | Err(RecvTimeoutError::Disconnected) => break,
        }
        let ready = found.values().find(|found| found.device.is_some());
        teller.status(match ready {
            Some(ready) => Status::Ready(ready.name.clone()),
            None if found.is_empty() => Status::NotPluggedIn,
            None => Status::Refused,
        });
    }
    for device in found.into_values().filter_map(|found| found.device) {
        let _ = device.Close();
    }
}

fn open(id: &HSTRING, teller: &Teller) -> Result<HidDevice> {
    let device = HidDevice::FromIdAsync(id, FileAccessMode::Read)?.join()?;
    let maker = device.VendorId()?;
    if MAKERS.contains(&maker) {
        let teller = teller.clone();
        device.InputReportReceived(&TypedEventHandler::new(
            move |_, report: windows_core::Ref<'_, HidInputReportReceivedEventArgs>| {
                teller.report(&bytes(report.ok()?)?);
                Ok(())
            },
        ))?;
    }
    Ok(device)
}

fn bytes(report: &HidInputReportReceivedEventArgs) -> Result<Vec<u8>> {
    let data = report.Report()?.Data()?;
    let mut bytes = vec![0; data.Length()? as usize];
    DataReader::FromBuffer(&data)?.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Goes the same way with whatever controls the volume on this
    /// computer, because most have no 3D mouse. It only opens it.
    #[test]
    #[ignore = "depends on what is plugged in"]
    fn windows_gives_devices_this_way() {
        const CONSUMER: u16 = 0x0c;
        let which = HidDevice::GetDeviceSelector(CONSUMER, 1).unwrap();
        let all = DeviceInformation::FindAllAsyncAqsFilter(&which).unwrap();
        let all = all.join().unwrap();
        println!("{} devices", all.Size().unwrap());
        for device in all {
            let opened = HidDevice::FromIdAsync(&device.Id().unwrap(), FileAccessMode::Read);
            let opened = opened.and_then(|asked| asked.join());
            let handler = TypedEventHandler::new(
                move |_, report: windows_core::Ref<'_, HidInputReportReceivedEventArgs>| {
                    bytes(report.ok()?).map(|_| ())
                },
            );
            let listens = opened
                .as_ref()
                .map(|device| device.InputReportReceived(&handler).is_ok());
            println!("{}: {listens:?}", device.Name().unwrap());
        }
    }
}
