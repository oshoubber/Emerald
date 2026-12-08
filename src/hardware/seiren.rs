//! Seiren V3 Chroma device controls, profile 1 on report 7.
//! Command numbers and field layouts from Synapse 4 product 1391 middleware
//! (v1.0.5, Camy protocol 2.5). No Razer library or audio stream is opened.
use super::{HidHandle, razer_payload};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gain {
    Off,
    Limiter,
    Auto,
}

impl Gain {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Limiter => "Gain limiter",
            Self::Auto => "Automatic gain",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MicState {
    pub high_pass: Option<bool>,
    pub gain_mode: Option<Gain>,
    pub noise_gate: Option<bool>,
    pub peak_led: Option<bool>,
    pub mic_led: Option<bool>,
    pub headphone_led: Option<bool>,
    pub mute_led: Option<bool>,
    pub multi_tap: Option<bool>,
    pub headphone_dial: Option<bool>,
    pub radio_eq: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MicSetting {
    HighPass(bool),
    GainMode(Gain),
    NoiseGate(bool),
    PeakLed(bool),
    MicLed(bool),
    HeadphoneLed(bool),
    MuteLed(bool),
    MultiTap(bool),
    HeadphoneDial(bool),
    RadioEq(bool),
}

impl MicSetting {
    pub fn field(self) -> &'static str {
        match self {
            Self::HighPass(_) => "High-pass filter",
            Self::GainMode(_) => "Gain control",
            Self::NoiseGate(_) => "Noise gate",
            Self::PeakLed(_) => "Peaking indicator",
            Self::MicLed(_) => "Mic gain indicator",
            Self::HeadphoneLed(_) => "Headphone indicator",
            Self::MuteLed(_) => "Mute indicator",
            Self::MultiTap(_) => "Multifunction tap sensor",
            Self::HeadphoneDial(_) => "Front dial",
            Self::RadioEq(_) => "Radio voice EQ",
        }
    }

    pub fn describe(self) -> String {
        let value = match self {
            Self::GainMode(mode) => mode.label(),
            Self::HeadphoneDial(headphones) => {
                if headphones {
                    "Headphone volume"
                } else {
                    "Mic gain"
                }
            }
            Self::HighPass(on)
            | Self::NoiseGate(on)
            | Self::PeakLed(on)
            | Self::MicLed(on)
            | Self::HeadphoneLed(on)
            | Self::MuteLed(on)
            | Self::MultiTap(on)
            | Self::RadioEq(on) => {
                if on {
                    "On"
                } else {
                    "Off"
                }
            }
        };
        format!("{} · {}", self.field(), value)
    }

    pub fn preview(self, v: &mut MicState) {
        match self {
            Self::HighPass(on) => v.high_pass = Some(on),
            Self::GainMode(mode) => v.gain_mode = Some(mode),
            Self::NoiseGate(on) => v.noise_gate = Some(on),
            Self::PeakLed(on) => v.peak_led = Some(on),
            Self::MicLed(on) => v.mic_led = Some(on),
            Self::HeadphoneLed(on) => v.headphone_led = Some(on),
            Self::MuteLed(on) => v.mute_led = Some(on),
            Self::MultiTap(on) => v.multi_tap = Some(on),
            Self::HeadphoneDial(on) => v.headphone_dial = Some(on),
            Self::RadioEq(on) => v.radio_eq = Some(on),
        }
    }

    pub fn matches(self, v: &MicState) -> Option<bool> {
        Some(match self {
            Self::HighPass(on) => v.high_pass? == on,
            Self::GainMode(mode) => v.gain_mode? == mode,
            Self::NoiseGate(on) => v.noise_gate? == on,
            Self::PeakLed(on) => v.peak_led? == on,
            Self::MicLed(on) => v.mic_led? == on,
            Self::HeadphoneLed(on) => v.headphone_led? == on,
            Self::MuteLed(on) => v.mute_led? == on,
            Self::MultiTap(on) => v.multi_tap? == on,
            Self::HeadphoneDial(on) => v.headphone_dial? == on,
            Self::RadioEq(on) => v.radio_eq? == on,
        })
    }
}

// All getters echo the profile and, where applicable, a module selector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Switch {
    HighPass,
    Limiter,
    AutoGain,
    NoiseGate,
    Peak,
    Headphone,
    Mic,
    Mute,
    MultiTap,
    HeadphoneDial,
    RadioEq,
}

