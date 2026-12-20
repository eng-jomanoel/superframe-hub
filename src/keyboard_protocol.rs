use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::ffi::OsString;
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

pub const VID_ZXW: u16 = 0x5566;
pub const PID_RIBBON: u16 = 0x0008;
pub const KB_REPORT_LEN: usize = 65;

pub fn kb_mode_name(mode: u8) -> &'static str {
    match mode {
        1 => "Spectrum",
        2 => "Gradient",
        3 => "Static",
        4 => "Breathe",
        5 => "Flower",
        6 => "Wave",
        7 => "Wave Up",
        8 => "Vortex",
        9 => "Tide",
        10 => "Glisten",
        11 => "Ripple",
        12 => "Ripple On",
        13 => "Single",
        14 => "Cell",
        15 => "Knock",
        16 => "Across",
        17 => "Rain",
        18 => "Star",
        19 => "Firework",
        20 => "Wave Bar",
        _ => "Unknown",
    }
}

pub fn kb_side_mode_name(mode: u8) -> &'static str {
    match mode {
        0 => "Rainbow",
        1 => "Color Cycle",
        2 => "Breathing",
        3 => "Static",
        _ => "Custom",
    }
}

pub fn kb_side_color_name(color: u8) -> &'static str {
    match color {
        0 => "Red / Salmon",
        1 => "Orange",
        2 => "Yellow",
        3 => "Green",
        4 => "Cyan",
        5 => "Blue",
        6 => "Purple",
        7 => "White",
        _ => "Custom",
    }
}

fn default_side_brightness() -> u8 {
    100
}

fn default_knob_volume_mode() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeyboardLighting {
    pub mode: u8,       // 1..=20
    pub brightness: u8, // 0..=100
    pub speed: u8,      // 0..=4 (0=slowest, 4=fastest)
    pub direction: u8,  // 0=forward/left, 1=reverse/right
    pub colorful: bool, // true=rainbow, false=single RGB color
    pub r: u8,
    pub g: u8,
    pub b: u8,
    #[serde(default = "default_side_brightness")]
    pub side_brightness: u8, // 0..=100 (byte 21)
    #[serde(default)]
    pub side_mode: u8, // 0=Rainbow, 1=Color Cycle, 2=Breathing, 3=Static (byte 22)
    #[serde(default)]
    pub side_color: u8, // 0..=7 static color preset when side_mode == 3 (byte 24)
    #[serde(default = "default_knob_volume_mode")]
    pub knob_volume_mode: bool, // true=0xFF Volume Control, false=0x00 Side RGB Brightness (byte 20)
    pub disable_win: bool,
    pub disable_alttab: bool,
    pub disable_altf4: bool,
}

