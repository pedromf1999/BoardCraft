//! Whether a touch on the screen is a finger or a pen, and which end of the
//! pen. The window library only says where it touches and how hard.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tip {
    #[default]
    Finger,
    Pen,
    /// A pen with the button on its side held down.
    PenWithButton,
    /// The other end of a pen.
    Eraser,
}

/// What this computer has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Screens {
    pub touch: bool,
    pub pen: bool,
}

/// What touches the screen, by the number the window library gives it.
/// `None` when the system does not say.
#[cfg(windows)]
pub fn tip(id: u64) -> Option<Tip> {
    use windows::Devices::Input::PointerDeviceType;
    use windows::UI::Input::PointerPoint;

    let point = PointerPoint::GetCurrentPoint(u32::try_from(id).ok()?).ok()?;
    let kind = point.PointerDevice().ok()?.PointerDeviceType().ok()?;
    if kind != PointerDeviceType::Pen {
        return Some(Tip::Finger);
    }
    let about = point.Properties().ok()?;
    let is_on = |answer: windows::core::Result<bool>| answer.unwrap_or(false);
    Some(if is_on(about.IsEraser()) || is_on(about.IsInverted()) {
        Tip::Eraser
    } else if is_on(about.IsBarrelButtonPressed()) {
        Tip::PenWithButton
    } else {
        Tip::Pen
    })
}

#[cfg(not(windows))]
pub fn tip(_id: u64) -> Option<Tip> {
    None
}

#[cfg(windows)]
pub fn screens() -> Screens {
    use windows::Devices::Input::{PointerDevice, PointerDeviceType};

    let mut screens = Screens::default();
    for device in PointerDevice::GetPointerDevices().into_iter().flatten() {
        match device.PointerDeviceType() {
            Ok(PointerDeviceType::Touch) => screens.touch = true,
            Ok(PointerDeviceType::Pen) => screens.pen = true,
            _ => {}
        }
    }
    screens
}

#[cfg(not(windows))]
pub fn screens() -> Screens {
    Screens::default()
}

/// Without word from the system: hardly any screen measures how hard a
/// finger presses. They say nothing, or always the middle.
pub fn guess(force: Option<f32>) -> Tip {
    match force {
        Some(force) if (force - 0.5).abs() > 0.001 => Tip::Pen,
        _ => Tip::Finger,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_touch_that_is_not_there_is_nothing() {
        // The system is really asked, and must say no in good order.
        assert_eq!(tip(4_000_000), None);
        assert_eq!(tip(u64::MAX), None);
        println!("{:?}", screens());
    }

    #[test]
    fn only_a_pen_presses_more_or_less() {
        assert_eq!(guess(None), Tip::Finger);
        assert_eq!(guess(Some(0.5)), Tip::Finger);
        assert_eq!(guess(Some(0.21)), Tip::Pen);
    }
}
