use crate::hid_protocol::WriteProfilePayload;
use crate::keyboard_protocol::KeyboardLighting;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[cfg(windows)]
use windows_sys::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};
#[cfg(windows)]
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};

const OFFICIAL_CONFIG_DIR: &str = r"C:\Program Files (x86)\SuperFrame Flick Pro\Configs";
const CONFIG_DIR_NAME: &str = "SuperFrameHub";
const LEGACY_CONFIG_DIR_NAME: &str = "SuperFrameFlickPro";
const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE_NAME: &str = "SuperFrameHub";
const LEGACY_RUN_VALUE_NAMES: &[&str] = &["SuperFrameFlickPro", "FlickProControl"];

fn default_theme() -> String {
    "dark".to_string()
}

pub fn normalize_theme(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "light" => "light".to_string(),
        "system" => "system".to_string(),
        _ => "dark".to_string(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DpiStage {
    pub enabled: bool,
    pub linked: bool,
    pub x: u32,
    pub y: u32,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ButtonAction {
    Mouse {
        code: u8,
        label: String,
    },
    Key {
        modifiers: u8,
        hid_usage: u8,
        label: String,
    },
    Media {
        usage_lo: u8,
        usage_hi: u8,
        label: String,
    },
    FireKey {
        mouse_code: u8,
        repeat: u8,
        delay_units: u8,
    },
    Disabled,
}

impl ButtonAction {
    pub fn to_bytes(&self) -> [u8; 4] {
        match self {
            ButtonAction::Mouse { code, .. } => [*code, 0, 0, 0],
            ButtonAction::Key {
                modifiers,
                hid_usage,
                ..
            } => [0x8F, *modifiers, *hid_usage, 0x00],
            ButtonAction::Media {
                usage_lo, usage_hi, ..
            } => [0x8E, 0x01, *usage_lo, *usage_hi],
            ButtonAction::FireKey {
                mouse_code,
                repeat,
                delay_units,
            } => [0x99, *mouse_code, *repeat, *delay_units],
            ButtonAction::Disabled => [0x00, 0x00, 0x00, 0x00],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ButtonBinding {
    pub slot: u8,
    pub name: String,
    pub action: ButtonAction,
}

fn default_scroll_speed() -> u8 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorSettings {
    pub lod_mm: u8,
    pub debounce_ms: u8,
    pub sensor_mode: u8, // 0=Eco, 1=Standard, 2=Competitive
    pub motion_wake: bool,
    pub angle_snapping: bool,
    pub motion_sync: bool,
    pub ripple_control: bool,
    pub extended_sync_flags: bool,
    pub sleep_time: u16,
    pub led_mode: u8,
    #[serde(default = "default_scroll_speed")]
    pub scroll_speed: u8,
}

impl Default for SensorSettings {
    fn default() -> Self {
        Self {
            lod_mm: 1,
            debounce_ms: 8,
            sensor_mode: 1,
            motion_wake: false,
            angle_snapping: false,
            motion_sync: false,
            ripple_control: false,
            extended_sync_flags: false,
            sleep_time: 0,
            led_mode: 9,
            scroll_speed: 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MouseProfile {
    pub name: String,
    pub poll_rate_hz: u16,
    pub active_dpi_index: u8,
    pub dpi_stages: Vec<DpiStage>,
    pub buttons: Vec<ButtonBinding>,
    pub sensor: SensorSettings,
}

impl MouseProfile {
    pub fn factory_default(index: usize) -> Self {
        let colors = [
            "#22D3EE", "#10B981", "#F59E0B", "#EF4444", "#8B5CF6", "#EC4899", "#3B82F6", "#F8FAFC",
        ];
        let defaults = [800u32, 1600, 2400, 3200, 6400, 12000, 16000, 26000];
        let enabled = [true, true, true, true, false, false, false, false];
        let dpi_stages = (0..8)
            .map(|i| DpiStage {
                enabled: enabled[i],
                linked: true,
                x: defaults[i],
                y: defaults[i],
                color: colors[i].to_string(),
            })
            .collect();

        let buttons = vec![
            ButtonBinding {
                slot: 0,
                name: "Left Click".into(),
                action: ButtonAction::Mouse {
                    code: 0x81,
                    label: "Left Click".into(),
                },
            },
            ButtonBinding {
                slot: 1,
                name: "Right Click".into(),
                action: ButtonAction::Mouse {
                    code: 0x82,
                    label: "Right Click".into(),
                },
            },
            ButtonBinding {
                slot: 2,
                name: "Middle Click".into(),
                action: ButtonAction::Mouse {
                    code: 0x83,
                    label: "Middle Click".into(),
                },
            },
            ButtonBinding {
                slot: 3,
                name: "Back".into(),
                action: ButtonAction::Mouse {
                    code: 0x84,
                    label: "Mouse Back".into(),
                },
            },
            ButtonBinding {
                slot: 4,
                name: "Forward".into(),
                action: ButtonAction::Mouse {
                    code: 0x85,
                    label: "Mouse Forward".into(),
                },
            },
            ButtonBinding {
                slot: 5,
                name: "DPI Button".into(),
                action: ButtonAction::Mouse {
                    code: 0x88,
                    label: "DPI Cycle".into(),
                },
            },
            ButtonBinding {
                slot: 22,
                name: "Scroll Up".into(),
                action: ButtonAction::Mouse {
                    code: 0x8B,
                    label: "Scroll Up".into(),
                },
            },
            ButtonBinding {
                slot: 23,
                name: "Scroll Down".into(),
                action: ButtonAction::Mouse {
                    code: 0x8C,
                    label: "Scroll Down".into(),
                },
            },
        ];

        Self {
            name: format!("Profile {}", index + 1),
            poll_rate_hz: 1000,
            active_dpi_index: 0,
            dpi_stages,
            buttons,
            sensor: SensorSettings::default(),
        }
    }

    pub fn build_button_table(&self) -> [u8; 96] {
        let mut table = [0u8; 96];
        for b in &self.buttons {
            // SuperFrame Flick Pro uses ScrollRev=1: logical slots 22 (Up) & 23 (Down)
            // are swapped when written to the hardware matrix table (0x466020).
            let hw_slot = match b.slot {
                22 => 23,
                23 => 22,
                other => other,
            };
            let off = (hw_slot as usize) * 4;
            if off + 4 <= 96 {
                table[off..off + 4].copy_from_slice(&b.action.to_bytes());
            }
        }
        table
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrayIconStyle {
    NumberBadge,
    BatteryBar,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraySettings {
    pub icon_style: TrayIconStyle,
    pub show_smooth_percent: bool,
    pub low_battery_threshold: u8,
    pub poll_interval_secs: u64,
    pub autostart: bool,
}

impl Default for TraySettings {
    fn default() -> Self {
        Self {
            icon_style: TrayIconStyle::NumberBadge,
            show_smooth_percent: false,
            low_battery_threshold: 20,
            poll_interval_secs: 15,
            autostart: false,
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardConfig {
    #[serde(default)]
    pub lighting: KeyboardLighting,
    #[serde(default = "default_true")]
    pub auto_restore: bool,
    #[serde(default)]
    pub initialized_from_hw: bool,
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        Self {
            lighting: KeyboardLighting::default(),
            auto_restore: true,
            initialized_from_hw: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub active_profile: usize,
    pub profiles: Vec<MouseProfile>,
    pub tray: TraySettings,
    #[serde(default)]
    pub keyboard: KeyboardConfig,
    #[serde(default = "default_theme")]
    pub theme: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            active_profile: 0,
            profiles: (0..5).map(MouseProfile::factory_default).collect(),
            tray: TraySettings::default(),
            keyboard: KeyboardConfig::default(),
            theme: default_theme(),
        }
    }
}

/// One-time migration from `%APPDATA%\SuperFrameFlickPro\config.json` to
/// `%APPDATA%\SuperFrameHub\config.json`. Does not overwrite an existing new config.
pub fn migrate_legacy_config(legacy_path: &Path, new_path: &Path) -> Result<bool, String> {
    if new_path.exists() || !legacy_path.exists() {
        return Ok(false);
    }
    let raw = fs::read_to_string(legacy_path).map_err(|e| e.to_string())?;
    let mut cfg = serde_json::from_str::<AppConfig>(&raw).map_err(|e| e.to_string())?;
    cfg.normalize();
    if let Some(parent) = new_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
    fs::write(new_path, json).map_err(|e| e.to_string())?;
    Ok(true)
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join(CONFIG_DIR_NAME).join("config.json")
    }

    pub fn legacy_config_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join(LEGACY_CONFIG_DIR_NAME).join("config.json")
    }

    pub fn load_or_create_with_notice() -> (Self, Option<String>) {
        let path = Self::config_path();
        let _ = migrate_legacy_config(&Self::legacy_config_path(), &path);
        let (parsed, backup_opt) = Self::load_or_backup(&path);
        if let Some(mut cfg) = parsed {
            cfg.normalize();
            cfg.tray.autostart = is_autostart_enabled();
            return (cfg, None);
        }
        let notice = backup_opt.map(|bak| {
            format!(
                "Corrupt config.json was backed up to {} — defaults restored.",
                bak.display()
            )
        });
        let mut cfg = Self::default();
        // Best-effort import from the official SuperFrame app on first run (read-only).
        let _ = cfg.import_official_configs();
        cfg.normalize();
        cfg.tray.autostart = is_autostart_enabled();
        let _ = cfg.save();
        (cfg, notice)
    }

    /// Load and parse config JSON from `path`. If the file exists but is corrupt,
    /// preserve it as `<path>.bak` (best-effort) and return the backup path.
    pub fn load_or_backup(path: &Path) -> (Option<Self>, Option<PathBuf>) {
        let raw = match fs::read_to_string(path) {
            Ok(s) => s,
            Err(_) => return (None, None),
        };
        match serde_json::from_str::<AppConfig>(&raw) {
            Ok(cfg) => (Some(cfg), None),
            Err(_) => {
                let backup = backup_path_for(path);
                let bak_ok = fs::copy(path, &backup).is_ok();
                (None, if bak_ok { Some(backup) } else { None })
            }
        }
    }

    pub fn normalize(&mut self) {
        self.theme = normalize_theme(&self.theme);
        if self.profiles.is_empty() {
            self.profiles = (0..5).map(MouseProfile::factory_default).collect();
        }
        while self.profiles.len() < 5 {
            self.profiles.push(MouseProfile::factory_default(self.profiles.len()));
        }
        self.profiles.truncate(5);
        if self.active_profile >= 5 {
            self.active_profile = 0;
        }
        let default_stages = MouseProfile::factory_default(0).dpi_stages;
        for p in &mut self.profiles {
            if p.dpi_stages.len() != 8 {
                while p.dpi_stages.len() < 8 {
                    p.dpi_stages.push(default_stages[p.dpi_stages.len()].clone());
                }
                p.dpi_stages.truncate(8);
            }
            for (i, stage) in p.dpi_stages.iter_mut().enumerate() {
                if !is_valid_hex_color(&stage.color) {
                    stage.color = default_stages[i].color.clone();
                }
            }
            if p.active_dpi_index >= 8 {
                p.active_dpi_index = 0;
            }
            p.sensor.debounce_ms = p.sensor.debounce_ms.min(32);
            p.sensor.lod_mm = if p.sensor.lod_mm >= 2 { 2 } else { 1 };
            p.sensor.sensor_mode = p.sensor.sensor_mode.min(2);
            p.sensor.scroll_speed = p.sensor.scroll_speed.clamp(1, 10);
            if !matches!(p.poll_rate_hz, 125 | 250 | 500 | 1000) {
                p.poll_rate_hz = 1000;
            }
        }
        let l = &mut self.keyboard.lighting;
        l.mode = l.mode.clamp(1, 20);
        l.brightness = l.brightness.min(100);
        l.speed = l.speed.min(4);
        l.direction = if l.direction != 0 { 1 } else { 0 };
        l.side_brightness = l.side_brightness.min(100);
        if l.side_mode > 3 {
            l.side_mode = 0;
        }
        if l.side_color > 7 {
            l.side_color = 0;
        }
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to_path(&Self::config_path())
    }

    /// Atomically write config JSON to `path` via a synced sibling `.tmp` file.
    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = temp_path_for(path);
        {
            let mut f = fs::File::create(&tmp).map_err(|e| e.to_string())?;
            f.write_all(json.as_bytes()).map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
        }
        if let Err(e) = replace_file_atomic(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        Ok(())
    }

    pub fn to_write_payload(&self, sensor_rev: u8) -> WriteProfilePayload {
        let active = &self.profiles[self.active_profile];
        let mut poll_rates = [1000u16; 5];
        let mut scroll_speeds = [1u8; 5];
        for (i, prof) in self.profiles.iter().enumerate().take(5) {
            poll_rates[i] = prof.poll_rate_hz;
            scroll_speeds[i] = prof.sensor.scroll_speed.clamp(1, 10);
        }
        let mut dpi_stages = [(false, 800u32, 800u32); 8];
        for (i, s) in active.dpi_stages.iter().enumerate().take(8) {
            dpi_stages[i] = (s.enabled, s.x, if s.linked { s.x } else { s.y });
        }
        WriteProfilePayload {
            active_profile: self.active_profile as u8,
            scroll_speed_per_profile: scroll_speeds,
            poll_rate_per_profile_hz: poll_rates,
            active_dpi_index: active.active_dpi_index,
            dpi_stages,
            lod_mm: active.sensor.lod_mm,
            debounce_ms: active.sensor.debounce_ms,
            sensor_mode: active.sensor.sensor_mode,
            motion_wake: active.sensor.motion_wake,
            angle_snapping: active.sensor.angle_snapping,
            motion_sync: active.sensor.motion_sync,
            ripple_control: active.sensor.ripple_control,
            extended_sync_flags: active.sensor.extended_sync_flags,
            sleep_time: active.sensor.sleep_time,
            led_mode: active.sensor.led_mode,
            button_table_96: active.build_button_table(),
            sensor_rev,
        }
    }

    /// Read-only import from `C:\Program Files (x86)\SuperFrame Flick Pro\Configs`.
    pub fn import_official_configs(&mut self) -> Result<String, String> {
        let base = PathBuf::from(OFFICIAL_CONFIG_DIR);
        let cfg_ini = base.join("Config.ini");
        if !cfg_ini.exists() {
            return Err(format!("Official config not found at {}", cfg_ini.display()));
        }

        let cfg_map = parse_ini(&fs::read_to_string(&cfg_ini).map_err(|e| e.to_string())?);
        let prof_id = cfg_map
            .get("Config/ProfileID")
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0)
            .min(4);
        self.active_profile = prof_id;

        let shared_sensor = SensorSettings {
            angle_snapping: cfg_map
                .get("Config/AngleValue")
                .and_then(|v| v.parse::<u8>().ok())
                .unwrap_or(0)
                != 0,
            lod_mm: if cfg_map
                .get("Config/LiftHigh")
                .and_then(|v| v.parse::<u8>().ok())
                .unwrap_or(0)
                != 0
            {
                2
            } else {
                1
            },
            motion_sync: cfg_map
                .get("Config/Sync")
                .and_then(|v| v.parse::<u8>().ok())
                .unwrap_or(0)
                != 0,
            debounce_ms: cfg_map
                .get("Config/Debounce")
                .and_then(|v| v.parse::<u8>().ok())
                .unwrap_or(8)
                .min(32),
            motion_wake: cfg_map
                .get("Config/Wake")
                .and_then(|v| v.parse::<u8>().ok())
                .unwrap_or(0)
                != 0,
            sensor_mode: cfg_map
                .get("Config/SensorMode")
                .and_then(|v| v.parse::<u8>().ok())
                .unwrap_or(1)
                .min(2),
            ..SensorSettings::default()
        };

        let mut imported_count = 0usize;
        for i in 0..5 {
            let prof_path = base.join("Profile").join(format!("Profile {}.prof", i + 1));
            if !prof_path.exists() {
                continue;
            }
            if let Ok(content) = fs::read_to_string(&prof_path) {
                let pm = parse_ini(&content);
                let mut profile = MouseProfile::factory_default(i);
                profile.sensor = shared_sensor.clone();
                if let Some(name) = cfg_map.get(&format!("Config/Profile{}", i + 1)) {
                    if !name.is_empty() {
                        profile.name = name.clone();
                    }
                }
                if let Some(pr) = pm.get("PROFILE/pollrate").and_then(|v| v.parse::<u8>().ok()) {
                    profile.poll_rate_hz = crate::hid_protocol::code_to_poll_rate(pr);
                }
                if let Some(dpi_idx) = pm.get("PROFILE/dpi").and_then(|v| v.parse::<u8>().ok()) {
                    profile.active_dpi_index = dpi_idx.min(7);
                }
                if let Some(sleep) = pm
                    .get("PROFILE/LedSleepTime")
                    .and_then(|v| v.parse::<u16>().ok())
                {
                    profile.sensor.sleep_time = sleep;
                }
                if let Some(led) = pm.get("PROFILE/LedMode").and_then(|v| v.parse::<u8>().ok()) {
                    profile.sensor.led_mode = led;
                }
                if let Some(spd) = pm
                    .get("PROFILE/scrollspeed")
                    .and_then(|v| v.parse::<u8>().ok())
                {
                    profile.sensor.scroll_speed = spd.clamp(1, 10);
                }
                for d in 0..8 {
                    let used = pm
                        .get(&format!("PROFILE/DPI_INFO_{d}_used"))
                        .and_then(|v| v.parse::<u8>().ok())
                        .unwrap_or(if profile.dpi_stages[d].enabled { 1 } else { 0 })
                        != 0;
                    let link = pm
                        .get(&format!("PROFILE/DPI_INFO_{d}_link"))
                        .and_then(|v| v.parse::<u8>().ok())
                        .unwrap_or(1)
                        != 0;
                    let raw_xy = pm
                        .get(&format!("PROFILE/DPI_INFO_{d}_xy"))
                        .and_then(|v| v.parse::<u32>().ok());
                    let raw_x = pm
                        .get(&format!("PROFILE/DPI_INFO_{d}_x"))
                        .and_then(|v| v.parse::<u32>().ok())
                        .or(raw_xy);
                    let raw_y = pm
                        .get(&format!("PROFILE/DPI_INFO_{d}_y"))
                        .and_then(|v| v.parse::<u32>().ok())
                        .or(raw_xy);
                    if let (Some(rx), Some(ry)) = (raw_x, raw_y) {
                        let dx = ((rx + 1) * 50).clamp(50, 26000);
                        let dy = ((ry + 1) * 50).clamp(50, 26000);
                        profile.dpi_stages[d].enabled = used;
                        profile.dpi_stages[d].linked = link;
                        profile.dpi_stages[d].x = dx;
                        profile.dpi_stages[d].y = if link { dx } else { dy };
                    }
                }
                self.profiles[i] = profile;
                imported_count += 1;
            }
        }

        if imported_count == 0 {
            return Err("Found Config.ini, but no Profile *.prof files.".into());
        }
        Ok(format!(
            "Imported {imported_count} profile(s) from official SuperFrame app."
        ))
    }
}

fn parse_ini(content: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut section = String::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_string();
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = if section.is_empty() {
                k.trim().to_string()
            } else {
                format!("{}/{}", section, k.trim())
            };
            map.insert(key, v.trim().to_string());
        }
    }
    map
}

fn is_valid_hex_color(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

fn temp_path_for(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "config.json".into());
    name.push(".tmp");
    path.with_file_name(name)
}

fn backup_path_for(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "config.json".into());
    name.push(".bak");
    path.with_file_name(name)
}

#[cfg(windows)]
fn replace_file_atomic(tmp: &Path, dst: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    let tmp_w: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
    let dst_w: Vec<u16> = dst.as_os_str().encode_wide().chain(Some(0)).collect();
    let ok = unsafe {
        MoveFileExW(
            tmp_w.as_ptr(),
            dst_w.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        return Err(format!(
            "MoveFileExW failed with error {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
fn replace_file_atomic(tmp: &Path, dst: &Path) -> Result<(), String> {
    fs::rename(tmp, dst).map_err(|e| e.to_string())
}

#[cfg(windows)]
pub fn is_autostart_enabled() -> bool {
    unsafe {
        let subkey: Vec<u16> = RUN_KEY_PATH.encode_utf16().chain(Some(0)).collect();
        let val_name: Vec<u16> = RUN_VALUE_NAME.encode_utf16().chain(Some(0)).collect();
        let mut hkey = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }
        let mut data_len = 0u32;
        let mut val_type = 0u32;
        let rc = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            std::ptr::null(),
            &mut val_type,
            std::ptr::null_mut(),
            &mut data_len,
        );
        if rc != 0 || val_type != REG_SZ || data_len == 0 {
            RegCloseKey(hkey);
            return false;
        }
        let mut buf = vec![0u16; (data_len as usize).div_ceil(2)];
        let rc2 = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            std::ptr::null(),
            &mut val_type,
            buf.as_mut_ptr() as *mut u8,
            &mut data_len,
        );
        RegCloseKey(hkey);
        if rc2 != 0 {
            return false;
        }
        let nul = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let cmd = String::from_utf16_lossy(&buf[..nul]);
        if cmd.trim().is_empty() {
            return false;
        }
        if let Ok(cur_exe) = std::env::current_exe() {
            let cur_lower = cur_exe.to_string_lossy().to_lowercase();
            return cmd.to_lowercase().contains(&cur_lower);
        }
        true
    }
}

#[cfg(windows)]
pub fn set_autostart(enable: bool) -> Result<(), String> {
    unsafe {
        let subkey: Vec<u16> = RUN_KEY_PATH.encode_utf16().chain(Some(0)).collect();
        let val_name: Vec<u16> = RUN_VALUE_NAME.encode_utf16().chain(Some(0)).collect();
        let mut hkey = std::ptr::null_mut();
        let rc = RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_WRITE, &mut hkey);
        if rc != 0 {
            return Err(format!("RegOpenKeyExW failed with code {rc}"));
        }
        let res = if enable {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let cmd = format!("\"{}\" --minimized", exe.display());
            let wide: Vec<u16> = cmd.encode_utf16().chain(Some(0)).collect();
            let rc2 = RegSetValueExW(
                hkey,
                val_name.as_ptr(),
                0,
                REG_SZ,
                wide.as_ptr() as *const u8,
                (wide.len() * 2) as u32,
            );
            if rc2 != 0 {
                Err(format!("RegSetValueExW failed with code {rc2}"))
            } else {
                for legacy in LEGACY_RUN_VALUE_NAMES {
                    let legacy_wide: Vec<u16> = legacy.encode_utf16().chain(Some(0)).collect();
                    let _ = RegDeleteValueW(hkey, legacy_wide.as_ptr());
                }
                Ok(())
            }
        } else {
            let rc2 = RegDeleteValueW(hkey, val_name.as_ptr());
            if rc2 == 0 || rc2 == 2 {
                Ok(())
            } else {
                Err(format!("RegDeleteValueW failed with code {rc2}"))
            }
        };
        RegCloseKey(hkey);
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_table_swaps_scroll_slots_for_scrollrev_1() {
        let profile = MouseProfile::factory_default(0);
        let table = profile.build_button_table();
        // Hardware slot 22 (bytes 88..92) must hold Scroll Down (0x8C)
        assert_eq!(&table[88..92], &[0x8C, 0x00, 0x00, 0x00]);
        // Hardware slot 23 (bytes 92..96) must hold Scroll Up (0x8B)
        assert_eq!(&table[92..96], &[0x8B, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn scroll_speed_defaults_to_1_for_old_config_json() {
        let raw = r#"{
            "lod_mm": 1,
            "debounce_ms": 2,
            "sensor_mode": 1,
            "motion_wake": true,
            "angle_snapping": false,
            "motion_sync": false,
            "ripple_control": false,
            "extended_sync_flags": false,
            "sleep_time": 1,
            "led_mode": 9
        }"#;
        let s: SensorSettings = serde_json::from_str(raw).expect("deserialize SensorSettings");
        assert_eq!(s.scroll_speed, 1);
    }

    #[test]
    fn theme_defaults_to_dark_for_legacy_config_json() {
        let mut val = serde_json::to_value(AppConfig::default()).expect("serialize AppConfig");
        val.as_object_mut().unwrap().remove("theme");
        let parsed: AppConfig = serde_json::from_value(val).expect("deserialize legacy AppConfig");
        assert_eq!(parsed.theme, "dark");
    }

    #[test]
    fn theme_normalization_handles_valid_and_invalid_values() {
        assert_eq!(normalize_theme("dark"), "dark");
        assert_eq!(normalize_theme("LIGHT"), "light");
        assert_eq!(normalize_theme(" System "), "system");
        assert_eq!(normalize_theme("sepia"), "dark");
        assert_eq!(normalize_theme(""), "dark");

        let mut cfg = AppConfig::default();
        cfg.theme = "Light".into();
        cfg.normalize();
        assert_eq!(cfg.theme, "light");

        cfg.theme = "invalid".into();
        cfg.normalize();
        assert_eq!(cfg.theme, "dark");
    }

    #[test]
    fn migrate_legacy_config_preserves_mouse_and_keyboard_settings_once() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("sf_hub_mig_{}_{}", std::process::id(), stamp));
        let legacy = root.join("SuperFrameFlickPro").join("config.json");
        let target = root.join("SuperFrameHub").join("config.json");
        fs::create_dir_all(legacy.parent().unwrap()).unwrap();

        let mut old_cfg = AppConfig::default();
        old_cfg.active_profile = 2;
        old_cfg.profiles[2].poll_rate_hz = 500;
        old_cfg.profiles[2].sensor.scroll_speed = 4;
        old_cfg.keyboard.lighting.mode = 4; // Breathe
        old_cfg.keyboard.lighting.side_mode = 3; // Static
        old_cfg.keyboard.lighting.side_color = 4; // Cyan
        old_cfg.keyboard.lighting.side_brightness = 65;
        old_cfg.keyboard.lighting.knob_volume_mode = false;
        old_cfg.keyboard.initialized_from_hw = true;

        let mut val = serde_json::to_value(&old_cfg).unwrap();
        val.as_object_mut().unwrap().remove("theme");
        fs::write(&legacy, serde_json::to_string_pretty(&val).unwrap()).unwrap();

        let migrated = migrate_legacy_config(&legacy, &target).expect("migrate succeeds");
        assert!(migrated);
        assert!(target.exists());

        let loaded: AppConfig =
            serde_json::from_str(&fs::read_to_string(&target).unwrap()).unwrap();
        assert_eq!(loaded.theme, "dark");
        assert_eq!(loaded.active_profile, 2);
        assert_eq!(loaded.profiles[2].poll_rate_hz, 500);
        assert_eq!(loaded.profiles[2].sensor.scroll_speed, 4);
        assert_eq!(loaded.keyboard.lighting.mode, 4);
        assert_eq!(loaded.keyboard.lighting.side_mode, 3);
        assert_eq!(loaded.keyboard.lighting.side_color, 4);
        assert_eq!(loaded.keyboard.lighting.side_brightness, 65);
        assert!(!loaded.keyboard.lighting.knob_volume_mode);
        assert!(loaded.keyboard.initialized_from_hw);

        // Second run must NOT overwrite the existing new config
        let mut modified = loaded.clone();
        modified.active_profile = 0;
        modified.theme = "light".into();
        fs::write(&target, serde_json::to_string_pretty(&modified).unwrap()).unwrap();
        let migrated_again = migrate_legacy_config(&legacy, &target).expect("no-op succeeds");
        assert!(!migrated_again);
        let reloaded: AppConfig =
            serde_json::from_str(&fs::read_to_string(&target).unwrap()).unwrap();
        assert_eq!(reloaded.active_profile, 0);
        assert_eq!(reloaded.theme, "light");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn migrate_legacy_config_rejects_corrupt_json() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("sf_hub_bad_{}_{}", std::process::id(), stamp));
        let legacy = root.join("SuperFrameFlickPro").join("config.json");
        let target = root.join("SuperFrameHub").join("config.json");
        fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        fs::write(&legacy, "{not valid json").unwrap();

        let res = migrate_legacy_config(&legacy, &target);
        assert!(res.is_err());
        assert!(!target.exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn atomic_save_and_corrupt_backup() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("sf_hub_atom_{}_{}", std::process::id(), stamp));
        let cfg_path = root.join("config.json");

        let mut cfg = AppConfig::default();
        cfg.active_profile = 3;
        cfg.theme = "light".into();
        cfg.save_to_path(&cfg_path).expect("atomic save succeeds");
        assert!(!temp_path_for(&cfg_path).exists());

        let (loaded_opt, bak_opt) = AppConfig::load_or_backup(&cfg_path);
        assert!(bak_opt.is_none());
        let loaded = loaded_opt.expect("valid config reloads");
        assert_eq!(loaded.active_profile, 3);
        assert_eq!(loaded.theme, "light");

        // Corrupt JSON should return None AND preserve the bad file in .bak
        let bad = "{truncated";
        fs::write(&cfg_path, bad).unwrap();
        let (corrupt_opt, corrupt_bak) = AppConfig::load_or_backup(&cfg_path);
        assert!(corrupt_opt.is_none());
        let bak = backup_path_for(&cfg_path);
        assert_eq!(corrupt_bak, Some(bak.clone()));
        assert!(bak.exists());
        assert_eq!(fs::read_to_string(&bak).unwrap(), bad);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn normalize_clamps_keyboard_and_dpi_colors() {
        let mut cfg = AppConfig::default();
        cfg.keyboard.lighting.mode = 0;
        cfg.keyboard.lighting.brightness = 250;
        cfg.keyboard.lighting.speed = 9;
        cfg.keyboard.lighting.direction = 5;
        cfg.keyboard.lighting.side_brightness = 200;
        cfg.keyboard.lighting.side_mode = 99;
        cfg.keyboard.lighting.side_color = 99;
        cfg.profiles[0].dpi_stages[0].color = r#"red"><script>"#.into();
        cfg.profiles[0].dpi_stages[1].color = "#12abEF".into();

        cfg.normalize();

        let l = &cfg.keyboard.lighting;
        assert_eq!(l.mode, 1);
        assert_eq!(l.brightness, 100);
        assert_eq!(l.speed, 4);
        assert_eq!(l.direction, 1);
        assert_eq!(l.side_brightness, 100);
        assert_eq!(l.side_mode, 0);
        assert_eq!(l.side_color, 0);
        assert_eq!(cfg.profiles[0].dpi_stages[0].color, "#22D3EE");
        assert_eq!(cfg.profiles[0].dpi_stages[1].color, "#12abEF");
    }
}