impl Switch {
    fn packet(self, value: Option<bool>) -> [u8; 90] {
        let state = u8::from(value.unwrap_or(false));
        let (class, cmd, args): (u8, u8, &[u8]) = match self {
            Self::HighPass => (8, 0x15, &[1, state]),
            Self::Limiter => (8, 0x16, &[1, 0, state]),
            Self::AutoGain => (8, 0x16, &[1, 1, state]),
            Self::NoiseGate => (8, 0x16, &[1, 2, state]),
            Self::Peak => (8, 0x14, &[1, state]),
            Self::Headphone => (15, 0x12, &[1, 0, state]),
            Self::Mic => (15, 0x12, &[1, 1, state]),
            Self::Mute => (15, 0x12, &[1, 3, state]),
            // Synapse's multifunction toggle addresses tap slot 0, function 1.
            Self::MultiTap if value.is_some() => (15, 0x13, &[1, 2 - state, 0, 1]),
            Self::MultiTap => (15, 0x13, &[1, 0, 0, 0]),
            Self::HeadphoneDial => (8, 0x18, &[1, state]),
            // Voice EQ uses preset 5 (MicBoost) or 0 (Default).
            Self::RadioEq => (8, 2, &[1, state * 5]),
        };
        razer_payload(
            0x52,
            class,
            cmd | if value.is_none() { 0x80 } else { 0 },
            args,
        )
    }

    fn decode(self, reply: &[u8]) -> Option<bool> {
        // Refuse unknown values, custom tap assignments and wrong selectors.
        // The HID transport has already checked status, header and checksum.
        let len = usize::from(*reply.get(5)?);
        let actual = reply.get(8..8 + len)?;
        [false, true].into_iter().find(|&on| {
            let expected = self.packet(Some(on));
            actual == &expected[8..8 + usize::from(expected[5])]
        })
    }

    fn read(self, handle: &HidHandle) -> Result<bool, String> {
        self.decode(&handle.exchange_seiren(self.packet(None))?)
            .ok_or_else(|| "Seiren returned an unknown setting or a different profile".into())
    }

    fn set(self, handle: &HidHandle, on: bool) -> Result<(), String> {
        if self.read(handle)? != on {
            handle.exchange_seiren(self.packet(Some(on)))?;
            if self.read(handle)? != on {
                return Err("Seiren did not retain this setting".into());
            }
        }
        Ok(())
    }
}

fn gain(handle: &HidHandle) -> Result<Gain, String> {
    match (
        Switch::Limiter.read(handle)?,
        Switch::AutoGain.read(handle)?,
    ) {
        (false, false) => Ok(Gain::Off),
        (true, false) => Ok(Gain::Limiter),
        (false, true) => Ok(Gain::Auto),
        (true, true) => Err("Seiren returned two gain modes".into()),
    }
}

fn gain_switch(mode: Gain) -> Option<Switch> {
    match mode {
        Gain::Off => None,
        Gain::Limiter => Some(Switch::Limiter),
        Gain::Auto => Some(Switch::AutoGain),
    }
}

pub(super) fn read(handle: &HidHandle) -> MicState {
    MicState {
        high_pass: Switch::HighPass.read(handle).ok(),
        gain_mode: gain(handle).ok(),
        noise_gate: Switch::NoiseGate.read(handle).ok(),
        peak_led: Switch::Peak.read(handle).ok(),
        mic_led: Switch::Mic.read(handle).ok(),
        headphone_led: Switch::Headphone.read(handle).ok(),
        mute_led: Switch::Mute.read(handle).ok(),
        multi_tap: Switch::MultiTap.read(handle).ok(),
        headphone_dial: Switch::HeadphoneDial.read(handle).ok(),
        radio_eq: Switch::RadioEq.read(handle).ok(),
    }
}

