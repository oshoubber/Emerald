//! Basilisk V3 Pro mouse controls. Razer's model-specific manual shows the
//! Low Power Mode range. Freenapse #9 records its getter on cable and dock.
//! OpenSnek's USB profile spec maps all three wheel settings to the active bank.
//! https://dl.razerzone.com/master-guides/RazerSynapse3/BASILISKV3PRO-00000170-es.pdf#page=25
//! https://github.com/MatthewSaintBull/freenapse/issues/9
//! https://github.com/MatthewSaintBull/freenapse/blob/main/FEATURES.md#power-synapse-power-tab
//! https://github.com/gh123man/OpenSnek/blob/main/docs/protocol/USB_PROFILE_CRUD_SPEC.md

use super::{Reply, Session};
use crate::model::{Change, Reading, ScrollMode};

const POWER_CLASS: u8 = 0x07;
const SET_THRESHOLD: u8 = 0x01;
const SCROLL_CLASS: u8 = 0x02;
const SET_SCROLL_MODE: u8 = 0x14;
const SET_SCROLL_ACCELERATION: u8 = 0x16;
const SET_SMART_REEL: u8 = 0x17;
const GET: u8 = 0x80;

fn threshold_percent(raw: u8) -> u8 {
    ((u16::from(raw) * 100 + 127) / 255) as u8
}

fn threshold_wire_value(percent: u8) -> Result<u8, String> {
    if !(5..=100).contains(&percent) {
        return Err("Low Power Mode threshold must be between 5% and 100%.".into());
    }
    Ok((u16::from(percent) * 255 / 100) as u8)
}

fn threshold(session: &Session) -> Result<u8, String> {
    let reply = session.send(POWER_CLASS, GET | SET_THRESHOLD, &[0])?;
    let percent = threshold_percent(reply[8]);
    if percent < 5 {
        return Err("Invalid Low Power Mode threshold reading.".into());
    }
    Ok(percent)
}

fn scroll_flag(reply: &Reply, profile: u8) -> Result<bool, String> {
    if reply[8] == profile {
        match reply[9] {
            0 => return Ok(false),
            1 => return Ok(true),
            _ => {}
        }
    }
    Err("Invalid scroll wheel setting for the active mouse profile.".into())
}

fn scroll(session: &Session, profile: u8, setter: u8) -> Result<bool, String> {
    let reply = session.send(SCROLL_CLASS, GET | setter, &[profile, 0])?;
    scroll_flag(&reply, profile)
}

pub(super) fn read(session: &Session, value: &mut Reading) {
    value.low_power_threshold = threshold(session).ok();
    if let Ok(profile) = session.active_profile() {
        value.scroll_mode = scroll(session, profile, SET_SCROLL_MODE)
            .ok()
            .map(|free_spin| {
                if free_spin {
                    ScrollMode::FreeSpin
                } else {
                    ScrollMode::Tactile
                }
            });
        value.smart_reel = scroll(session, profile, SET_SMART_REEL).ok();
        value.scroll_acceleration = scroll(session, profile, SET_SCROLL_ACCELERATION).ok();
    }
}

pub(super) fn set_threshold(session: &Session, percent: u8) -> Result<(), String> {
    let raw = threshold_wire_value(percent)?;
    if threshold(session)? == percent {
        return Ok(());
    }
    session.send(POWER_CLASS, SET_THRESHOLD, &[raw])?;
    if threshold(session)? != percent {
        return Err("The mouse did not confirm the Low Power Mode threshold.".into());
    }
    Ok(())
}

pub(super) fn set_scroll(session: &Session, change: &Change) -> Result<(), String> {
    let (setter, enabled) = match *change {
        Change::ScrollMode(mode) => (SET_SCROLL_MODE, mode == ScrollMode::FreeSpin),
        Change::SmartReel(enabled) => (SET_SMART_REEL, enabled),
        Change::ScrollAcceleration(enabled) => (SET_SCROLL_ACCELERATION, enabled),
        _ => return Err("Unsupported scroll wheel setting.".into()),
    };
    let profile = session.active_profile()?;
    if scroll(session, profile, setter)? == enabled {
        return Ok(());
    }
    if session.active_profile()? != profile {
        return Err("The active mouse profile changed. Refresh and try again.".into());
    }
    session.send(SCROLL_CLASS, setter, &[profile, u8::from(enabled)])?;
    if scroll(session, profile, setter)? != enabled {
        return Err("The mouse did not confirm the scroll wheel setting.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_power_threshold_uses_full_vendor_range() {
        assert!(threshold_wire_value(4).is_err());
        assert!(threshold_wire_value(101).is_err());
        assert_eq!(threshold_wire_value(5), Ok(0x0c));
        assert_eq!(threshold_wire_value(30), Ok(0x4c));
        assert_eq!(threshold_wire_value(100), Ok(0xff));
        assert_eq!(threshold_percent(0x4d), 30);
        for percent in 5..=100 {
            assert_eq!(
                threshold_percent(threshold_wire_value(percent).unwrap()),
                percent
            );
        }
    }

    #[test]
    fn scroll_readback_requires_matching_profile_and_known_state() {
        let mut reply = [0; 90];
        reply[8] = 3;
        assert_eq!(scroll_flag(&reply, 3), Ok(false));
        reply[9] = 1;
        assert_eq!(scroll_flag(&reply, 3), Ok(true));
        assert!(scroll_flag(&reply, 2).is_err());
        reply[9] = 2;
        assert!(scroll_flag(&reply, 3).is_err());
    }
}