impl Default for KeyboardLighting {
    fn default() -> Self {
        Self {
            mode: 3,
            brightness: 100,
            speed: 3,
            direction: 0,
            colorful: false,
            r: 0x22,
            g: 0xD3,
            b: 0xEE,
            side_brightness: 100,
            side_mode: 0,
            side_color: 0,
            knob_volume_mode: true,
            disable_win: false,
            disable_alttab: false,
            disable_altf4: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardDeviceInfo {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub product: String,
}

/// Compute ZXWMicroChip 65-byte report checksum: sum of `pkt[5..65]` mod 256.
pub fn compute_kb_checksum(pkt: &[u8; KB_REPORT_LEN]) -> u8 {
    pkt[5..KB_REPORT_LEN]
        .iter()
        .fold(0u8, |acc, &b| acc.wrapping_add(b))
}

/// Build a zero-padded 65-byte packet with Report ID `0x00`, sync `0x55`, and checksum in `pkt[4]`.
pub fn build_kb_packet(bytes_from_2: &[u8]) -> [u8; KB_REPORT_LEN] {
    let mut pkt = [0u8; KB_REPORT_LEN];
    pkt[0] = 0x00;
    pkt[1] = 0x55;
    for (i, &b) in bytes_from_2.iter().enumerate() {
        if 2 + i < KB_REPORT_LEN {
            pkt[2 + i] = b;
        }
    }
    pkt[4] = compute_kb_checksum(&pkt);
    pkt
}

/// Parse a 65-byte `0xAA 0x05` lighting configuration response.
pub fn parse_lighting_response(rx: &[u8; KB_REPORT_LEN]) -> Option<KeyboardLighting> {
    if rx[1] != 0xAA || rx[2] != 0x05 {
        return None;
    }
    let game_disable = rx[26];
    Some(KeyboardLighting {
        mode: rx[11],
        brightness: rx[12].min(100),
        speed: 4u8.saturating_sub(rx[13].min(4)),
        direction: if rx[14] != 0 { 1 } else { 0 },
        colorful: rx[15] != 0,
        r: rx[17],
        g: rx[18],
        b: rx[19],
        knob_volume_mode: rx[20] != 0,
        side_brightness: rx[21].min(100),
        side_mode: rx[22],
        side_color: if rx[22] == 3 { rx[24] } else { 0 },
        disable_win: (game_disable & 0x01) != 0,
        disable_alttab: (game_disable & 0x02) != 0,
        disable_altf4: (game_disable & 0x04) != 0,
    })
}

/// Build a `55 06` write packet using read-modify-write on top of the live `55 05` reply.
pub fn build_lighting_write_packet(
    template: &[u8; KB_REPORT_LEN],
    cfg: &KeyboardLighting,
) -> [u8; KB_REPORT_LEN] {
    let mut tx = *template;
    tx[0] = 0x00;
    tx[1] = 0x55;
    tx[2] = 0x06;
    tx[3] = 0x00;
    tx[11] = cfg.mode.clamp(1, 20);
    tx[12] = cfg.brightness.min(100);
    tx[13] = 4u8.saturating_sub(cfg.speed.min(4));
    tx[14] = if cfg.direction != 0 { 1 } else { 0 };
    tx[15] = if cfg.colorful { 1 } else { 0 };
    tx[16] = 0x00;
    tx[17] = cfg.r;
    tx[18] = cfg.g;
    tx[19] = cfg.b;
    tx[20] = if cfg.knob_volume_mode { 0xFF } else { 0x00 };
    tx[21] = cfg.side_brightness.min(100);
    let side_mode = if cfg.side_mode <= 3 {
        cfg.side_mode
    } else {
        0
    };
    tx[22] = side_mode;
    if side_mode == 3 {
        tx[24] = if cfg.side_color <= 7 {
            cfg.side_color
        } else {
            0
        };
    }
    let mut game_disable = template[26] & !0x07;
    if cfg.disable_win {
        game_disable |= 0x01;
    }
    if cfg.disable_alttab {
        game_disable |= 0x02;
    }
    if cfg.disable_altf4 {
        game_disable |= 0x04;
    }
    tx[26] = game_disable;
    tx[4] = compute_kb_checksum(&tx);
    tx
}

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

/// Enumerate connected SuperFrame Ribbon RGB (`VID_5566&PID_0008&MI_02`, 65-byte reports).
#[cfg(windows)]
pub fn enumerate_keyboards() -> Vec<KeyboardDeviceInfo> {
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
            if !lower.contains("vid_5566") || !lower.contains("pid_0008") || !lower.contains("mi_02")
            {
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
            if attrs.VendorID != VID_ZXW || attrs.ProductID != PID_RIBBON {
                continue;
            }

            let mut ppd = 0isize;
            let mut caps: HIDP_CAPS = std::mem::zeroed();
            if HidD_GetPreparsedData(h.0, &mut ppd) != 0 {
                HidP_GetCaps(ppd, &mut caps);
                HidD_FreePreparsedData(ppd);
            }
            if caps.InputReportByteLength as usize != KB_REPORT_LEN
                || caps.OutputReportByteLength as usize != KB_REPORT_LEN
            {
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
                String::from("SuperFrame Ribbon RGB")
            };

            results.push(KeyboardDeviceInfo {
                path,
                vid: attrs.VendorID,
                pid: attrs.ProductID,
                product,
            });
        }

        SetupDiDestroyDeviceInfoList(hdev);
    }
    results
}

#[cfg(windows)]
pub struct KeyboardConnection {
    handle: OwnedHandle,
    event: OwnedHandle,
    pub info: KeyboardDeviceInfo,
}

#[cfg(windows)]
impl KeyboardConnection {
    pub fn open_first() -> Result<Self, String> {
        let devs = enumerate_keyboards();
        let info = devs
            .into_iter()
            .next()
            .ok_or_else(|| "SuperFrame Ribbon RGB (5566:0008 MI_02) not found.".to_string())?;
        Self::open(info)
    }

    pub fn open(info: KeyboardDeviceInfo) -> Result<Self, String> {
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
                return Err(format!(
                    "Failed to open keyboard HID (error {})",
                    GetLastError()
                ));
            }
            let ev = OwnedHandle(CreateEventW(ptr::null(), 1, 0, ptr::null()));
            if !ev.is_valid() {
                return Err(format!("CreateEventW failed (error {})", GetLastError()));
            }
            Ok(Self {
                handle: h,
                event: ev,
                info,
            })
        }
    }

