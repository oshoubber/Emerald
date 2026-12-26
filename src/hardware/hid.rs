use std::io;
use std::mem::{offset_of, size_of};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_Device_ID_Size, CM_Get_Device_IDW, CM_Get_Parent, CR_SUCCESS, DIGCF_DEVICEINTERFACE,
    DIGCF_PRESENT, HDEVINFO, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
    SP_DEVINFO_DATA, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces,
    SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HIDD_ATTRIBUTES, HIDP_CAPS, HIDP_STATUS_SUCCESS, HidD_FreePreparsedData, HidD_GetAttributes,
    HidD_GetFeature, HidD_GetHidGuid, HidD_GetPreparsedData, HidD_GetProductString,
    HidD_SetFeature, HidP_GetCaps,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_NO_MORE_ITEMS, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::core::GUID;

const VENDOR: u16 = 0x1532;
const RAZER_REPORT_SIZE: usize = 90;
// Serialize every handle to the same USB product, including both routes
// through Mouse Dock Pro. A slow radio read needn't stall the keyboard.
// Low-byte collisions harmlessly share a lock and bound storage.
static EXCHANGE: [Mutex<()>; 256] = [const { Mutex::new(()) }; 256];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HidEndpoint {
    pub path: String,
    pub pid: u16,
    pub interface: Option<u8>,
    pub usage_page: u16,
    pub usage: u16,
    pub feature_len: u16,
}

#[derive(Debug)]
pub struct Collection {
    pub endpoint: HidEndpoint,
    pub pid: u16,
    pub physical_key: String,
    pub name: Option<String>,
}

pub struct HidHandle {
    raw: HANDLE,
    feature_len: usize,
    pid: u16,
    exchange_lock: &'static Mutex<()>,
}

struct ReplyTiming {
    delay: Duration,
    polls: usize,
    retry_getters: bool,
    retry_frame: bool,
}

impl ReplyTiming {
    const SLOW: Self = Self {
        delay: Duration::from_millis(100),
        polls: 2,
        retry_getters: false,
        retry_frame: false,
    };

    // A verified volatile frame may be replayed when the reply slot holds
    // another command. Poll between resends to allow a late reply to arrive.
    fn frame() -> Self {
        Self {
            polls: 12,
            retry_frame: true,
            ..Self::fast(Duration::from_millis(5))
        }
    }

    fn resend_on_mismatch(&self, command: u8, poll: usize) -> bool {
        (self.retry_getters && command & 0x80 != 0) || (self.retry_frame && matches!(poll, 2 | 6))
    }
    fn fast(delay: Duration) -> Self {
        Self {
            delay: delay.min(Duration::from_millis(10)),
            polls: 5,
            retry_getters: true,
            retry_frame: false,
        }
    }
}

impl Drop for HidHandle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.raw) };
    }
}

impl HidHandle {
    pub fn open(endpoint: &HidEndpoint) -> Result<Self, String> {
        let mut handle = Self::open_path(&endpoint.path)?;
        let attributes = handle.attributes()?;
        if (attributes.VendorID, attributes.ProductID) != (VENDOR, endpoint.pid) {
            return Err("The HID collection no longer matches the selected device".into());
        }
        let caps = handle.caps()?;
        if (caps.UsagePage, caps.Usage, caps.FeatureReportByteLength)
            != (endpoint.usage_page, endpoint.usage, endpoint.feature_len)
        {
            return Err("The device control interface changed. Wait for it to reconnect.".into());
        }
        handle.pid = endpoint.pid;
        handle.feature_len = usize::from(caps.FeatureReportByteLength);
        handle.exchange_lock = &EXCHANGE[usize::from(endpoint.pid & 255)];
        Ok(handle)
    }

