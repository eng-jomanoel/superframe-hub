use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::ffi::OsString;
use std::fmt;
#[cfg(windows)]
use std::os::windows::ffi::OsStringExt;
#[cfg(windows)]
use std::ptr;

#[cfg(windows)]
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA,
};
#[cfg(windows)]
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetHidGuid, HidD_GetPreparsedData,
    HidD_GetProductString, HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS,
};
#[cfg(windows)]
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE,
    INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
#[cfg(windows)]
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
#[cfg(windows)]
use windows_sys::Win32::System::IO::{CancelIo, GetOverlappedResult, OVERLAPPED};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};

pub const VID_SUPERFRAME: u16 = 0x248A;
pub const PID_WIRELESS: u16 = 0xFA02;
pub const PID_WIRED: u16 = 0xFB01;
pub const REPORT_LEN: usize = 33;
pub const REPORT_ID: u8 = 0x05;

/// LED mode table indexed by official `LedMode` (0..=13).
const LED_MODE_TABLE: [u8; 14] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x05, 0x05, 0x05, 0x05, 0x07, 0x06, 0x08, 0x09,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionMode {
    Disconnected,
    Wireless24g,
    WiredUsb,
}

impl ConnectionMode {
    pub fn label(&self) -> &'static str {
        match self {
            ConnectionMode::Disconnected => "Disconnected",
            ConnectionMode::Wireless24g => "Wireless 2.4G",
            ConnectionMode::WiredUsb => "Wired USB",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryStatus {
    pub raw_adc: u16,
    pub millivolts: u32,
    pub stepped_percent: u8,
    pub smooth_percent: u8,
    pub charging: bool,
    pub sleeping: bool,
    pub sensor_rev: u8,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct LiveMouseEvent {
    pub profile: u8,
    pub dpi_index: u8,
    pub poll_rate_hz: u16,
    pub led_mode: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub version: u16,
    pub product: String,
    pub mode: ConnectionMode,
}

#[derive(Debug, Clone)]
pub enum HidError {
    NotConnected,
    OpenFailed(u32, String),
    IoFailed(u32, String),
    Timeout(String),
    AckMismatch(String),
}

impl fmt::Display for HidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HidError::NotConnected => write!(f, "Mouse receiver or cable not detected."),
            HidError::OpenFailed(code, path) => {
                write!(f, "Failed to open HID interface (error {code}): {path}")
            }
            HidError::IoFailed(code, msg) => write!(f, "HID I/O failed (error {code}): {msg}"),
            HidError::Timeout(msg) => write!(f, "HID timeout: {msg}"),
            HidError::AckMismatch(msg) => write!(f, "HID ACK mismatch: {msg}"),
        }
    }
}

impl std::error::Error for HidError {}

/// Compute packet checksum: sum of `pkt[2..8]` mod 256 XOR `0x66`.
pub fn compute_checksum(pkt: &[u8; REPORT_LEN]) -> u8 {
    let sum = pkt[2]
        .wrapping_add(pkt[3])
        .wrapping_add(pkt[4])
        .wrapping_add(pkt[5])
        .wrapping_add(pkt[6])
        .wrapping_add(pkt[7]);
    sum ^ 0x66
}

/// Build a zero-padded 33-byte packet with report ID `0x05`, header `0xFA`, and checksum.
pub fn build_packet(bytes_from_2: &[u8]) -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = REPORT_ID;
    for (i, b) in bytes_from_2.iter().enumerate() {
        if 2 + i < REPORT_LEN {
            pkt[2 + i] = *b;
        }
    }
    pkt[1] = compute_checksum(&pkt);
    pkt
}

/// Battery query packet (`[0x05, 0x24, 0xFA, 0x48, 0..0]`).
pub fn build_battery_query() -> [u8; REPORT_LEN] {
    build_packet(&[0xFA, 0x48])
}

