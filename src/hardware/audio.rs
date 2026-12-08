use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use windows::Win32::Devices::FunctionDiscovery::{
    PKEY_Device_MatchingDeviceId, PKEY_Device_Parent,
};
use windows::Win32::Foundation::{BOOL, RPC_E_CHANGED_MODE};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    DEVICE_STATE, DEVICE_STATE_ACTIVE, DEVICE_STATE_DISABLED, EDataFlow,
    ENDPOINT_HARDWARE_SUPPORT_MUTE, ENDPOINT_HARDWARE_SUPPORT_VOLUME, IMMDevice,
    IMMDeviceEnumerator, MMDeviceEnumerator, PKEY_AudioEngine_DeviceFormat, WAVEFORMATEX, eCapture,
    eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED,
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, STGM_READ,
};
use windows::Win32::System::Variant::VT_BLOB;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::core::{BSTR, w};
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GETIDLIST_FILTER_ENUMERATOR, CM_GETIDLIST_FILTER_PRESENT, CM_Get_Device_ID_List_SizeW,
    CM_Get_Device_ID_ListW, CR_BUFFER_SMALL, CR_SUCCESS,
};
use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

const USB_ID: &str = "VID_1532&PID_056F";
const DEVICE_SETTINGS: &str = "ms-settings:sound-properties?endpointId=";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EndpointState {
    pub level: u8,
    pub muted: bool,
    pub hardware_level: bool,
    pub hardware_mute: bool,
    pub enabled_in_windows: bool,
    pub sample_rate_hz: Option<u32>,
    pub settings_uri: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SeirenAudioState {
    pub microphone: Option<EndpointState>,
    pub headphones: Option<EndpointState>,
    pub note: String,
}

#[derive(Default)]
struct EndpointIds {
    microphone: Option<String>,
    headphones: Option<String>,
}

thread_local! {
    // The device worker reads and writes on the same thread.
    static LAST_READ_IDS: RefCell<EndpointIds> = RefCell::new(EndpointIds::default());
}

impl EndpointIds {
    fn verify(&self, flow: EDataFlow, actual: &str) -> Result<(), String> {
        let expected = if flow == eCapture {
            self.microphone.as_deref()
        } else {
            self.headphones.as_deref()
        };
        match expected {
            Some(id) if id == actual => Ok(()),
            Some(_) => Err("The Seiren V3 Chroma audio endpoint changed. Wait for the audio controls to update before applying changes.".into()),
            None => Err("Wait for the Seiren V3 Chroma audio controls to become available before applying changes.".into()),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum SeirenAudioSetting {
    MicrophoneLevel(u8),
    MicrophoneMute(bool),
    HeadphoneLevel(u8),
    HeadphoneMute(bool),
}

impl SeirenAudioSetting {
    pub fn field(self) -> &'static str {
        match self {
            Self::MicrophoneLevel(_) => "Microphone level",
            Self::MicrophoneMute(_) => "Microphone mute",
            Self::HeadphoneLevel(_) => "Headphone volume",
            Self::HeadphoneMute(_) => "Headphone mute",
        }
    }

    pub fn valid(self) -> bool {
        match self {
            Self::MicrophoneLevel(level) | Self::HeadphoneLevel(level) => level <= 100,
            Self::MicrophoneMute(_) | Self::HeadphoneMute(_) => true,
        }
    }

    pub fn describe(self) -> String {
        match self {
            Self::MicrophoneLevel(level) | Self::HeadphoneLevel(level) => {
                format!("{} {level}%", self.field())
            }
            Self::MicrophoneMute(muted) | Self::HeadphoneMute(muted) => {
                let state = if muted { "on" } else { "off" };
                format!("{} {state}", self.field())
            }
        }
    }

    pub fn matches(self, state: &SeirenAudioState) -> Option<bool> {
        let endpoint = if self.flow() == eCapture {
            state.microphone.as_ref()?
        } else {
            state.headphones.as_ref()?
        };
        Some(match self {
            Self::MicrophoneLevel(level) | Self::HeadphoneLevel(level) => endpoint.level == level,
            Self::MicrophoneMute(muted) | Self::HeadphoneMute(muted) => endpoint.muted == muted,
        })
    }

    pub fn preview(self, state: &mut SeirenAudioState) {
        if !self.valid() {
            return;
        }
        let endpoint = if self.flow() == eCapture {
            state.microphone.as_mut()
        } else {
            state.headphones.as_mut()
        };
        if let Some(endpoint) = endpoint {
            match self {
                Self::MicrophoneLevel(level) | Self::HeadphoneLevel(level) => {
                    endpoint.level = level
                }
                Self::MicrophoneMute(muted) | Self::HeadphoneMute(muted) => endpoint.muted = muted,
            }
        }
    }

    fn flow(self) -> EDataFlow {
        match self {
            Self::MicrophoneLevel(_) | Self::MicrophoneMute(_) => eCapture,
            Self::HeadphoneLevel(_) | Self::HeadphoneMute(_) => eRender,
        }
    }
}

pub fn read() -> Result<SeirenAudioState, String> {
    LAST_READ_IDS.set(EndpointIds::default());
    let _apartment = ComApartment::initialize(COINIT_MULTITHREADED)?;
    if !unique_seiren_connected()? {
        return Ok(SeirenAudioState::default());
    }
    let enumerator = endpoint_enumerator()?;
    let (state, ids) = audio_state(
        read_endpoint(&enumerator, eCapture),
        read_endpoint(&enumerator, eRender),
    );
    LAST_READ_IDS.set(ids);
    Ok(state)
}

struct EndpointSample {
    state: EndpointState,
    id: String,
}

fn read_endpoint(
    enumerator: &IMMDeviceEnumerator,
    flow: EDataFlow,
) -> Result<Option<EndpointSample>, String> {
    let Some(endpoint) = find_endpoint(enumerator, flow)? else {
        return Ok(None);
    };
    let id = endpoint.id()?;
    Ok(Some(EndpointSample {
        state: endpoint.read(&id)?,
        id,
    }))
}

fn audio_state(
    microphone: Result<Option<EndpointSample>, String>,
    headphones: Result<Option<EndpointSample>, String>,
) -> (SeirenAudioState, EndpointIds) {
    let mut errors = Vec::new();
    let mut merge = |name, result| match result {
        Ok(Some(EndpointSample { state, id })) => (Some(state), Some(id)),
        Ok(None) => (None, None),
        Err(error) => {
            errors.push(format!("{name}: {error}"));
            (None, None)
        }
    };
    let (microphone, microphone_id) = merge("Microphone", microphone);
    let (headphones, headphone_id) = merge("Headphones", headphones);
    (
        SeirenAudioState {
            microphone,
            headphones,
            note: errors.join(" · "),
        },
        EndpointIds {
            microphone: microphone_id,
            headphones: headphone_id,
        },
    )
}

pub fn apply(setting: SeirenAudioSetting) -> Result<(), String> {
    if !setting.valid() {
        return Err(format!("{} must be between 0 and 100", setting.field()));
    }
    let _apartment = ComApartment::initialize(COINIT_MULTITHREADED)?;
    if !unique_seiren_connected()? {
        return Err("The Seiren V3 Chroma USB device is disconnected".into());
    }
    let enumerator = endpoint_enumerator()?;
    let endpoint = find_endpoint(&enumerator, setting.flow())?.ok_or_else(|| {
        format!(
            "{}: the Seiren V3 Chroma audio endpoint is unavailable",
            setting.field()
        )
    })?;
    let id = endpoint.id()?;
    LAST_READ_IDS.with_borrow(|ids| ids.verify(setting.flow(), &id))?;
    let volume = endpoint.volume()?;
    let result = unsafe {
        match setting {
            SeirenAudioSetting::MicrophoneLevel(level)
            | SeirenAudioSetting::HeadphoneLevel(level) => {
                volume.SetMasterVolumeLevelScalar(f32::from(level) / 100.0, null())
            }
            SeirenAudioSetting::MicrophoneMute(muted)
            | SeirenAudioSetting::HeadphoneMute(muted) => volume.SetMute(BOOL::from(muted), null()),
        }
    };
    result.map_err(|error| format!("Setting {}: {error}", setting.field()))
}

pub fn open_settings(endpoint: &EndpointState) -> Result<(), String> {
    let _apartment = ComApartment::initialize(COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)?;
    let target = endpoint
        .settings_uri
        .as_deref()
        .filter(|uri| {
            uri.strip_prefix(DEVICE_SETTINGS)
                .is_some_and(valid_endpoint_id)
        })
        .unwrap_or("ms-settings:sound-devices");
    let target: Vec<_> = target.encode_utf16().chain([0]).collect();
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            w!("open").as_ptr(),
            target.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if result <= 32 {
        return Err(format!(
            "Opening Windows sound settings: ShellExecute code {result}"
        ));
    }
    Ok(())
}

struct ComApartment(bool);

#[test]
#[ignore = "Reads only the active playback meter; needs an output device"]
fn default_playback_meter_opens() {
    let mut meter = PlaybackMeter::open().unwrap();
    assert!((0.0..=1.0).contains(&meter.peak().unwrap()));
}

// Only query the scalar peak of Windows playback. No audio capture client.
pub struct PlaybackMeter {
    meter: windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation,
    since: std::time::Instant,
    _com: ComApartment,
}

impl PlaybackMeter {
    pub fn open() -> Result<Self, String> {
        let com = ComApartment::initialize(COINIT_MULTITHREADED)?;
        let enumerator = endpoint_enumerator()?;
        let meter = unsafe {
            enumerator
                .GetDefaultAudioEndpoint(eRender, windows::Win32::Media::Audio::eMultimedia)
                .and_then(|device| device.Activate(CLSCTX_ALL, None))
        }
        .map_err(|e| format!("Cannot meter the default playback device. {e}"))?;
        Ok(Self {
            meter,
            since: std::time::Instant::now(),
            _com: com,
        })
    }
    pub fn peak(&mut self) -> Result<f32, String> {
        // Follow changes to the default speakers or headphones.
        if self.since.elapsed().as_secs() >= 3 {
            *self = Self::open()?;
        }
        match unsafe { self.meter.GetPeakValue() } {
            Ok(p) => Ok(p),
            Err(_) => {
                *self = Self::open()?;
                unsafe { self.meter.GetPeakValue() }
                    .map_err(|e| format!("Audio Meter stopped. {e}"))
            }
        }
    }
}

impl ComApartment {
    fn initialize(flags: COINIT) -> Result<Self, String> {
        let result = unsafe { CoInitializeEx(None, flags) };
        if result == RPC_E_CHANGED_MODE {
            // An existing single-threaded apartment can also use Core Audio.
            return Ok(Self(false));
        }
        result
            .ok()
            .map_err(|error| format!("Starting Core Audio COM: {error}"))?;
        Ok(Self(true))
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn endpoint_enumerator() -> Result<IMMDeviceEnumerator, String> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
        .map_err(|error| format!("Opening the Core Audio endpoint enumerator: {error}"))
}

fn unique_seiren_connected() -> Result<bool, String> {
    let filter = w!("USB").as_ptr();
    let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    // A USB device can arrive between the list size and list requests.
    for _ in 0..3 {
        let mut len = 0;
        let code = unsafe { CM_Get_Device_ID_List_SizeW(&mut len, filter, flags) };
        if code != CR_SUCCESS {
            return Err(format!("Sizing the USB device list: CONFIGRET {code:#x}"));
        }
        let mut ids = vec![0; len as usize];
        let code = unsafe { CM_Get_Device_ID_ListW(filter, ids.as_mut_ptr(), len, flags) };
        if code == CR_BUFFER_SMALL {
            continue;
        }
        if code != CR_SUCCESS {
            return Err(format!("Reading the USB device list: CONFIGRET {code:#x}"));
        }
        let count = ids
            .split(|&value| value == 0)
            .take_while(|id| !id.is_empty())
            .filter(|id| {
                let id = String::from_utf16_lossy(id);
                id.split('\\')
                    .nth(1)
                    .is_some_and(|part| part.eq_ignore_ascii_case(USB_ID))
            })
            .count();
        return match count {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("Multiple Seiren V3 Chroma USB devices are connected. Emerald needs one to identify its audio endpoints.".into()),
        };
    }
    Err(
        "The USB device list changed repeatedly. Wait for the device to reconnect and try again."
            .into(),
    )
}

struct Endpoint {
    device: IMMDevice,
    properties: IPropertyStore,
    enabled_in_windows: bool,
}

impl Endpoint {
    fn volume(&self) -> Result<IAudioEndpointVolume, String> {
        unsafe { self.device.Activate(CLSCTX_ALL, None) }
            .map_err(|error| format!("Opening the Seiren V3 Chroma endpoint controls: {error}"))
    }

    fn read(&self, id: &str) -> Result<EndpointState, String> {
        let volume = self.volume()?;
        let read = || unsafe {
            let level = volume.GetMasterVolumeLevelScalar()?;
            let muted = volume.GetMute()?.as_bool();
            let hardware = volume.QueryHardwareSupport().unwrap_or_default();
            Ok::<_, windows::core::Error>(EndpointState {
                level: (level.clamp(0.0, 1.0) * 100.0).round() as u8,
                muted,
                hardware_level: hardware & ENDPOINT_HARDWARE_SUPPORT_VOLUME != 0,
                hardware_mute: hardware & ENDPOINT_HARDWARE_SUPPORT_MUTE != 0,
                enabled_in_windows: self.enabled_in_windows,
                sample_rate_hz: self.sample_rate(),
                settings_uri: valid_endpoint_id(id).then(|| format!("{DEVICE_SETTINGS}{id}")),
            })
        };
        read().map_err(|error| format!("Reading the Seiren V3 Chroma endpoint controls: {error}"))
    }

    fn sample_rate(&self) -> Option<u32> {
        // Read the configured shared-mode format from the property store without an audio stream.
        let format = unsafe { self.properties.GetValue(&PKEY_AudioEngine_DeviceFormat) }.ok()?;
        let raw = unsafe { format.as_raw().Anonymous.Anonymous };
        if raw.vt != VT_BLOB.0 {
            return None;
        }
        let blob = unsafe { raw.Anonymous.blob };
        if blob.pBlobData.is_null() || (blob.cbSize as usize) < size_of::<WAVEFORMATEX>() {
            return None;
        }
        let wave = unsafe { blob.pBlobData.cast::<WAVEFORMATEX>().read_unaligned() };
        Some(wave.nSamplesPerSec).filter(|&rate| rate != 0)
    }

    fn id(&self) -> Result<String, String> {
        let id = unsafe { self.device.GetId() }
            .map_err(|error| format!("Reading the Seiren V3 Chroma endpoint ID: {error}"))?;
        if id.is_null() {
            return Err("The Seiren V3 Chroma endpoint has no ID".into());
        }
        let text = unsafe { id.to_string() };
        unsafe { CoTaskMemFree(Some(id.as_ptr().cast())) };
        let text =
            text.map_err(|error| format!("Decoding the Seiren V3 Chroma endpoint ID: {error}"))?;
        if text.is_empty() {
            return Err("The Seiren V3 Chroma endpoint has no ID".into());
        }
        Ok(text)
    }
}

fn valid_endpoint_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'{' | b'}' | b'.' | b'-'))
}

fn find_endpoint(
    enumerator: &IMMDeviceEnumerator,
    flow: EDataFlow,
) -> Result<Option<Endpoint>, String> {
    let active = find_endpoint_in_state(enumerator, flow, DEVICE_STATE_ACTIVE)?;
    if active.is_some() || flow != eRender {
        return Ok(active);
    }

    // Windows can disable playback routing while leaving the Seiren's headphone controls usable.
    let Some(disabled) = find_endpoint_in_state(enumerator, flow, DEVICE_STATE_DISABLED)? else {
        return Ok(None);
    };
    let volume = disabled.volume()?;
    let hardware = unsafe { volume.QueryHardwareSupport() }
        .map_err(|error| format!("Reading Seiren V3 Chroma headphone hardware support: {error}"))?;
    let expected = ENDPOINT_HARDWARE_SUPPORT_VOLUME | ENDPOINT_HARDWARE_SUPPORT_MUTE;
    Ok((hardware & expected == expected).then_some(disabled))
}

fn find_endpoint_in_state(
    enumerator: &IMMDeviceEnumerator,
    flow: EDataFlow,
    state: DEVICE_STATE,
) -> Result<Option<Endpoint>, String> {
    let devices = unsafe { enumerator.EnumAudioEndpoints(flow, state) }
        .map_err(|error| format!("Listing Core Audio endpoints: {error}"))?;
    let count = unsafe { devices.GetCount() }
        .map_err(|error| format!("Counting Core Audio endpoints: {error}"))?;
    let mut found = None;
    for index in 0..count {
        let device = unsafe { devices.Item(index) }
            .map_err(|error| format!("Reading a Core Audio endpoint: {error}"))?;
        let properties = match unsafe { device.OpenPropertyStore(STGM_READ) } {
            Ok(properties) => properties,
            Err(_) => continue,
        };
        let matches = [PKEY_Device_MatchingDeviceId, PKEY_Device_Parent]
            .iter()
            .any(|key| {
                unsafe { properties.GetValue(key) }
                    .ok()
                    .and_then(|value| BSTR::try_from(&value).ok())
                    .is_some_and(|id| matches_seiren_audio_id(&id.to_string()))
            });
        if matches {
            if found.is_some() {
                return Err(
                    "Windows reports multiple matching Seiren V3 Chroma audio endpoints".into(),
                );
            }
            found = Some(Endpoint {
                device,
                properties,
                enabled_in_windows: state == DEVICE_STATE_ACTIVE,
            });
        }
    }
    Ok(found)
}

fn matches_seiren_audio_id(id: &str) -> bool {
    let Some((enumerator, id)) = id.split_once('\\') else {
        return false;
    };
    if !enumerator.eq_ignore_ascii_case("USB") && !enumerator.eq_ignore_ascii_case("TUSBAUDIO_ENUM")
    {
        return false;
    }
    let Some(prefix) = id.get(..USB_ID.len()) else {
        return false;
    };
    prefix.eq_ignore_ascii_case(USB_ID)
        && matches!(id.as_bytes().get(USB_ID.len()), None | Some(b'&' | b'\\'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_writes_require_the_same_observed_endpoint_and_direction() {
        let ids = EndpointIds {
            microphone: Some("capture".into()),
            headphones: Some("render".into()),
        };

        assert!(ids.verify(eCapture, "capture").is_ok());
        assert!(ids.verify(eRender, "render").is_ok());
        assert!(ids.verify(eCapture, "new-capture").is_err());
        assert!(ids.verify(eCapture, "render").is_err());
        assert!(ids.verify(eRender, "capture").is_err());
        assert!(EndpointIds::default().verify(eRender, "render").is_err());
    }

    #[test]
    fn endpoint_failure_keeps_the_other_endpoint_available() {
        let (state, ids) = audio_state(
            Err("query failed".into()),
            Ok(Some(EndpointSample {
                state: EndpointState {
                    level: 30,
                    ..Default::default()
                },
                id: "render".into(),
            })),
        );
        assert!(state.microphone.is_none());
        assert_eq!(state.headphones.unwrap().level, 30);
        assert_eq!(state.note, "Microphone: query failed");
        assert!(ids.verify(eRender, "render").is_ok());
        assert!(ids.verify(eCapture, "capture").is_err());

        let (state, ids) = audio_state(
            Ok(Some(EndpointSample {
                state: EndpointState {
                    level: 50,
                    ..Default::default()
                },
                id: "capture".into(),
            })),
            Err("query failed".into()),
        );
        assert_eq!(state.microphone.unwrap().level, 50);
        assert!(state.headphones.is_none());
        assert_eq!(state.note, "Headphones: query failed");
        assert!(ids.verify(eCapture, "capture").is_ok());
        assert!(ids.verify(eRender, "render").is_err());
    }
}