    fn xfer(&self, tx: &[u8; KB_REPORT_LEN]) -> Result<[u8; KB_REPORT_LEN], String> {
        unsafe {
            ResetEvent(self.event.0);
            let mut ov: OVERLAPPED = std::mem::zeroed();
            ov.hEvent = self.event.0;
            let mut written = 0u32;
            let ok = WriteFile(
                self.handle.0,
                tx.as_ptr(),
                KB_REPORT_LEN as u32,
                &mut written,
                &mut ov,
            );
            if ok == 0 {
                let err = GetLastError();
                if err != ERROR_IO_PENDING {
                    return Err(format!("Keyboard WriteFile failed (error {err})"));
                }
                if WaitForSingleObject(self.event.0, 400) != WAIT_OBJECT_0 {
                    CancelIo(self.handle.0);
                    let _ = GetOverlappedResult(self.handle.0, &ov, &mut written, 1);
                    return Err("Keyboard WriteFile timed out".into());
                }
                if GetOverlappedResult(self.handle.0, &ov, &mut written, 0) == 0 {
                    return Err(format!(
                        "Keyboard write overlapped error {}",
                        GetLastError()
                    ));
                }
            }

            std::thread::sleep(std::time::Duration::from_millis(12));

            let mut rx = [0u8; KB_REPORT_LEN];
            ResetEvent(self.event.0);
            let mut ov2: OVERLAPPED = std::mem::zeroed();
            ov2.hEvent = self.event.0;
            let mut readn = 0u32;
            let ok2 = ReadFile(
                self.handle.0,
                rx.as_mut_ptr(),
                KB_REPORT_LEN as u32,
                &mut readn,
                &mut ov2,
            );
            if ok2 == 0 {
                let err = GetLastError();
                if err != ERROR_IO_PENDING {
                    return Err(format!("Keyboard ReadFile failed (error {err})"));
                }
                if WaitForSingleObject(self.event.0, 350) != WAIT_OBJECT_0 {
                    CancelIo(self.handle.0);
                    let _ = GetOverlappedResult(self.handle.0, &ov2, &mut readn, 1);
                    return Err("Keyboard ReadFile timed out".into());
                }
                if GetOverlappedResult(self.handle.0, &ov2, &mut readn, 0) == 0 {
                    return Err(format!(
                        "Keyboard read overlapped error {}",
                        GetLastError()
                    ));
                }
            }
            if rx[1] != 0xAA {
                return Err(format!(
                    "Keyboard NACK (cmd={:#04X}, reply[1]={:#04X})",
                    tx[2], rx[1]
                ));
            }
            Ok(rx)
        }
    }

    /// Read current lighting configuration from the keyboard (read-only: `55 01 -> 55 05 -> 55 02`).
    pub fn read_lighting(&self) -> Result<KeyboardLighting, String> {
        let begin = build_kb_packet(&[0x01]);
        let query = build_kb_packet(&[0x05, 0x00, 0x00, 0x20]);
        let end = build_kb_packet(&[0x02]);

        self.xfer(&begin)?;
        let rx_res = self.xfer(&query);
        let _ = self.xfer(&end);
        let rx = rx_res?;
        parse_lighting_response(&rx).ok_or_else(|| "Invalid 0x05 lighting response".into())
    }