    fn open_path(path: &str) -> Result<Self, String> {
        let mut path: Vec<u16> = path.encode_utf16().collect();
        path.push(0);
        // Feature IOCTLs do not require opening the collection for streaming input or output.
        let raw = unsafe {
            CreateFileW(
                path.as_ptr(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        };
        if raw == INVALID_HANDLE_VALUE {
            return Err(os_error("Opening the HID collection"));
        }
        Ok(Self {
            raw,
            feature_len: 0,
            pid: 0,
            exchange_lock: &EXCHANGE[0],
        })
    }

    fn send_feature_with_len(&self, report: &[u8], length: usize) -> Result<(), String> {
        if report.is_empty() || report.len() > length {
            return Err("The HID collection does not support this report length".into());
        }
        // HIDClass expects the maximum feature length, including the report ID.
        let mut padded;
        let buffer = if report.len() == length {
            report
        } else {
            padded = vec![0; length];
            padded[..report.len()].copy_from_slice(report);
            &padded
        };
        if unsafe { HidD_SetFeature(self.raw, buffer.as_ptr().cast(), buffer.len() as u32) } {
            Ok(())
        } else {
            Err(os_error("Sending a HID feature report"))
        }
    }

    fn get_feature_with_len(&self, report_id: u8, length: usize) -> Result<Vec<u8>, String> {
        if length == 0 {
            return Err("The HID collection has no feature reports".into());
        }
        let mut buffer = vec![0; length];
        buffer[0] = report_id;
        if unsafe { HidD_GetFeature(self.raw, buffer.as_mut_ptr().cast(), buffer.len() as u32) } {
            Ok(buffer)
        } else {
            Err(os_error("Reading a HID feature report"))
        }
    }

    pub fn exchange_razer(
        &self,
        report_id: u8,
        payload: [u8; RAZER_REPORT_SIZE],
    ) -> Result<[u8; RAZER_REPORT_SIZE], String> {
        self.exchange_razer_with_delay(report_id, payload, Duration::from_millis(5))
    }

    pub fn exchange_razer_with_delay(
        &self,
        report_id: u8,
        payload: [u8; RAZER_REPORT_SIZE],
        delay: Duration,
    ) -> Result<[u8; RAZER_REPORT_SIZE], String> {
        let _guard = self
            .exchange_lock
            .lock()
            .map_err(|_| "HID exchange lock failed")?;
        self.exchange_razer_locked(report_id, payload, ReplyTiming::fast(delay))
    }

    // The largest feature on a collection is not necessarily its only report.
    pub(super) fn controller_reports(&self) -> Vec<u8> {
        use windows_sys::Win32::Devices::HumanInterfaceDevice::{
            HIDP_VALUE_CAPS, HidP_Feature, HidP_GetValueCaps,
        };
        let Ok(caps) = self.caps() else { return vec![] };
        let mut count = caps.NumberFeatureValueCaps;
        if count == 0 {
            return vec![];
        }
        let mut values = vec![HIDP_VALUE_CAPS::default(); count as usize];
        unsafe {
            let mut data = 0;
            if !HidD_GetPreparsedData(self.raw, &mut data) {
                return vec![];
            }
            let status = HidP_GetValueCaps(HidP_Feature, values.as_mut_ptr(), &mut count, data);
            HidD_FreePreparsedData(data);
            if status != HIDP_STATUS_SUCCESS {
                return vec![];
            }
        }
        let mut ids: Vec<_> = values
            .iter()
            .take(count as usize)
            .filter(|v| v.BitSize == 8 && v.ReportCount == 90)
            .map(|v| v.ReportID)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    // Sage controllers require pacing between transfers in both directions.
    pub(super) fn exchange_controller(
        &self,
        id: u8,
        packet: [u8; RAZER_REPORT_SIZE],
    ) -> Result<[u8; RAZER_REPORT_SIZE], String> {
        let _guard = self
            .exchange_lock
            .lock()
            .map_err(|_| "HID exchange lock failed")?;
        let delay = Duration::from_millis(30);
        thread::sleep(delay);
        self.exchange_razer_locked(
            id,
            packet,
            ReplyTiming {
                delay,
                polls: 3,
                ..ReplyTiming::SLOW
            },
        )
    }

    pub fn exchange_razer_slow(
        &self,
        report_id: u8,
        payload: [u8; RAZER_REPORT_SIZE],
    ) -> Result<[u8; RAZER_REPORT_SIZE], String> {
        let _guard = self
            .exchange_lock
            .lock()
            .map_err(|_| "HID exchange lock failed")?;
        self.exchange_razer_locked(report_id, payload, ReplyTiming::SLOW)
    }

    pub(super) fn exchange_razer_sequence(
        &self,
        report_id: u8,
        payloads: &[[u8; RAZER_REPORT_SIZE]],
    ) -> Result<(), String> {
        let _guard = self
            .exchange_lock
            .lock()
            .map_err(|_| "HID exchange lock failed")?;
        for payload in payloads {
            self.exchange_razer_locked(
                report_id,
                *payload,
                ReplyTiming::fast(Duration::from_millis(5)),
            )?;
        }
        Ok(())
    }

    /// Keep an entire frame together and out of any in-flight getter's reply slot.
    /// Check the first frame's device responses. Subsequent frames use SET only,
    /// without sleeps, GET traffic or heap allocations. Seiren row writes are
    /// SET-only even at startup (OpenRazer #2896). Check its mode instead.
    pub(super) fn wave_frame(
        &self,
        report_id: u8,
        payloads: &[[u8; RAZER_REPORT_SIZE]],
        verify: bool,
    ) -> Result<(), String> {
        let compact = match (report_id, self.feature_len) {
            (0, 91) => false,
            (7, 64) => true,
            _ => return Err("Unsupported Wave lighting interface".into()),
        };
        if payloads.is_empty()
            || !payloads.iter().all(|p| {
                volatile_frame(p, compact)
                    && (p[1] != 0x9f
                        || (super::keyboard_matrix(self.pid)
                            && super::Lighting::for_pid(self.pid)
                                .is_some_and(|l| l.transaction == 0x9f)))
            })
        {
            return Err("Invalid Wave lighting report".into());
        }
        let _guard = self
            .exchange_lock
            .lock()
            .map_err(|_| "HID exchange lock failed")?;
        for p in payloads {
            if compact {
                let frame = seiren_report(p);
                if verify && p[7] == 2 {
                    self.exchange(&frame, 61, 1, ReplyTiming::fast(Duration::from_millis(10)))?;
                } else {
                    self.send_feature_with_len(&frame, self.feature_len)?;
                }
            } else if verify && needs_frame_reply(self.pid, p[7]) {
                // Keyboard rows are buffered and the final mode command commits
                // the frame. Verify that commit once without replaying it.
                let timing = if super::keyboard_matrix(self.pid) {
                    ReplyTiming {
                        retry_frame: false,
                        ..ReplyTiming::frame()
                    }
                } else {
                    ReplyTiming::frame()
                };
                self.exchange_razer_locked(report_id, *p, timing)?;
            } else {
                let mut frame = [0; 91];
                frame[1..].copy_from_slice(p);
                self.send_feature_with_len(&frame, self.feature_len)?;
            }
        }
        Ok(())
    }

    fn exchange_razer_locked(
        &self,
        report_id: u8,
        payload: [u8; RAZER_REPORT_SIZE],
        timing: ReplyTiming,
    ) -> Result<[u8; RAZER_REPORT_SIZE], String> {
        let mut report = [0; RAZER_REPORT_SIZE + 1];
        report[0] = report_id;
        report[1..].copy_from_slice(&payload);
        let args = self.exchange(&report, 88, 2, timing)?;
        Ok(args.try_into().expect("the response length was checked"))
    }

    pub(super) fn exchange_seiren(
        &self,
        payload: [u8; RAZER_REPORT_SIZE],
    ) -> Result<Vec<u8>, String> {
        if self.feature_len != 64 || payload[1] != 0x52 || payload[5] > 54 {
            return Err("Invalid Seiren compact report".into());
        }
        let _guard = self
            .exchange_lock
            .lock()
            .map_err(|_| "HID exchange lock failed")?;
        self.exchange(
            &seiren_report(&payload),
            61,
            1,
            ReplyTiming::fast(Duration::from_millis(10)),
        )
    }

    fn exchange(
        &self,
        report: &[u8],
        checksum_offset: usize,
        checksum_start: usize,
        timing: ReplyTiming,
    ) -> Result<Vec<u8>, String> {
        let request = &report[1..];
        let length = self.feature_len;
        let mut send = true;
        let mut last_error = "The device did not reply".to_owned();
        // Stale and busy replies share one poll budget.
        for poll in 0..timing.polls {
            if send {
                self.send_feature_with_len(report, length)?;
                send = false;
            }
            thread::sleep(timing.delay);
            let reply = self.get_feature_with_len(report[0], length)?;
            if reply.first() != report.first() || reply.len() < report.len() {
                return Err("The HID endpoint returned an unexpected feature report".into());
            }
            let response = &reply[1..report.len()];
            if !matches_request(request, response) {
                last_error = format!(
                    "Expected HID reply {:02X}/{:02X}/{:02X}, received {:02X}/{:02X}/{:02X}.",
                    request[1], request[6], request[7], response[1], response[6], response[7]
                );
                send = timing.resend_on_mismatch(request[7], poll);
                continue;
            }
            match response[0] {
                0x02 => {
                    validate_payload(response, checksum_start, checksum_offset)?;
                    return Ok(response.to_vec());
                }
                0x00 | 0x01 => {
                    last_error = "The device did not finish processing the HID command".into()
                }
                0x03 => return Err("The device rejected the HID command".into()),
                0x04 => return Err("The device timed out processing the HID command".into()),
                0x05 => return Err("The device does not support the HID command".into()),
                code => return Err(format!("The device replied with HID status {code:#04X}")),
            }
        }
        Err(last_error)
    }

    fn attributes(&self) -> Result<HIDD_ATTRIBUTES, String> {
        let mut attributes = HIDD_ATTRIBUTES {
            Size: size_of::<HIDD_ATTRIBUTES>() as u32,
            ..Default::default()
        };
        if unsafe { HidD_GetAttributes(self.raw, &mut attributes) } {
            Ok(attributes)
        } else {
            Err(os_error("Reading the HID device identity"))
        }
    }

    fn caps(&self) -> Result<HIDP_CAPS, String> {
        let mut caps = HIDP_CAPS::default();
        unsafe {
            let mut preparse = 0;
            if !HidD_GetPreparsedData(self.raw, &mut preparse) {
                return Err(os_error("Reading the HID device capabilities"));
            }
            let status = HidP_GetCaps(preparse, &mut caps);
            HidD_FreePreparsedData(preparse);
            if status != HIDP_STATUS_SUCCESS {
                return Err(format!(
                    "Reading the HID device capabilities failed ({status:#X})"
                ));
            }
        }
        Ok(caps)
    }

    pub(super) fn usb_serial(&self) -> Option<[u8; 22]> {
        use windows_sys::Win32::Devices::HumanInterfaceDevice::HidD_GetSerialNumberString;
        let mut buf = [0u16; 128];
        if !unsafe {
            HidD_GetSerialNumberString(self.raw, buf.as_mut_ptr().cast(), size_of_val(&buf) as u32)
        } {
            return None;
        }
        super::mouse::wave::parse_serial(wide_string(&buf).as_bytes())
    }

    fn name(&self) -> Option<String> {
        let mut name = [0u16; 128];
        let has_name = unsafe {
            HidD_GetProductString(
                self.raw,
                name.as_mut_ptr().cast(),
                size_of_val(&name) as u32,
            )
        };
        has_name
            .then(|| wide_string(&name))
            .filter(|name| !name.is_empty())
    }
}

// The fast path must never accept a profile or configuration write.
pub(super) fn volatile_frame(p: &[u8; 90], compact: bool) -> bool {
    p[6] == 0x0f
        && p[8] == 0
        && ((p[7] == 3 && p[5] >= 5)
            || (p[7] == 2 && p[5] >= 6 && p[10] == 8)
            || (!compact && p[1] == 0x3f && p[5] == 9 && p[7..14] == [2, 0, 0, 1, 0, 0, 1]))
        && if compact {
            p[1] == 0x52 && p[5] <= 54
        } else {
            matches!(p[1], 0x1f | 0x3f | 0x9f | 0xff) && p[5] <= 80
        }
}

fn needs_frame_reply(pid: u16, command: u8) -> bool {
    // These firmware families send neither a row nor a custom-mode reply.
    // Other keyboards acknowledge the final commit after buffering rows.
    if matches!(pid, 0x0287 | 0x028d | 0x02a5 | 0x02cd) && command == super::MATRIX_EFFECT {
        return false;
    }
    !super::keyboard_matrix(pid) || command != 3
}

fn matches_request(request: &[u8], response: &[u8]) -> bool {
    response[1] == request[1] && response[2..5] == [0, 0, 0] && response[6..8] == request[6..8]
}

fn validate_payload(
    response: &[u8],
    checksum_start: usize,
    checksum_offset: usize,
) -> Result<(), String> {
    if usize::from(response[5]) > checksum_offset - 8 {
        return Err("The device declared an invalid HID payload length".into());
    }
    if response[checksum_offset] != xor(&response[checksum_start..checksum_offset]) {
        return Err("The device replied with a wrong HID checksum".into());
    }
    Ok(())
}

struct DeviceInfo(HDEVINFO);

impl Drop for DeviceInfo {
    fn drop(&mut self) {
        unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}

pub fn collections() -> Result<Vec<Collection>, String> {
    let mut hid_guid = GUID::default();
    unsafe { HidD_GetHidGuid(&mut hid_guid) };
    let devices = DeviceInfo(unsafe {
        SetupDiGetClassDevsW(
            &hid_guid,
            null(),
            null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    });
    if devices.0 == INVALID_HANDLE_VALUE as isize {
        return Err(os_error("Enumerating present HID devices"));
    }
    let mut collections = Vec::new();
    let mut containers = std::collections::BTreeMap::new();
    let mut keys = Vec::new();
    for index in 0.. {
        let mut interface = SP_DEVICE_INTERFACE_DATA {
            cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
            ..Default::default()
        };
        if unsafe {
            SetupDiEnumDeviceInterfaces(devices.0, null(), &hid_guid, index, &mut interface)
        } == 0
        {
            let error = io::Error::last_os_error();
            if error.raw_os_error() == Some(ERROR_NO_MORE_ITEMS as i32) {
                break;
            }
            return Err(format!("Enumerating HID collections failed: {error}"));
        }
        let Some((path, node)) = device_interface(&devices, &interface) else {
            continue;
        };
        let path_fields = path.to_ascii_lowercase();
        // Razer interfaces can include protected keyboard and mouse top-level collections.
        // The interface path still identifies the device when those handles are unavailable.
        let Some(pid) = razer_product(&path_fields) else {
            continue;
        };
        let mut endpoint = HidEndpoint {
            path,
            pid,
            interface: hex_field(&path_fields, "&mi_", 2).map(|value| value as u8),
            usage_page: 0,
            usage: 0,
            feature_len: 0,
        };
        let mut name = None;
        if let Ok(handle) = HidHandle::open_path(&endpoint.path) {
            if handle.attributes().is_ok_and(|attributes| {
                (attributes.VendorID, attributes.ProductID) != (VENDOR, pid)
            }) {
                continue;
            }
            if let Ok(caps) = handle.caps() {
                endpoint.usage_page = caps.UsagePage;
                endpoint.usage = caps.Usage;
                endpoint.feature_len = caps.FeatureReportByteLength;
            }
            name = handle.name();
        }
        let physical_key = physical_key(node, pid, &path_fields);
        let container = container_key(node, pid);
        if let Some(key) = &container
            && physical_key.starts_with(r"usb\")
        {
            containers
                .entry(key.clone())
                .or_insert_with(|| physical_key.clone());
        }
        keys.push(container);
        collections.push(Collection {
            endpoint,
            pid,
            physical_key,
            name,
        });
    }
    for (item, container) in collections.iter_mut().zip(keys) {
        if let Some(container) = container
            && !item.physical_key.starts_with(r"usb\")
        {
            item.physical_key = containers.get(&container).cloned().unwrap_or(container);
        }
    }
    Ok(collections)
}

fn device_interface(
    devices: &DeviceInfo,
    interface: &SP_DEVICE_INTERFACE_DATA,
) -> Option<(String, u32)> {
    let mut size = 0;
    unsafe {
        SetupDiGetDeviceInterfaceDetailW(devices.0, interface, null_mut(), 0, &mut size, null_mut())
    };
    let path_offset = offset_of!(SP_DEVICE_INTERFACE_DETAIL_DATA_W, DevicePath);
    if (size as usize) <= path_offset {
        return None;
    }
    let mut storage = vec![0u32; (size as usize).div_ceil(size_of::<u32>())];
    let detail = storage
        .as_mut_ptr()
        .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
    unsafe {
        detail.write(SP_DEVICE_INTERFACE_DETAIL_DATA_W {
            cbSize: size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32,
            DevicePath: [0],
        })
    };
    let mut node = SP_DEVINFO_DATA {
        cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
        ..Default::default()
    };
    if unsafe {
        SetupDiGetDeviceInterfaceDetailW(devices.0, interface, detail, size, null_mut(), &mut node)
    } == 0
    {
        return None;
    }
    // The path starts after the fixed cbSize field, before alignment padding at the end of the
    // declared one-element structure. The required size includes the terminator.
    let path_ptr = unsafe { storage.as_ptr().cast::<u8>().add(path_offset).cast::<u16>() };
    let path_len = (size as usize - path_offset) / size_of::<u16>();
    let path = wide_string(unsafe { std::slice::from_raw_parts(path_ptr, path_len) });
    Some((path, node.DevInst))
}

fn container_key(node: u32, pid: u16) -> Option<String> {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::CM_Get_DevNode_PropertyW;
    use windows_sys::Win32::Devices::Properties::{DEVPKEY_Device_ContainerId, DEVPROP_TYPE_GUID};
    let mut bytes = [0u8; 16];
    let mut size = bytes.len() as u32;
    let mut ty = 0;
    let status = unsafe {
        CM_Get_DevNode_PropertyW(
            node,
            &DEVPKEY_Device_ContainerId,
            &mut ty,
            bytes.as_mut_ptr(),
            &mut size,
            0,
        )
    };
    // Windows reserves the all-zero ID and {00000000-0000-0000-ffff-ffffffffffff} for non-device containers.
    if status == CR_SUCCESS
        && ty == DEVPROP_TYPE_GUID
        && size == 16
        && bytes != [0; 16]
        && !(bytes[..8] == [0; 8] && bytes[8..] == [255; 8])
    {
        return Some(format!(
            "container-{pid:04x}-{:032x}",
            u128::from_le_bytes(bytes)
        ));
    }
    None
}

fn physical_key(mut node: u32, pid: u16, fallback: &str) -> String {
    let usb_hardware_id = format!(r"usb\vid_1532&pid_{pid:04x}\");
    let initial_id = device_id(node);
    for _ in 0..12 {
        if let Some(id) = device_id(node).map(|id| id.to_ascii_lowercase())
            && id.starts_with(&usb_hardware_id)
        {
            return id;
        }
        let mut parent = 0;
        if unsafe { CM_Get_Parent(&mut parent, node, 0) } != CR_SUCCESS {
            break;
        }
        node = parent;
    }
    // Never combine devices based on PID alone when Configuration Manager cannot resolve a parent.
    initial_id
        .map(|id| id.to_ascii_lowercase())
        .unwrap_or_else(|| fallback.to_owned())
}

fn device_id(node: u32) -> Option<String> {
    let mut length = 0;
    if unsafe { CM_Get_Device_ID_Size(&mut length, node, 0) } != CR_SUCCESS {
        return None;
    }
    let mut data = vec![0u16; length as usize + 1];
    if unsafe { CM_Get_Device_IDW(node, data.as_mut_ptr(), length + 1, 0) } != CR_SUCCESS {
        return None;
    }
    Some(wide_string(&data))
}

fn wide_string(data: &[u16]) -> String {
    let length = data
        .iter()
        .position(|&character| character == 0)
        .unwrap_or(data.len());
    String::from_utf16_lossy(&data[..length])
}

// Xbox drivers can expose only an XInput interface. Read present USB instance
// IDs on the existing inventory pass. Never open an Xbox endpoint or driver.
pub(super) fn usb_controllers() -> Vec<(String, u16, String)> {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_GETIDLIST_FILTER_ENUMERATOR, CM_GETIDLIST_FILTER_PRESENT, CM_Get_Device_ID_List_SizeW,
        CM_Get_Device_ID_ListW,
    };
    let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    let usb = windows_sys::w!("USB");
    let mut count = 0;
    if unsafe { CM_Get_Device_ID_List_SizeW(&mut count, usb, flags) } != CR_SUCCESS || count == 0 {
        return Vec::new();
    }
    let mut ids = vec![0u16; count as usize];
    if unsafe { CM_Get_Device_ID_ListW(usb, ids.as_mut_ptr(), count, flags) } != CR_SUCCESS {
        return Vec::new();
    }
    ids.split(|&c| c == 0)
        .take_while(|s| !s.is_empty())
        .filter_map(|id| {
            let key = String::from_utf16_lossy(id).to_ascii_lowercase();
            let (pid, name) = controller_identity(&key, || windows_controller_name(id))?;
            Some((key, pid, name))
        })
        .collect()
}

fn controller_identity(
    id: &str,
    unknown: impl FnOnce() -> Option<String>,
) -> Option<(u16, String)> {
    let (model, instance) = id.strip_prefix(r"usb\vid_1532&pid_")?.split_once('\\')?;
    if model.len() != 4 || !model.bytes().all(|b| b.is_ascii_hexdigit()) || instance.is_empty() {
        return None;
    }
    let pid = u16::from_str_radix(model, 16).ok()?;
    let name = match super::catalog::lookup(pid) {
        Some(m) if m.name.starts_with("Razer Wolverine ") => m.name.to_owned(),
        Some(_) => return None,
        None => unknown()?,
    };
    Some((pid, name))
}

// New controllers can have different PIDs in XInput, Xbox and HID modes.
// These labels affect discovery and preview only. Never infer a protocol.
fn controller_label(product: &str, xbox_driver: impl FnOnce() -> bool) -> Option<String> {
    let name = product.trim();
    let lower = name.to_ascii_lowercase();
    if lower.contains("wolverine") {
        if lower.contains("v4") && (lower.contains("tournament") || lower.contains("v4 te")) {
            return Some("Razer Wolverine V4 Tournament Edition".into());
        }
        return Some(name.to_owned());
    }
    xbox_driver().then(|| "Razer Xbox controller".into())
}

fn windows_controller_name(id: &[u16]) -> Option<String> {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_Child, CM_Get_DevNode_PropertyW, CM_Get_Sibling, CM_LOCATE_DEVNODE_NORMAL,
        CM_Locate_DevNodeW,
    };
    use windows_sys::Win32::Devices::Properties::{
        DEVPKEY_Device_BusReportedDeviceDesc, DEVPKEY_Device_Service, DEVPROP_TYPE_STRING,
    };
    use windows_sys::Win32::Foundation::DEVPROPKEY;

    fn property(node: u32, key: &DEVPROPKEY) -> String {
        let mut value = [0u16; 256];
        let mut size = size_of_val(&value) as u32;
        let mut ty = 0;
        let result = unsafe {
            CM_Get_DevNode_PropertyW(node, key, &mut ty, value.as_mut_ptr().cast(), &mut size, 0)
        };
        if result == CR_SUCCESS && ty == DEVPROP_TYPE_STRING {
            wide_string(&value)
        } else {
            String::new()
        }
    }

    let mut node = 0;
    let terminated = [id, &[0]].concat();
    if unsafe { CM_Locate_DevNodeW(&mut node, terminated.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) }
        != CR_SUCCESS
    {
        return None;
    }
    controller_label(
        &property(node, &DEVPKEY_Device_BusReportedDeviceDesc),
        || {
            let service = |n| property(n, &DEVPKEY_Device_Service).to_ascii_lowercase();
            let xbox = |s: &str| matches!(s, "xusb21" | "xusb22" | "xboxgip");
            let parent = service(node);
            if parent != "usbccgp" {
                return xbox(&parent);
            }
            // A composite device binds the Xbox driver to an interface instead.
            let mut child = 0;
            let mut status = unsafe { CM_Get_Child(&mut child, node, 0) };
            while status == CR_SUCCESS {
                if xbox(&service(child)) {
                    return true;
                }
                status = unsafe { CM_Get_Sibling(&mut child, child, 0) };
            }
            false
        },
    )
}

#[test]
fn usb_fallback_only_accepts_razer_controller_parents() {
    let known = controller_identity(r"usb\vid_1532&pid_0a4c\test", || panic!()).unwrap();
    assert_eq!(known.0, 0x0a4c);
    for id in [
        r"usb\vid_1532&pid_0a4c&mi_01\test",
        r"usb\vid_1532&pid_0a24\test",
        r"usb\vid_045e&pid_0a4c\test",
        r"usb\vid_045e&pid_ffff\test",
        r"usb\vid_1532&pid_ffff&mi_00\test",
    ] {
        assert_eq!(controller_identity(id, || panic!()), None);
    }
}

#[test]
fn v4_tournament_uses_windows_product_name_without_borrowing_v3_pid() {
    let id = r"usb\vid_1532&pid_ffff\test";
    for desc in [
        "Razer Wolverine V4 Tournament Edition",
        "WOLVERINE V4 TE (XInput)",
    ] {
        let (pid, name) = controller_identity(id, || controller_label(desc, || panic!())).unwrap();
        assert_eq!(pid, 0xffff);
        assert_eq!(name, "Razer Wolverine V4 Tournament Edition");
        assert_ne!(pid, super::wolverine::PID);
    }
    assert_eq!(
        controller_identity(id, || controller_label("USB Hub", || false)),
        None
    );
    assert_eq!(
        controller_label("Controller", || true).as_deref(),
        Some("Razer Xbox controller")
    );
}

fn razer_product(path: &str) -> Option<u16> {
    if hex_field(path, "vid_", 4) == Some(VENDOR) {
        return hex_field(path, "pid_", 4);
    }
    // Bluetooth HID identifies the USB vendor namespace with a 0002 prefix.
    path.contains("vid&00021532_pid&")
        .then(|| hex_field(path, "_pid&", 4))
        .flatten()
}

fn hex_field(path: &str, name: &str, width: usize) -> Option<u16> {
    let (_, value) = path.split_once(name)?;
    u16::from_str_radix(value.get(..width)?, 16).ok()
}

fn os_error(action: &str) -> String {
    format!("{action} failed: {}", io::Error::last_os_error())
}

fn xor(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |checksum, byte| checksum ^ byte)
}

fn seiren_report(payload: &[u8; RAZER_REPORT_SIZE]) -> [u8; 64] {
    let mut report = [0; 64];
    report[0] = 7;
    report[1..63].copy_from_slice(&payload[..62]);
    report[63] = xor(&report[1..63]);
    report
}

pub fn razer_payload(transaction: u8, class: u8, command: u8, arguments: &[u8]) -> [u8; 90] {
    assert!(arguments.len() <= 80);
    let mut payload = [0; RAZER_REPORT_SIZE];
    payload[1] = transaction;
    payload[5] = arguments.len() as u8;
    payload[6] = class;
    payload[7] = command;
    payload[8..8 + arguments.len()].copy_from_slice(arguments);
    payload[88] = xor(&payload[2..88]);
    payload
}

#[cfg(test)]
mod tests {
    #[test]
    fn identifies_usb_and_bluetooth_vendor_paths() {
        assert_eq!(
            super::razer_product("hid#vid_1532&pid_0081&mi_00"),
            Some(0x81)
        );
        assert_eq!(
            super::razer_product("hid#{guid}_vid&00021532_pid&0095"),
            Some(0x95)
        );
        assert_eq!(
            super::razer_product("hid#{guid}_vid&0002046d_pid&0095"),
            None
        );
    }

    use super::*;

    #[test]
    fn seiren_wave_uses_compact_report_seven() {
        use crate::hardware::{Lighting, SEIREN};
        use crate::model::{Change, Effect};
        let mic = Lighting::for_pid(SEIREN).unwrap();
        for (op, delay) in [
            (Change::Light(Effect::Wave, [0; 3]), 40),
            (Change::RainbowWave(50), 80),
        ] {
            let report = seiren_report(&mic.change_payload(&op).unwrap());
            assert_eq!(report.len(), 64);
            assert_eq!(
                &report[..15],
                &[7, 0, 0x52, 0, 0, 0, 6, 15, 2, 1, 0, 4, 1, delay, 0]
            );
            assert_eq!(report[63], 0x5d ^ delay);
        }
    }

    #[test]
    fn discards_replies_with_a_different_transaction_or_command() {
        let request = razer_payload(0x1F, 0x0F, 0x84, &[1, 5, 0]);
        let mut reply = razer_payload(0x1F, 0x0F, 0x84, &[1, 5, 128]);
        reply[0] = 2;
        assert!(matches_request(&request, &reply));
        assert!(!matches_request(
            &request,
            &razer_payload(0x3F, 0x0F, 0x84, &[1, 5, 128])
        ));
        assert!(!matches_request(
            &request,
            &razer_payload(0x1F, 0x0F, 0x04, &[1, 5, 128])
        ));
        reply[3] = 1;
        assert!(!matches_request(&request, &reply));
    }

    #[test]
    fn refuses_a_payload_length_that_extends_past_its_checksum() {
        let mut standard = razer_payload(0x1F, 0x0F, 0x84, &[1, 5, 128]);
        assert!(validate_payload(&standard, 2, 88).is_ok());
        standard[5] = 81;
        standard[88] = xor(&standard[2..88]);
        assert!(validate_payload(&standard, 2, 88).is_err());

        let mut compact = [0; 63];
        compact[..11].copy_from_slice(&[2, 0x52, 0, 0, 0, 3, 0x0F, 0x84, 1, 0, 255]);
        compact[61] = xor(&compact[1..61]);
        assert!(validate_payload(&compact, 1, 61).is_ok());
        compact[5] = 54;
        compact[61] = xor(&compact[1..61]);
        assert!(validate_payload(&compact, 1, 61).is_err());
    }
}

#[test]
fn only_verified_frame_writes_retry_unrelated_replies() {
    let frame = ReplyTiming::frame();
    let attempts: Vec<_> = (0..frame.polls)
        .filter(|&poll| frame.resend_on_mismatch(0x03, poll))
        .collect();
    assert_eq!(attempts, [2, 6]);
    for poll in 0..12 {
        assert!(!ReplyTiming::SLOW.resend_on_mismatch(0x03, poll));
        assert!(!ReplyTiming::fast(Duration::from_millis(5)).resend_on_mismatch(0x03, poll));
    }
}

#[test]
fn blackwidow_buffers_rows_without_waiting_for_unrelated_replies() {
    assert!(!needs_frame_reply(super::KEYBOARD, 3));
    assert!(!needs_frame_reply(super::BLACKWIDOW_V3, 3));
    assert!(needs_frame_reply(
        super::BLACKWIDOW_V3,
        super::MATRIX_EFFECT
    ));
    assert!(needs_frame_reply(super::KEYBOARD, super::MATRIX_EFFECT));
    assert!(needs_frame_reply(super::FIREFLY, 3));
    for pid in [0x0287, 0x028d, 0x02a5, 0x02cd] {
        assert!(!needs_frame_reply(pid, 3));
        assert!(!needs_frame_reply(pid, super::MATRIX_EFFECT));
    }
    assert!(needs_frame_reply(0x025c, super::MATRIX_EFFECT));
}