/// Official SuperFrame Flick Pro voltage-to-percent curve (`raw_adc` -> stepped % & mV).
pub fn decode_battery_adc(raw_adc: u16) -> (u32, u8, u8) {
    let scaled = (raw_adc as u32) * 990;
    let millivolts = scaled / 240;

    let stepped = if millivolts >= 4200 {
        100
    } else if scaled > 0xF03BF {
        90
    } else if scaled > 0xEA5FF {
        80
    } else if scaled > 0xE483F {
        70
    } else if scaled > 0xDEA7F {
        60
    } else if scaled > 0xD8CBF {
        50
    } else if scaled > 0xCD13F {
        40
    } else if scaled > 0xC737F {
        30
    } else if scaled > 0xBB7FF {
        20
    } else {
        10
    };

    // Piecewise-linear LiPo discharge curve (1% resolution) for smoother monitoring.
    const CURVE: &[(u32, u32)] = &[
        (3100, 0),
        (3250, 10),
        (3400, 20),
        (3500, 30),
        (3600, 40),
        (3700, 50),
        (3800, 60),
        (3900, 70),
        (4000, 80),
        (4100, 90),
        (4200, 100),
    ];
    let smooth = if millivolts <= CURVE[0].0 {
        0
    } else if millivolts >= CURVE[CURVE.len() - 1].0 {
        100
    } else {
        let mut val = 100u32;
        for w in CURVE.windows(2) {
            let (v0, p0) = w[0];
            let (v1, p1) = w[1];
            if millivolts >= v0 && millivolts <= v1 {
                val = p0 + (millivolts - v0) * (p1 - p0) / (v1 - v0);
                break;
            }
        }
        val as u8
    };

    (millivolts, stepped, smooth)
}

/// Parse a `0x48` battery response packet.
pub fn parse_battery_response(rx: &[u8]) -> Option<BatteryStatus> {
    if rx.len() < 11 || rx[0] != REPORT_ID || rx[2] != 0xFA || rx[3] != 0x48 {
        return None;
    }
    let raw_adc = u16::from_le_bytes([rx[4], rx[5]]);
    let charging = rx[6] != 0;
    let sleeping = rx[4] == 0 && rx[5] == 0 && rx[6] == 0;
    let sensor_rev = rx[10];
    let (millivolts, stepped_percent, smooth_percent) = if sleeping {
        (0, 0, 0)
    } else {
        decode_battery_adc(raw_adc)
    };
    Some(BatteryStatus {
        raw_adc,
        millivolts,
        stepped_percent,
        smooth_percent,
        charging,
        sleeping,
        sensor_rev,
    })
}

pub fn poll_rate_to_code(hz: u16) -> u8 {
    match hz {
        1000 => 1,
        500 => 2,
        250 => 4,
        125 => 8,
        _ => 1,
    }
}

pub fn code_to_poll_rate(code: u8) -> u16 {
    match code {
        1 => 1000,
        2 => 500,
        4 => 250,
        8 => 125,
        _ => 1000,
    }
}

/// Parse an unsolicited `0x49` live notification packet (sent when DPI/profile button pressed).
pub fn parse_live_event(rx: &[u8]) -> Option<LiveMouseEvent> {
    if rx.len() < 8 || rx[0] != REPORT_ID || rx[2] != 0xFA || rx[3] != 0x49 {
        return None;
    }
    Some(LiveMouseEvent {
        profile: rx[4],
        dpi_index: rx[5],
        poll_rate_hz: code_to_poll_rate(rx[6]),
        led_mode: rx[7],
    })
}

/// Verify ACK packet matches `tx` per `0x460030` in `SuperFrame Flick Pro.exe`.
pub fn verify_ack(tx: &[u8; REPORT_LEN], rx: &[u8; REPORT_LEN]) -> bool {
    // Compare bytes 0, 2, 3, 4, 5, 6 (skipping checksum byte 1 and subcmd/reply flag byte 7).
    if rx[0] != tx[0]
        || rx[2] != tx[2]
        || rx[3] != tx[3]
        || rx[4] != tx[4]
        || rx[5] != tx[5]
        || rx[6] != tx[6]
    {
        return false;
    }
    if tx[3] <= 0x0A && tx[6] > 0 {
        let len = tx[6] as usize;
        if 8 + len > REPORT_LEN {
            return false;
        }
        return rx[8..8 + len] == tx[8..8 + len];
    }
    true
}

/// Convert DPI value (50..=26000) to PAW3395 raw register value (`(dpi/50)-1`, clamped).
pub fn dpi_to_raw(dpi: u32, sensor_rev: u8) -> u16 {
    let max_raw: u16 = if sensor_rev == 0x08 { 0x18F } else { 519 };
    let steps = dpi / 50;
    let raw = steps.saturating_sub(1);
    (raw.min(max_raw as u32)) as u16
}

pub fn mapped_led_mode(led_mode: u8) -> u8 {
    if (led_mode as usize) < LED_MODE_TABLE.len() {
        LED_MODE_TABLE[led_mode as usize].wrapping_add(1)
    } else {
        0x06
    }
}