    /// Apply lighting using safe read-modify-write (`55 01 -> 55 05 -> 55 06 -> 55 02`).
    pub fn apply_lighting(&self, cfg: &KeyboardLighting) -> Result<(), String> {
        let begin = build_kb_packet(&[0x01]);
        let query = build_kb_packet(&[0x05, 0x00, 0x00, 0x20]);
        let end = build_kb_packet(&[0x02]);

        self.xfer(&begin)?;
        let template = match self.xfer(&query) {
            Ok(r) if r[2] == 0x05 => r,
            Ok(r) => {
                let _ = self.xfer(&end);
                return Err(format!(
                    "Unexpected lighting reply command ({:#04X})",
                    r[2]
                ));
            }
            Err(e) => {
                let _ = self.xfer(&end);
                return Err(e);
            }
        };
        let write_pkt = build_lighting_write_packet(&template, cfg);
        let wr_res = self.xfer(&write_pkt);
        let end_res = self.xfer(&end);
        wr_res?;
        end_res?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kb_checksum_matches_live_packets() {
        let p1 = build_kb_packet(&[0x01]);
        assert_eq!(&p1[0..5], &[0x00, 0x55, 0x01, 0x00, 0x00]);

        let p5 = build_kb_packet(&[0x05, 0x00, 0x00, 0x20]);
        assert_eq!(&p5[0..6], &[0x00, 0x55, 0x05, 0x00, 0x20, 0x20]);

        let p2 = build_kb_packet(&[0x02]);
        assert_eq!(&p2[0..5], &[0x00, 0x55, 0x02, 0x00, 0x00]);
    }

    #[test]
    fn parse_live_55_05_response() {
        let mut rx = [0u8; KB_REPORT_LEN];
        let sample = [
            0x00, 0xaa, 0x05, 0x00, 0x02, 0x20, 0x00, 0x00, 0x00, 0x02, 0xaa, 0x01, 0x64, 0x01,
            0x00, 0x01, 0x00, 0x38, 0xe3, 0xed, 0x00, 0x64, 0x00, 0x00, 0x67, 0x04, 0x00,
        ];
        rx[..sample.len()].copy_from_slice(&sample);
        let st = parse_lighting_response(&rx).expect("valid lighting reply");
        assert_eq!(st.mode, 1);
        assert_eq!(st.brightness, 100);
        assert_eq!(st.speed, 3);
        assert_eq!(st.direction, 0);
        assert!(st.colorful);
        assert_eq!((st.r, st.g, st.b), (0x38, 0xE3, 0xED));
        assert!(!st.knob_volume_mode);
        assert_eq!(st.side_brightness, 100);
        assert_eq!(st.side_mode, 0);
        assert!(!st.disable_win);
        assert!(!st.disable_alttab);
        assert!(!st.disable_altf4);

        let mut rx_vol = [0u8; KB_REPORT_LEN];
        let sample_vol = [
            0x00, 0xaa, 0x05, 0x00, 0xcb, 0x20, 0x00, 0x00, 0x00, 0x02, 0xaa, 0x03, 0x64, 0x04,
            0x00, 0x00, 0x00, 0x00, 0xff, 0xaa, 0xff, 0x00, 0x00, 0x00, 0x92, 0x04, 0x00,
        ];
        rx_vol[..sample_vol.len()].copy_from_slice(&sample_vol);
        let st2 = parse_lighting_response(&rx_vol).expect("valid volume-mode reply");
        assert!(st2.knob_volume_mode);
        assert_eq!(st2.side_brightness, 0);
        assert_eq!(st2.side_mode, 0);

        let mut rx_side = [0u8; KB_REPORT_LEN];
        let sample_side = [
            0x00, 0xaa, 0x05, 0x00, 0xcb, 0x20, 0x00, 0x00, 0x00, 0x02, 0xaa, 0x03, 0x64, 0x04,
            0x00, 0x00, 0x00, 0x00, 0xff, 0x00, 0x00, 0x64, 0x03, 0x00, 0x03, 0x04, 0x02,
        ];
        rx_side[..sample_side.len()].copy_from_slice(&sample_side);
        let st3 = parse_lighting_response(&rx_side).expect("valid static-green side reply");
        assert_eq!(st3.side_mode, 3);
        assert_eq!(st3.side_color, 3);
        assert_eq!(kb_side_mode_name(3), "Static");
        assert_eq!(kb_side_color_name(3), "Green");
        assert!(!st3.knob_volume_mode);
        assert_eq!(st3.side_brightness, 100);
    }

    #[test]
    fn write_packet_preserves_untouched_bytes_and_updates_checksum() {
        let mut template = [0u8; KB_REPORT_LEN];
        let sample = [
            0x00, 0xaa, 0x05, 0x00, 0x02, 0x20, 0x00, 0x00, 0x00, 0x02, 0xaa, 0x01, 0x64, 0x01,
            0x00, 0x01, 0x00, 0x38, 0xe3, 0xed, 0x00, 0x64, 0x00, 0x00, 0x67, 0x04, 0x00,
        ];
        template[..sample.len()].copy_from_slice(&sample);
        template[33..41].copy_from_slice(&[0xFF; 8]);

        let cfg = KeyboardLighting {
            mode: 3, // Static
            brightness: 75,
            speed: 4, // fastest -> 0
            direction: 1,
            colorful: false,
            r: 0xAA,
            g: 0x11,
            b: 0x55,
            side_brightness: 40,
            side_mode: 3,
            side_color: 3,
            knob_volume_mode: true,
            disable_win: true,
            disable_alttab: false,
            disable_altf4: true,
        };
        let tx = build_lighting_write_packet(&template, &cfg);
        assert_eq!(&tx[0..4], &[0x00, 0x55, 0x06, 0x00]);
        assert_eq!(tx[4], compute_kb_checksum(&tx));
        assert_eq!(tx[11], 3);
        assert_eq!(kb_mode_name(3), "Static");
        assert_eq!(kb_mode_name(4), "Breathe");
        assert_eq!(tx[12], 75);
        assert_eq!(tx[13], 0);
        assert_eq!(tx[14], 1);
        assert_eq!(tx[15], 0);
        assert_eq!((tx[17], tx[18], tx[19]), (0xAA, 0x11, 0x55));
        assert_eq!(tx[20], 0xFF);
        assert_eq!(tx[21], 40);
        assert_eq!(tx[22], 3);
        assert_eq!(tx[23], template[23]);
        assert_eq!(tx[24], 3);
        assert_eq!(tx[25], template[25]);
        assert_eq!(tx[26], 0b101);
        // Preserved bytes!
        assert_eq!(&tx[5..11], &template[5..11]);
        assert_eq!(&tx[27..65], &template[27..65]);

        // For animated side modes (e.g., Rainbow=0), byte 24 must stay untouched
        let mut cfg_rainbow = cfg.clone();
        cfg_rainbow.side_mode = 0;
        let tx_rainbow = build_lighting_write_packet(&template, &cfg_rainbow);
        assert_eq!(tx_rainbow[22], 0);
        assert_eq!(tx_rainbow[24], template[24]);

        // Out-of-range side_mode / side_color must fall back to default 0 safely
        let mut cfg_oob_mode = cfg.clone();
        cfg_oob_mode.side_mode = 99;
        let tx_oob_mode = build_lighting_write_packet(&template, &cfg_oob_mode);
        assert_eq!(tx_oob_mode[22], 0);
        assert_eq!(tx_oob_mode[24], template[24]);

        let mut cfg_oob_color = cfg.clone();
        cfg_oob_color.side_mode = 3;
        cfg_oob_color.side_color = 42;
        let tx_oob_color = build_lighting_write_packet(&template, &cfg_oob_color);
        assert_eq!(tx_oob_color[22], 3);
        assert_eq!(tx_oob_color[24], 0);
    }

    #[test]
    fn old_keyboard_lighting_json_defaults_side_and_wheel_fields() {
        let raw = r#"{
            "mode": 3,
            "brightness": 100,
            "speed": 0,
            "direction": 0,
            "colorful": false,
            "r": 0,
            "g": 255,
            "b": 170,
            "disable_win": false,
            "disable_alttab": false,
            "disable_altf4": false
        }"#;
        let parsed: KeyboardLighting =
            serde_json::from_str(raw).expect("deserialize legacy KeyboardLighting");
        assert_eq!(parsed.side_brightness, 100);
        assert_eq!(parsed.side_mode, 0);
        assert_eq!(parsed.side_color, 0);
        assert!(parsed.knob_volume_mode);
    }
}