pub(super) fn apply(handle: &HidHandle, setting: MicSetting) -> Result<(), String> {
    match setting {
        MicSetting::HighPass(v) => Switch::HighPass.set(handle, v),
        MicSetting::NoiseGate(v) => Switch::NoiseGate.set(handle, v),
        MicSetting::PeakLed(v) => Switch::Peak.set(handle, v),
        MicSetting::MicLed(v) => Switch::Mic.set(handle, v),
        MicSetting::HeadphoneLed(v) => Switch::Headphone.set(handle, v),
        MicSetting::MuteLed(v) => Switch::Mute.set(handle, v),
        MicSetting::MultiTap(v) => Switch::MultiTap.set(handle, v),
        MicSetting::HeadphoneDial(v) => Switch::HeadphoneDial.set(handle, v),
        MicSetting::RadioEq(v) => Switch::RadioEq.set(handle, v),
        MicSetting::GainMode(mode) => {
            let previous = gain(handle)?;
            if previous == mode {
                return Ok(());
            }
            // The two modes are mutually exclusive. Never enable both.
            if let Some(old) = gain_switch(previous) {
                old.set(handle, false)?;
            }
            if let Some(new) = gain_switch(mode) {
                new.set(handle, true).map_err(|error| {
                    if previous == Gain::Off {
                        error
                    } else {
                        format!("{error}. The previous gain mode was disabled. Check the current setting before trying again")
                    }
                })?;
            }
            if gain(handle)? != mode {
                return Err("Seiren returned a different gain mode".into());
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_target_known_commands_and_refuse_malformed_values() {
        for (switch, class, cmd, args) in [
            (Switch::HighPass, 8, 0x15, &[1, 1][..]),
            (Switch::Limiter, 8, 0x16, &[1, 0, 1]),
            (Switch::AutoGain, 8, 0x16, &[1, 1, 1]),
            (Switch::NoiseGate, 8, 0x16, &[1, 2, 1]),
            (Switch::Peak, 8, 0x14, &[1, 1]),
            (Switch::Headphone, 15, 0x12, &[1, 0, 1]),
            (Switch::Mic, 15, 0x12, &[1, 1, 1]),
            (Switch::Mute, 15, 0x12, &[1, 3, 1]),
            (Switch::MultiTap, 15, 0x13, &[1, 1, 0, 1]),
            (Switch::HeadphoneDial, 8, 0x18, &[1, 1]),
            (Switch::RadioEq, 8, 0x02, &[1, 5]),
        ] {
            assert_eq!(switch.packet(None)[7], cmd | 0x80);
            let expected = razer_payload(0x52, class, cmd, args);
            assert_eq!(switch.packet(Some(true)), expected);
            assert_eq!(switch.decode(&expected), Some(true));
            assert_eq!(switch.decode(&switch.packet(Some(false))), Some(false));
            let mut wrong_profile = expected;
            wrong_profile[8] = 0;
            assert_eq!(switch.decode(&wrong_profile), None);
            assert_eq!(switch.decode(&expected[..9]), None);
        }
        assert_eq!(
            Switch::Limiter.decode(&Switch::NoiseGate.packet(Some(true))),
            None
        );
        let custom = razer_payload(0x52, 15, 0x93, &[1, 1, 0, 4]);
        assert_eq!(Switch::MultiTap.decode(&custom), None);
    }

    #[test]
    fn independent_changes_preserve_unknown_readings() {
        let mut state = MicState::default();
        let gain = MicSetting::GainMode(Gain::Auto);
        let peak = MicSetting::PeakLed(false);
        assert_eq!(gain.matches(&state), None);
        gain.preview(&mut state);
        assert_eq!(peak.matches(&state), None);
        peak.preview(&mut state);
        assert_eq!(gain.matches(&state), Some(true));
        assert_eq!(peak.matches(&state), Some(true));
        assert_eq!(
            MicSetting::GainMode(Gain::Limiter).matches(&state),
            Some(false)
        );
    }
}