/// Input parameters needed to generate the exact transaction packets for the mouse.
#[derive(Debug, Clone)]
pub struct WriteProfilePayload {
    pub active_profile: u8,
    pub scroll_speed_per_profile: [u8; 5],
    pub poll_rate_per_profile_hz: [u16; 5],
    pub active_dpi_index: u8,
    pub dpi_stages: [(bool, u32, u32); 8], // (enabled, dpi_x, dpi_y)
    pub lod_mm: u8,                        // 1 or 2
    pub debounce_ms: u8,                   // 0..=32
    pub sensor_mode: u8,                   // 0=Eco, 1=Standard, 2=Competitive
    pub motion_wake: bool,
    pub angle_snapping: bool,
    pub motion_sync: bool,
    pub ripple_control: bool,
    pub extended_sync_flags: bool,
    pub sleep_time: u16,
    pub led_mode: u8,
    pub button_table_96: [u8; 96],
    pub sensor_rev: u8,
}

/// Build the complete atomic transaction packet list (Begin -> Block 01 -> Block 02 -> Block 03 -> Commit -> End).
pub fn build_apply_transaction(p: &WriteProfilePayload) -> Vec<[u8; REPORT_LEN]> {
    let mut pkts = Vec::with_capacity(24);

    // 1. Begin transaction
    pkts.push(build_packet(&[0xFA, 0x46, 0x00]));

    // 2. Block 0x01: General / Sensor / Polling / Debounce / LOD / Wake / Active DPI
    let mut b1 = [0u8; 25];
    b1[0] = 0xFA;
    b1[1] = 0x01;
    b1[2] = 0x00;
    b1[3] = 0x00;
    b1[4] = 0x13; // 19 bytes payload
    b1[5] = 0xD1;
    // tx[8..13] -> b1[6..11]: scroll speed per profile (clamped 1..=10; 0 disables wheel!)
    for (i, &spd) in p.scroll_speed_per_profile.iter().enumerate() {
        b1[6 + i] = spd.clamp(1, 10);
    }

    // tx[13] -> b1[11]: LOD bit + optional extended sync/angle/ripple bits
    let mut flags = if p.lod_mm >= 2 { 1u8 } else { 0u8 };
    if p.extended_sync_flags {
        if p.motion_sync {
            flags |= 0x80;
        }
        if !p.angle_snapping {
            flags |= 0x40;
        }
        if !p.ripple_control {
            flags |= 0x20;
        }
    }
    b1[11] = flags;
    b1[12] = p.active_profile.min(4); // tx[14]
    b1[13] = 0; // tx[15]: LedMoveOFF
    b1[14] = p.sleep_time.min(255) as u8; // tx[16]: LedSleepTime
    b1[15] = p.debounce_ms.min(32); // tx[17]
    b1[16] = (p.sensor_mode.min(2)) | if p.motion_wake { 0x80 } else { 0x00 }; // tx[18]
    // tx[19..24] mirrors `SuperFrame Flick Pro.exe` (0x462460..0x46249a) verbatim:
    // pollrate[0], AngleValue, pollrate[2], pollrate[3], pollrate[4]. Profile 2's
    // per-profile polling slot is omitted by the official firmware protocol.
    b1[17] = poll_rate_to_code(p.poll_rate_per_profile_hz[0]); // tx[19]
    b1[18] = if p.angle_snapping { 1 } else { 0 }; // tx[20]
    b1[19] = poll_rate_to_code(p.poll_rate_per_profile_hz[2]); // tx[21]
    b1[20] = poll_rate_to_code(p.poll_rate_per_profile_hz[3]); // tx[22]
    b1[21] = poll_rate_to_code(p.poll_rate_per_profile_hz[4]); // tx[23]
    b1[22] = 0x1F; // tx[24]
    b1[23] = p.active_dpi_index.min(7); // tx[25]
    b1[24] = mapped_led_mode(p.led_mode); // tx[26]
    pkts.push(build_packet(&b1));
    pkts.push(build_packet(&[0xFA, 0x01, 0x7F, 0x00, 0x01, 0xD3, 0x1A]));

    // 3. Block 0x02: PAW3395 DPI Stages
    let enabled_count = p.dpi_stages.iter().filter(|s| s.0).count().clamp(1, 8) as u8;
    pkts.push(build_packet(&[
        0xFA,
        0x02,
        0x00,
        0x00,
        0x01,
        0xD1,
        enabled_count,
    ]));
    for (i, &(enabled, dx, dy)) in p.dpi_stages.iter().enumerate() {
        let xr = dpi_to_raw(dx, p.sensor_rev).to_le_bytes();
        let yr = dpi_to_raw(dy, p.sensor_rev).to_le_bytes();
        pkts.push(build_packet(&[
            0xFA,
            0x02,
            (1 + i * 5) as u8,
            0x00,
            0x05,
            0xD2,
            if enabled { 1 } else { 0 },
            xr[0],
            xr[1],
            yr[0],
            yr[1],
        ]));
    }
    pkts.push(build_packet(&[0xFA, 0x02, 0x7F, 0x00, 0x01, 0xD3, 0x1A]));

    // 4. Block 0x03: Button Remapping (96 bytes in 4 x 24-byte chunks)
    pkts.push(build_packet(&[
        0xFA, 0x03, 0x00, 0x00, 0x02, 0xD1, 0x0A, 0x00,
    ]));
    for chunk_idx in 0..4usize {
        let addr = (2 + chunk_idx * 24) as u8;
        let mut msg = [0u8; 30];
        msg[0] = 0xFA;
        msg[1] = 0x03;
        msg[2] = addr;
        msg[3] = 0x00;
        msg[4] = 0x18; // 24 bytes
        msg[5] = 0xD2;
        msg[6..30].copy_from_slice(&p.button_table_96[chunk_idx * 24..(chunk_idx + 1) * 24]);
        pkts.push(build_packet(&msg));
    }
    pkts.push(build_packet(&[
        0xFA, 0x03, 0x62, 0x00, 0x04, 0xD2, 0xFF, 0xFF, 0xFF, 0xFF,
    ]));
    pkts.push(build_packet(&[0xFA, 0x03, 0x7F, 0x00, 0x01, 0xD3, 0x1A]));

    // 5. Commit sequence (`0x461400`)
    for mask in [0x04u8, 0x01, 0x02, 0x08, 0x10] {
        pkts.push(build_packet(&[0xFA, 0x40, 0xF3, mask]));
    }

    // 6. End transaction
    pkts.push(build_packet(&[0xFA, 0x46, 0x01]));

    pkts
}

/// RAII wrapper for a Win32 HANDLE.
#[cfg(windows)]
struct OwnedHandle(HANDLE);

#[cfg(windows)]
impl OwnedHandle {
    fn is_valid(&self) -> bool {
        !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE
    }
}

#[cfg(windows)]
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if self.is_valid() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
unsafe impl Send for OwnedHandle {}

/// Enumerate connected SuperFrame Flick Pro vendor HID `col04` interfaces.
#[cfg(windows)]
pub fn enumerate_devices() -> Vec<DeviceInfo> {
    let mut results = Vec::new();
    unsafe {
        let mut guid = std::mem::zeroed();
        HidD_GetHidGuid(&mut guid);
        let hdev = SetupDiGetClassDevsW(
            &guid,
            ptr::null(),
            ptr::null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        );
        if hdev == INVALID_HANDLE_VALUE as isize {
            return results;
        }

        let mut ifdata: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
        ifdata.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
        let mut index = 0u32;

        while SetupDiEnumDeviceInterfaces(hdev, ptr::null(), &guid, index, &mut ifdata) != 0 {
            index += 1;
            let mut req_size = 0u32;
            SetupDiGetDeviceInterfaceDetailW(
                hdev,
                &ifdata,
                ptr::null_mut(),
                0,
                &mut req_size,
                ptr::null_mut(),
            );
            if req_size < 8 {
                continue;
            }
            let mut buf = vec![0u8; req_size as usize];
            let cb_size: u32 = if cfg!(target_pointer_width = "64") {
                8
            } else {
                6
            };
            ptr::write_unaligned(buf.as_mut_ptr() as *mut u32, cb_size);

            if SetupDiGetDeviceInterfaceDetailW(
                hdev,
                &ifdata,
                buf.as_mut_ptr() as *mut _,
                req_size,
                ptr::null_mut(),
                ptr::null_mut(),
            ) == 0
            {
                continue;
            }

            // Read null-terminated UTF-16 DevicePath starting at byte offset 4.
            let path_bytes = &buf[4..];
            let u16_slice = std::slice::from_raw_parts(
                path_bytes.as_ptr() as *const u16,
                path_bytes.len() / 2,
            );
            let nul_pos = u16_slice.iter().position(|&c| c == 0).unwrap_or(u16_slice.len());
            let path = OsString::from_wide(&u16_slice[..nul_pos])
                .to_string_lossy()
                .to_string();

            let lower = path.to_lowercase();
            if !lower.contains("vid_248a") {
                continue;
            }
            if !lower.contains("pid_fa02") && !lower.contains("pid_fb01") {
                continue;
            }

            let mut wide_path: Vec<u16> = path.encode_utf16().collect();
            wide_path.push(0);
            let h = OwnedHandle(CreateFileW(
                wide_path.as_ptr(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                ptr::null(),
                OPEN_EXISTING,
                0,
                ptr::null_mut(),
            ));
            if !h.is_valid() {
                continue;
            }

            let mut attrs: HIDD_ATTRIBUTES = std::mem::zeroed();
            attrs.Size = std::mem::size_of::<HIDD_ATTRIBUTES>() as u32;
            if HidD_GetAttributes(h.0, &mut attrs) == 0 {
                continue;
            }

            let mut ppd = 0isize;
            let mut caps: HIDP_CAPS = std::mem::zeroed();
            if HidD_GetPreparsedData(h.0, &mut ppd) != 0 {
                HidP_GetCaps(ppd, &mut caps);
                HidD_FreePreparsedData(ppd);
            }

            // Only pick the vendor 33-byte control collection (col04: UsagePage 0x0001, Usage 0x0000).
            if caps.InputReportByteLength as usize != REPORT_LEN
                || caps.OutputReportByteLength as usize != REPORT_LEN
            {
                continue;
            }
            if attrs.VendorID != VID_SUPERFRAME {
                continue;
            }

            let mut prod_buf = [0u16; 128];
            let product = if HidD_GetProductString(
                h.0,
                prod_buf.as_mut_ptr() as *mut _,
                (prod_buf.len() * 2) as u32,
            ) != 0
            {
                let len = prod_buf.iter().position(|&c| c == 0).unwrap_or(prod_buf.len());
                String::from_utf16_lossy(&prod_buf[..len])
            } else {
                String::from("SuperFrame Flick Pro")
            };

            let mode = match attrs.ProductID {
                PID_WIRED => ConnectionMode::WiredUsb,
                PID_WIRELESS => ConnectionMode::Wireless24g,
                _ => continue,
            };

            results.push(DeviceInfo {
                path,
                vid: attrs.VendorID,
                pid: attrs.ProductID,
                version: attrs.VersionNumber,
                product,
                mode,
            });
        }

        SetupDiDestroyDeviceInfoList(hdev);
    }
    // Prefer wired USB if both happen to be plugged in.
    results.sort_by_key(|d| if d.mode == ConnectionMode::WiredUsb { 0 } else { 1 });
    results
}

#[cfg(windows)]
pub struct HidConnection {
    handle: OwnedHandle,
    event: OwnedHandle,
    pub info: DeviceInfo,
}

#[cfg(windows)]
impl HidConnection {
    pub fn open_first() -> Result<Self, HidError> {
        let devices = enumerate_devices();
        let info = devices.into_iter().next().ok_or(HidError::NotConnected)?;
        Self::open(info)
    }

    pub fn open(info: DeviceInfo) -> Result<Self, HidError> {
        unsafe {
            let mut wide: Vec<u16> = info.path.encode_utf16().collect();
            wide.push(0);
            let h = OwnedHandle(CreateFileW(
                wide.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                ptr::null_mut(),
            ));
            if !h.is_valid() {
                return Err(HidError::OpenFailed(GetLastError(), info.path));
            }
            let ev = OwnedHandle(CreateEventW(ptr::null(), 1, 0, ptr::null()));
            if !ev.is_valid() {
                return Err(HidError::OpenFailed(GetLastError(), "CreateEventW".into()));
            }
            Ok(Self {
                handle: h,
                event: ev,
                info,
            })
        }
    }

    pub fn write_report(&self, pkt: &[u8; REPORT_LEN], timeout_ms: u32) -> Result<(), HidError> {
        unsafe {
            ResetEvent(self.event.0);
            let mut ov: OVERLAPPED = std::mem::zeroed();
            ov.hEvent = self.event.0;
            let mut written = 0u32;
            let ok = WriteFile(
                self.handle.0,
                pkt.as_ptr(),
                REPORT_LEN as u32,
                &mut written,
                &mut ov,
            );
            if ok == 0 {
                let err = GetLastError();
                if err != ERROR_IO_PENDING {
                    return Err(HidError::IoFailed(err, "WriteFile".into()));
                }
                let wait = WaitForSingleObject(self.event.0, timeout_ms);
                if wait != WAIT_OBJECT_0 {
                    CancelIo(self.handle.0);
                    let _ = GetOverlappedResult(self.handle.0, &ov, &mut written, 1);
                    return Err(HidError::Timeout("WriteFile timed out".into()));
                }
                if GetOverlappedResult(self.handle.0, &ov, &mut written, 0) == 0 {
                    return Err(HidError::IoFailed(
                        GetLastError(),
                        "GetOverlappedResult(write)".into(),
                    ));
                }
            }
            if written as usize != REPORT_LEN {
                return Err(HidError::IoFailed(
                    0,
                    format!("Short write: {written}/{REPORT_LEN}"),
                ));
            }
            Ok(())
        }
    }

    /// Read a single 33-byte input report. Returns `Ok(None)` on timeout.
    pub fn read_report_timeout(
        &self,
        timeout_ms: u32,
    ) -> Result<Option<[u8; REPORT_LEN]>, HidError> {
        unsafe {
            ResetEvent(self.event.0);
            let mut ov: OVERLAPPED = std::mem::zeroed();
            ov.hEvent = self.event.0;
            let mut rx = [0u8; REPORT_LEN];
            let mut readn = 0u32;
            let ok = ReadFile(
                self.handle.0,
                rx.as_mut_ptr(),
                REPORT_LEN as u32,
                &mut readn,
                &mut ov,
            );
            if ok == 0 {
                let err = GetLastError();
                if err != ERROR_IO_PENDING {
                    return Err(HidError::IoFailed(err, "ReadFile".into()));
                }
                let wait = WaitForSingleObject(self.event.0, timeout_ms);
                if wait != WAIT_OBJECT_0 {
                    CancelIo(self.handle.0);
                    // Wait briefly for cancellation/completion; keep the report if it raced and completed.
                    let completed = GetOverlappedResult(self.handle.0, &ov, &mut readn, 1);
                    if completed != 0 && readn > 0 {
                        return Ok(Some(rx));
                    }
                    return Ok(None);
                }
                if GetOverlappedResult(self.handle.0, &ov, &mut readn, 0) == 0 {
                    return Err(HidError::IoFailed(
                        GetLastError(),
                        "GetOverlappedResult(read)".into(),
                    ));
                }
            }
            if readn == 0 {
                return Ok(None);
            }
            Ok(Some(rx))
        }
    }

    /// Query battery status (read-only).
    pub fn query_battery(&self) -> Result<BatteryStatus, HidError> {
        let tx = build_battery_query();
        for _attempt in 0..3 {
            self.write_report(&tx, 300)?;
            std::thread::sleep(std::time::Duration::from_millis(12));
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(250);
            while std::time::Instant::now() < deadline {
                match self.read_report_timeout(120)? {
                    Some(rx) => {
                        if let Some(status) = parse_battery_response(&rx) {
                            return Ok(status);
                        }
                    }
                    None => break,
                }
            }
        }
        Err(HidError::Timeout("No battery response (0x48)".into()))
    }

    /// Send a single command packet and verify its ACK with up to 3 retries.
    pub fn send_and_verify(&self, tx: &[u8; REPORT_LEN]) -> Result<(), HidError> {
        for attempt in 0..3 {
            self.write_report(tx, 300)?;
            std::thread::sleep(std::time::Duration::from_millis(6));
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(180);
            while std::time::Instant::now() < deadline {
                if let Some(rx) = self.read_report_timeout(150)? {
                    // Skip unsolicited 0x48 / 0x49 notifications while waiting for ACK.
                    if rx[3] == 0x48 || rx[3] == 0x49 {
                        continue;
                    }
                    if verify_ack(tx, &rx) {
                        return Ok(());
                    }
                    // Continue draining stale packets before retrying.
                } else {
                    break;
                }
            }
            if attempt < 2 {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        Err(HidError::AckMismatch(format!(
            "Command {:02X} {:02X} {:02X} failed verification",
            tx[2], tx[3], tx[4]
        )))
    }

    /// Apply a full profile transaction atomically to the mouse.
    pub fn apply_profile(
        &self,
        payload: &WriteProfilePayload,
    ) -> Result<(usize, Vec<String>), HidError> {
        let pkts = build_apply_transaction(payload);
        let mut logs = Vec::with_capacity(pkts.len());
        let end_pkt = pkts.last();
        for (idx, pkt) in pkts.iter().enumerate() {
            if let Err(e) = self.send_and_verify(pkt) {
                // Always close an open transaction with End (FA 46 01) if a middle packet fails.
                if idx > 0 && idx + 1 < pkts.len() {
                    if let Some(end) = end_pkt {
                        let _ = self.send_and_verify(end);
                    }
                }
                return Err(e);
            }
            logs.push(format!(
                "TX[{:02}] {:02X} {:02X} {:02X} {:02X} {:02X} {:02X} -> ACK",
                idx, pkt[0], pkt[1], pkt[2], pkt[3], pkt[4], pkt[5]
            ));
        }
        Ok((pkts.len(), logs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_and_battery_query_match_live_capture() {
        let tx = build_battery_query();
        assert_eq!(tx[0], 0x05);
        assert_eq!(tx[1], 0x24);
        assert_eq!(tx[2], 0xFA);
        assert_eq!(tx[3], 0x48);
        assert!(tx[4..].iter().all(|&b| b == 0));
    }

    #[test]
    fn battery_response_curve_matches_official_thresholds() {
        // Exact live capture from SuperFrame Flick Pro: 05 24 fa 48 fd 03 00 00 01 fb 07
        let mut rx = [0u8; 33];
        rx[..11].copy_from_slice(&[0x05, 0x24, 0xFA, 0x48, 0xFD, 0x03, 0x00, 0x00, 0x01, 0xFB, 0x07]);
        let st = parse_battery_response(&rx).expect("valid 0x48 packet");
        assert_eq!(st.raw_adc, 0x03FD);
        assert_eq!(st.millivolts, 4211);
        assert_eq!(st.stepped_percent, 100);
        assert_eq!(st.smooth_percent, 100);
        assert!(!st.charging);
        assert!(!st.sleeping);
        assert_eq!(st.sensor_rev, 0x07);

        // Exact threshold boundary checks (scaled = raw_adc * 990, mv = scaled / 240)
        assert_eq!(decode_battery_adc(1019).1, 100); // 4203mV -> 100%
        assert_eq!(decode_battery_adc(1018).1, 90);  // 4199mV -> 90%
        assert_eq!(decode_battery_adc(994).1, 90);   // 4100mV -> 90%
        assert_eq!(decode_battery_adc(993).1, 80);   // 4096mV -> 80%
        assert_eq!(decode_battery_adc(970).1, 80);   // 4001mV -> 80%
        assert_eq!(decode_battery_adc(969).1, 70);   // 3997mV -> 70%
        assert_eq!(decode_battery_adc(946).1, 70);   // 3902mV -> 70%
        assert_eq!(decode_battery_adc(945).1, 60);   // 3898mV -> 60%
        assert_eq!(decode_battery_adc(922).1, 60);   // 3803mV -> 60%
        assert_eq!(decode_battery_adc(921).1, 50);   // 3799mV -> 50%
        assert_eq!(decode_battery_adc(897).1, 50);   // 3700mV -> 50%
        assert_eq!(decode_battery_adc(896).1, 40);   // 3696mV -> 40%
        assert_eq!(decode_battery_adc(849).1, 40);   // 3502mV -> 40%
        assert_eq!(decode_battery_adc(848).1, 30);   // 3498mV -> 30%
        assert_eq!(decode_battery_adc(825).1, 30);   // 3403mV -> 30%
        assert_eq!(decode_battery_adc(824).1, 20);   // 3399mV -> 20%
        assert_eq!(decode_battery_adc(776).1, 20);   // 3201mV -> 20%
        assert_eq!(decode_battery_adc(775).1, 10);   // 3196mV -> 10%
    }

    #[test]
    fn battery_sleeping_detected() {
        let rx = build_packet(&[0xFA, 0x48, 0, 0, 0]);
        let st = parse_battery_response(&rx).unwrap();
        assert!(st.sleeping);
        assert_eq!(st.stepped_percent, 0);
    }

    #[test]
    fn dpi_raw_math_and_rev8_clamp() {
        assert_eq!(dpi_to_raw(50, 0x07), 0);
        assert_eq!(dpi_to_raw(800, 0x07), 15);
        assert_eq!(dpi_to_raw(1200, 0x07), 23);
        assert_eq!(dpi_to_raw(26000, 0x07), 519);
        assert_eq!(dpi_to_raw(30000, 0x07), 519);
        assert_eq!(dpi_to_raw(26000, 0x08), 0x18F);
        assert_eq!(dpi_to_raw(20000, 0x08), 399);
    }

    #[test]
    fn apply_transaction_packet_structure() {
        let mut table = [0u8; 96];
        table[0..4].copy_from_slice(&[0x81, 0, 0, 0]);
        table[4..8].copy_from_slice(&[0x82, 0, 0, 0]);
        table[8..12].copy_from_slice(&[0x83, 0, 0, 0]);
        table[12..16].copy_from_slice(&[0x84, 0, 0, 0]);
        table[16..20].copy_from_slice(&[0x85, 0, 0, 0]);
        table[20..24].copy_from_slice(&[0x88, 0, 0, 0]);
        table[88..92].copy_from_slice(&[0x8C, 0, 0, 0]); // hw slot 22: Scroll Down (ScrollRev=1)
        table[92..96].copy_from_slice(&[0x8B, 0, 0, 0]); // hw slot 23: Scroll Up (ScrollRev=1)

        let payload = WriteProfilePayload {
            active_profile: 0,
            scroll_speed_per_profile: [1, 1, 0, 1, 1], // 0 should clamp to 1
            poll_rate_per_profile_hz: [1000; 5],
            active_dpi_index: 0,
            dpi_stages: [
                (true, 800, 800),
                (true, 1600, 1600),
                (true, 3200, 3200),
                (false, 6400, 6400),
                (false, 12000, 12000),
                (false, 16000, 16000),
                (false, 20000, 20000),
                (false, 26000, 26000),
            ],
            lod_mm: 1,
            debounce_ms: 8,
            sensor_mode: 2,
            motion_wake: true,
            angle_snapping: false,
            motion_sync: false,
            ripple_control: false,
            extended_sync_flags: false,
            sleep_time: 1,
            led_mode: 9,
            button_table_96: table,
            sensor_rev: 0x07,
        };

        let pkts = build_apply_transaction(&payload);
        // 1 begin + 2 b1 + 10 b2 + 7 b3 + 5 commit + 1 end = 26 packets
        assert_eq!(pkts.len(), 26);
        assert_eq!(&pkts[0][2..5], &[0xFA, 0x46, 0x00]);
        // Block 0x01
        assert_eq!(&pkts[1][2..8], &[0xFA, 0x01, 0x00, 0x00, 0x13, 0xD1]);
        assert_eq!(&pkts[1][8..13], &[1, 1, 1, 1, 1]); // scroll speeds (clamped >= 1)
        assert_eq!(pkts[1][15], 0); // LedMoveOFF
        assert_eq!(pkts[1][16], 1); // LedSleepTime
        assert_eq!(pkts[1][17], 8); // debounce
        assert_eq!(pkts[1][18], 2 | 0x80); // competitive + motion wake
        assert_eq!(pkts[1][19], 1); // 1000Hz
        assert_eq!(pkts[1][24], 0x1F);
        assert_eq!(pkts[1][26], 0x06); // LED mode 9 -> 5 + 1
        assert_eq!(&pkts[2][2..9], &[0xFA, 0x01, 0x7F, 0x00, 0x01, 0xD3, 0x1A]);
        // Block 0x02 DPI
        assert_eq!(&pkts[3][2..9], &[0xFA, 0x02, 0x00, 0x00, 0x01, 0xD1, 3]);
        assert_eq!(&pkts[4][2..13], &[0xFA, 0x02, 1, 0, 0x05, 0xD2, 1, 15, 0, 15, 0]);
        assert_eq!(&pkts[12][2..9], &[0xFA, 0x02, 0x7F, 0x00, 0x01, 0xD3, 0x1A]);
        // Block 0x03 Buttons
        assert_eq!(&pkts[13][2..10], &[0xFA, 0x03, 0x00, 0x00, 0x02, 0xD1, 0x0A, 0x00]);
        assert_eq!(&pkts[14][2..8], &[0xFA, 0x03, 2, 0, 0x18, 0xD2]);
        assert_eq!(&pkts[14][8..12], &[0x81, 0, 0, 0]);
        assert_eq!(&pkts[17][2..8], &[0xFA, 0x03, 74, 0, 0x18, 0xD2]);
        assert_eq!(&pkts[17][24..32], &[0x8C, 0, 0, 0, 0x8B, 0, 0, 0]);
        assert_eq!(
            &pkts[18][2..12],
            &[0xFA, 0x03, 0x62, 0x00, 0x04, 0xD2, 0xFF, 0xFF, 0xFF, 0xFF]
        );
        // Commit & end
        assert_eq!(&pkts[20][2..6], &[0xFA, 0x40, 0xF3, 0x04]);
        assert_eq!(&pkts[24][2..6], &[0xFA, 0x40, 0xF3, 0x10]);
        assert_eq!(&pkts[25][2..5], &[0xFA, 0x46, 0x01]);
    }

    #[test]
    fn ack_verification_logic() {
        let tx = build_packet(&[0xFA, 0x02, 1, 0, 0x05, 0xD2, 1, 15, 0, 15, 0]);
        let mut rx = tx;
        rx[1] = 0xAA; // checksum ignored
        rx[7] = 0x00; // subcmd/reply flag ignored
        assert!(verify_ack(&tx, &rx));
        rx[9] = 16; // payload mismatch
        assert!(!verify_ack(&tx, &rx));
    }

    #[test]
    fn live_event_parsing() {
        let rx = build_packet(&[0xFA, 0x49, 0x01, 0x02, 0x04, 0x09]);
        let ev = parse_live_event(&rx).unwrap();
        assert_eq!(ev.profile, 1);
        assert_eq!(ev.dpi_index, 2);
        assert_eq!(ev.poll_rate_hz, 250);
        assert_eq!(ev.led_mode, 9);
    }
}
