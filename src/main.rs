#![windows_subsystem = "windows"]

mod config;
mod hid_protocol;
mod keyboard_protocol;
mod tray;

use config::{set_autostart, AppConfig, MouseProfile, TraySettings};
use hid_protocol::{
    enumerate_devices, parse_live_event, BatteryStatus, ConnectionMode, HidConnection,
    LiveMouseEvent, WriteProfilePayload,
};
use keyboard_protocol::{
    enumerate_keyboards, kb_mode_name, kb_side_color_name, kb_side_mode_name, KeyboardConnection,
    KeyboardLighting,
};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::WindowExtWindows;
use tao::window::{Icon as WindowIcon, ResizeDirection, Window, WindowBuilder};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use wry::{WebView, WebViewBuilder};

const INDEX_HTML: &str = include_str!("../ui/index.html");
const STYLES_CSS: &str = include_str!("../ui/styles.css");
const APP_JS: &str = include_str!("../ui/app.js");

fn build_embedded_html() -> String {
    INDEX_HTML
        .replace("/*__INLINE_CSS__*/", STYLES_CSS)
        .replace("/*__INLINE_JS__*/", APP_JS)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TelemetrySnapshot {
    mode: ConnectionMode,
    product: String,
    battery: Option<BatteryStatus>,
    active_dpi_index: u8,
    poll_rate_hz: u16,
}

impl Default for TelemetrySnapshot {
    fn default() -> Self {
        Self {
            mode: ConnectionMode::Disconnected,
            product: "SuperFrame Flick Pro".into(),
            battery: None,
            active_dpi_index: 0,
            poll_rate_hz: 1000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct KbStatus {
    connected: bool,
    product: String,
    lighting: Option<KeyboardLighting>,
}

impl Default for KbStatus {
    fn default() -> Self {
        Self {
            connected: false,
            product: "SuperFrame Ribbon RGB".into(),
            lighting: None,
        }
    }
}

#[derive(Debug)]
enum UserEvent {
    TrayClick,
    MenuAction(String),
    IpcMessage(String),
    Telemetry(TelemetrySnapshot),
    LiveEvent(LiveMouseEvent),
    KbState(KbStatus),
    KbResult {
        ok: bool,
        message: String,
        log: String,
        lighting: Option<KeyboardLighting>,
    },
    ApplyDone {
        ok: bool,
        message: String,
        log: String,
        from_tray: bool,
    },
    Log(String),
}

enum WorkerCmd {
    Refresh,
    Apply {
        payload: WriteProfilePayload,
        from_tray: bool,
    },
    SetPollInterval(u64),
    Shutdown,
}

enum KbWorkerCmd {
    Read,
    Apply {
        lighting: KeyboardLighting,
        reason: String,
    },
    SetAutoRestore {
        enable: bool,
        lighting: KeyboardLighting,
        initialized: bool,
    },
    Shutdown,
}

#[derive(Deserialize)]
struct IncomingIpc {
    cmd: String,
    #[serde(default)]
    config: Option<AppConfig>,
    #[serde(default)]
    tray: Option<TraySettings>,
    #[serde(default)]
    lighting: Option<KeyboardLighting>,
    #[serde(default)]
    enable: Option<bool>,
    #[serde(default)]
    index: Option<usize>,
    #[serde(default)]
    theme: Option<String>,
    #[serde(default)]
    dir: Option<String>,
}

fn spawn_hid_worker(proxy: EventLoopProxy<UserEvent>, initial_poll_secs: u64) -> Sender<WorkerCmd> {
    let (tx, rx): (Sender<WorkerCmd>, Receiver<WorkerCmd>) = mpsc::channel();

    thread::spawn(move || {
        let mut conn: Option<HidConnection> = None;
        let mut poll_interval = Duration::from_secs(initial_poll_secs.max(5));
        let mut next_poll = Instant::now();
        let mut last_telemetry = TelemetrySnapshot::default();

        let connect_if_needed = |conn: &mut Option<HidConnection>| -> bool {
            if conn.is_some() {
                return true;
            }
            match HidConnection::open_first() {
                Ok(c) => {
                    let _ = proxy.send_event(UserEvent::Log(format!(
                        "Connected: {} ({:04X}:{:04X}, {})",
                        c.info.product,
                        c.info.vid,
                        c.info.pid,
                        c.info.mode.label()
                    )));
                    *conn = Some(c);
                    true
                }
                Err(_) => false,
            }
        };

        let do_poll = |conn: &mut Option<HidConnection>, last: &mut TelemetrySnapshot| {
            if !connect_if_needed(conn) {
                if last.mode != ConnectionMode::Disconnected {
                    last.mode = ConnectionMode::Disconnected;
                    last.battery = None;
                    let _ = proxy.send_event(UserEvent::Telemetry(last.clone()));
                }
                return;
            }
            if let Some(c) = conn.as_ref() {
                match c.query_battery() {
                    Ok(bat) => {
                        last.mode = c.info.mode;
                        last.product = c.info.product.clone();
                        last.battery = Some(bat);
                        let _ = proxy.send_event(UserEvent::Telemetry(last.clone()));
                    }
                    Err(e) => {
                        let _ = proxy.send_event(UserEvent::Log(format!("Poll error: {e}")));
                        // Re-check device presence on error
                        if enumerate_devices().is_empty() {
                            *conn = None;
                            last.mode = ConnectionMode::Disconnected;
                            last.battery = None;
                            let _ = proxy.send_event(UserEvent::Telemetry(last.clone()));
                        } else {
                            *conn = None;
                        }
                    }
                }
            }
        };

        loop {
            if Instant::now() >= next_poll {
                do_poll(&mut conn, &mut last_telemetry);
                next_poll = Instant::now() + poll_interval;
            }

            // Listen briefly for unsolicited 0x49 packets while connected.
            if let Some(c) = conn.as_ref() {
                match c.read_report_timeout(150) {
                    Ok(Some(pkt)) => {
                        if let Some(ev) = parse_live_event(&pkt) {
                            last_telemetry.active_dpi_index = ev.dpi_index;
                            last_telemetry.poll_rate_hz = ev.poll_rate_hz;
                            let _ = proxy.send_event(UserEvent::LiveEvent(ev));
                        }
                    }
                    Ok(None) => {}
                    Err(_) => {
                        conn = None;
                        next_poll = Instant::now();
                    }
                }
            }

            // Drain any pending commands immediately.
            let wait = if conn.is_some() {
                Duration::from_millis(30)
            } else {
                Duration::from_millis(400)
            };
            match rx.recv_timeout(wait) {
                Ok(cmd) => match cmd {
                    WorkerCmd::Refresh => {
                        do_poll(&mut conn, &mut last_telemetry);
                        next_poll = Instant::now() + poll_interval;
                    }
                    WorkerCmd::SetPollInterval(secs) => {
                        poll_interval = Duration::from_secs(secs.max(5));
                        next_poll = Instant::now() + poll_interval;
                    }
                    WorkerCmd::Apply { payload, from_tray } => {
                        if !connect_if_needed(&mut conn) {
                            let _ = proxy.send_event(UserEvent::ApplyDone {
                                ok: false,
                                message: "Mouse receiver or cable not connected.".into(),
                                log: "Apply aborted: device not connected.".into(),
                                from_tray,
                            });
                            continue;
                        }
                        if let Some(c) = conn.as_ref() {
                            match c.apply_profile(&payload) {
                                Ok((count, logs)) => {
                                    let _ = proxy.send_event(UserEvent::ApplyDone {
                                        ok: true,
                                        message: format!("Settings applied ({count} packets verified)."),
                                        log: logs.join("\n"),
                                        from_tray,
                                    });
                                    // Refresh battery right after applying
                                    next_poll = Instant::now() + Duration::from_millis(250);
                                }
                                Err(e) => {
                                    let _ = proxy.send_event(UserEvent::ApplyDone {
                                        ok: false,
                                        message: e.to_string(),
                                        log: format!("Apply failed: {e}"),
                                        from_tray,
                                    });
                                }
                            }
                        }
                    }
                    WorkerCmd::Shutdown => break,
                },
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    tx
}

fn spawn_kb_worker(
    proxy: EventLoopProxy<UserEvent>,
    initial_lighting: KeyboardLighting,
    initial_auto_restore: bool,
    initial_initialized: bool,
) -> Sender<KbWorkerCmd> {
    let (tx, rx): (Sender<KbWorkerCmd>, Receiver<KbWorkerCmd>) = mpsc::channel();

    thread::spawn(move || {
        let mut saved_lighting = initial_lighting;
        let mut auto_restore = initial_auto_restore;
        let mut initialized = initial_initialized;
        let mut was_connected = false;
        let mut next_check = Instant::now();
        let mut status = KbStatus::default();

        let do_check = |was_conn: &mut bool,
                        status: &mut KbStatus,
                        saved: &KeyboardLighting,
                        auto_res: bool,
                        init: bool| {
            let devs = enumerate_keyboards();
            let is_conn = !devs.is_empty();
            if !is_conn {
                if *was_conn {
                    *was_conn = false;
                    status.connected = false;
                    let _ = proxy.send_event(UserEvent::KbState(status.clone()));
                    let _ = proxy.send_event(UserEvent::Log(
                        "Keyboard disconnected: SuperFrame Ribbon RGB".into(),
                    ));
                }
                return;
            }

            // Transition: disconnected -> connected (startup, wake from sleep, or replug)
            if !*was_conn {
                *was_conn = true;
                let info = devs[0].clone();
                status.connected = true;
                status.product = info.product.clone();
                match KeyboardConnection::open(info) {
                    Ok(conn) => {
                        if auto_res && init {
                            match conn.apply_lighting(saved) {
                                Ok(()) => {
                                    status.lighting = Some(saved.clone());
                                    let _ = proxy.send_event(UserEvent::KbState(status.clone()));
                                    let _ = proxy.send_event(UserEvent::Log(format!(
                                        "Keyboard RGB restored: {} ({}%, #{:02X}{:02X}{:02X}, side_mode={} ({}), side_color={}, side={}%, wheel={})",
                                        kb_mode_name(saved.mode),
                                        saved.brightness,
                                        saved.r,
                                        saved.g,
                                        saved.b,
                                        saved.side_mode,
                                        kb_side_mode_name(saved.side_mode),
                                        saved.side_color,
                                        saved.side_brightness,
                                        if saved.knob_volume_mode { "Volume" } else { "Side RGB" }
                                    )));
                                }
                                Err(e) => {
                                    let _ = proxy.send_event(UserEvent::KbState(status.clone()));
                                    let _ = proxy.send_event(UserEvent::Log(format!(
                                        "Keyboard auto-restore failed: {e}"
                                    )));
                                }
                            }
                        } else {
                            // Read-only initial sync — never overwrite keyboard before user clicks Apply!
                            match conn.read_lighting() {
                                Ok(cur) => {
                                    status.lighting = Some(cur.clone());
                                    let _ = proxy.send_event(UserEvent::KbState(status.clone()));
                                    let _ = proxy.send_event(UserEvent::Log(format!(
                                        "Keyboard connected: {} ({}%, #{:02X}{:02X}{:02X}, side_mode={} ({}), side_color={}, side={}%, wheel={})",
                                        kb_mode_name(cur.mode),
                                        cur.brightness,
                                        cur.r,
                                        cur.g,
                                        cur.b,
                                        cur.side_mode,
                                        kb_side_mode_name(cur.side_mode),
                                        cur.side_color,
                                        cur.side_brightness,
                                        if cur.knob_volume_mode { "Volume" } else { "Side RGB" }
                                    )));
                                }
                                Err(e) => {
                                    let _ = proxy.send_event(UserEvent::KbState(status.clone()));
                                    let _ = proxy.send_event(UserEvent::Log(format!(
                                        "Keyboard read failed: {e}"
                                    )));
                                }
                            }
                        }
                    }
                    Err(e) => {
                        let _ = proxy.send_event(UserEvent::KbState(status.clone()));
                        let _ = proxy
                            .send_event(UserEvent::Log(format!("Keyboard open failed: {e}")));
                    }
                }
            }
        };

        loop {
            if Instant::now() >= next_check {
                do_check(
                    &mut was_connected,
                    &mut status,
                    &saved_lighting,
                    auto_restore,
                    initialized,
                );
                next_check = Instant::now() + Duration::from_secs(5);
            }

            match rx.recv_timeout(Duration::from_millis(250)) {
                Ok(cmd) => match cmd {
                    KbWorkerCmd::Read => match KeyboardConnection::open_first() {
                        Ok(conn) => {
                            was_connected = true;
                            status.connected = true;
                            status.product = conn.info.product.clone();
                            match conn.read_lighting() {
                                Ok(cur) => {
                                    status.lighting = Some(cur.clone());
                                    let _ = proxy.send_event(UserEvent::KbState(status.clone()));
                                    let _ = proxy.send_event(UserEvent::KbResult {
                                        ok: true,
                                        message: format!(
                                            "Read keyboard RGB: {} ({}%).",
                                            kb_mode_name(cur.mode),
                                            cur.brightness
                                        ),
                                        log: format!(
                                            "KB 55 05 -> mode={} ({}), bright={}%, speed={}, #{:02X}{:02X}{:02X}, side_mode={} ({}), side_color={}, side={}%, wheel={}",
                                            cur.mode,
                                            kb_mode_name(cur.mode),
                                            cur.brightness,
                                            cur.speed,
                                            cur.r,
                                            cur.g,
                                            cur.b,
                                            cur.side_mode,
                                            kb_side_mode_name(cur.side_mode),
                                            cur.side_color,
                                            cur.side_brightness,
                                            if cur.knob_volume_mode { "Volume" } else { "Side RGB" }
                                        ),
                                        lighting: Some(cur),
                                    });
                                }
                                Err(e) => {
                                    let _ = proxy.send_event(UserEvent::KbResult {
                                        ok: false,
                                        message: e.clone(),
                                        log: format!("KB read error: {e}"),
                                        lighting: None,
                                    });
                                }
                            }
                        }
                        Err(e) => {
                            was_connected = false;
                            status.connected = false;
                            let _ = proxy.send_event(UserEvent::KbState(status.clone()));
                            let _ = proxy.send_event(UserEvent::KbResult {
                                ok: false,
                                message: e.clone(),
                                log: format!("KB read error: {e}"),
                                lighting: None,
                            });
                        }
                    },
                    KbWorkerCmd::Apply { lighting, reason } => {
                        saved_lighting = lighting.clone();
                        initialized = true;
                        match KeyboardConnection::open_first() {
                            Ok(conn) => {
                                was_connected = true;
                                status.connected = true;
                                status.product = conn.info.product.clone();
                                match conn.apply_lighting(&lighting) {
                                    Ok(()) => {
                                        status.lighting = Some(lighting.clone());
                                        let _ = proxy.send_event(UserEvent::KbState(status.clone()));
                                        let _ = proxy.send_event(UserEvent::KbResult {
                                            ok: true,
                                            message: format!(
                                                "Keyboard RGB applied: {} ({}%).",
                                                kb_mode_name(lighting.mode),
                                                lighting.brightness
                                            ),
                                            log: format!(
                                                "KB {reason} -> 55 01 / 55 05 / 55 06 / 55 02 ACK (mode={}, bright={}%, speed={}, #{:02X}{:02X}{:02X}, side_mode={} ({}), side_color={}, side={}%, wheel={})",
                                                lighting.mode,
                                                lighting.brightness,
                                                lighting.speed,
                                                lighting.r,
                                                lighting.g,
                                                lighting.b,
                                                lighting.side_mode,
                                                kb_side_mode_name(lighting.side_mode),
                                                lighting.side_color,
                                                lighting.side_brightness,
                                                if lighting.knob_volume_mode { "Volume" } else { "Side RGB" }
                                            ),
                                            lighting: Some(lighting),
                                        });
                                    }
                                    Err(e) => {
                                        let _ = proxy.send_event(UserEvent::KbResult {
                                            ok: false,
                                            message: e.clone(),
                                            log: format!("KB apply error: {e}"),
                                            lighting: None,
                                        });
                                    }
                                }
                            }
                            Err(e) => {
                                was_connected = false;
                                status.connected = false;
                                let _ = proxy.send_event(UserEvent::KbState(status.clone()));
                                let _ = proxy.send_event(UserEvent::KbResult {
                                    ok: false,
                                    message: e.clone(),
                                    log: format!("KB apply error: {e}"),
                                    lighting: None,
                                });
                            }
                        }
                    }
                    KbWorkerCmd::SetAutoRestore {
                        enable,
                        lighting,
                        initialized: init,
                    } => {
                        auto_restore = enable;
                        saved_lighting = lighting;
                        initialized = init;
                    }
                    KbWorkerCmd::Shutdown => break,
                },
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    tx
}

fn build_tray_menu(cfg: &AppConfig) -> Menu {
    let menu = Menu::new();
    let _ = menu.append(&MenuItem::with_id("open", "Open SuperFrame Hub", true, None));
    let _ = menu.append(&PredefinedMenuItem::separator());

    let active = &cfg.profiles[cfg.active_profile];

    let _ = menu.append(&MenuItem::new("Flick Pro Mouse", false, None));
    let _ = menu.append(&MenuItem::with_id("refresh", "Refresh Battery", true, None));

    let dpi_sub = Submenu::new("DPI Stage", true);
    for (i, st) in active.dpi_stages.iter().enumerate() {
        if st.enabled {
            let mark = if i == active.active_dpi_index as usize { "● " } else { "   " };
            let label = format!("{mark}Stage {}: {} DPI", i + 1, st.x);
            let _ = dpi_sub.append(&MenuItem::with_id(format!("dpi:{i}"), label, true, None));
        }
    }
    let _ = menu.append(&dpi_sub);

    let poll_editable = cfg.active_profile != 1;
    let poll_label = if poll_editable {
        "Polling Rate"
    } else {
        "Polling Rate (Read-only on Profile 2)"
    };
    let poll_sub = Submenu::new(poll_label, true);
    for hz in [125u16, 250, 500, 1000] {
        let mark = if hz == active.poll_rate_hz { "● " } else { "   " };
        let _ = poll_sub.append(&MenuItem::with_id(
            format!("poll:{hz}"),
            format!("{mark}{hz} Hz"),
            poll_editable,
            None,
        ));
    }
    let _ = menu.append(&poll_sub);

    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&MenuItem::new("Ribbon RGB Keyboard", false, None));
    let _ = menu.append(&MenuItem::with_id(
        "kb_restore",
        "Restore Keyboard RGB",
        true,
        None,
    ));
    let _ = menu.append(&MenuItem::with_id(
        "kb_read",
        "Refresh Keyboard Lighting",
        true,
        None,
    ));

    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&CheckMenuItem::with_id(
        "autostart",
        "Start with Windows",
        true,
        cfg.tray.autostart,
        None,
    ));
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&MenuItem::with_id("quit", "Quit", true, None));
    menu
}

fn update_tray_visuals(
    tray_icon: &TrayIcon,
    cfg: &AppConfig,
    tel: &TelemetrySnapshot,
    kb: &KbStatus,
) {
    let (pct_opt, charging, sleeping) = match &tel.battery {
        Some(b) => {
            let pct = if cfg.tray.show_smooth_percent {
                b.smooth_percent
            } else {
                b.stepped_percent
            };
            (Some(pct), b.charging, b.sleeping)
        }
        None => (None, false, false),
    };

    if let Ok(icon) = tray::build_battery_icon(pct_opt, charging, sleeping, cfg.tray.icon_style) {
        let _ = tray_icon.set_icon(Some(icon));
    }

    let kb_txt = if kb.connected {
        "Connected"
    } else {
        "Disconnected"
    };

    let tip = match &tel.battery {
        Some(b) if b.sleeping => {
            format!("SuperFrame Hub — Mouse sleeping ({})\nKB: {kb_txt}", tel.mode.label())
        }
        Some(b) => {
            let pct = if cfg.tray.show_smooth_percent {
                b.smooth_percent
            } else {
                b.stepped_percent
            };
            let chg = if b.charging { " ⚡ Charging" } else { "" };
            let prof = &cfg.profiles[cfg.active_profile];
            let dpi = prof
                .dpi_stages
                .get(prof.active_dpi_index as usize)
                .map(|s| s.x)
                .unwrap_or(800);
            format!(
                "SuperFrame Hub — {pct}%{chg} ({:.2}V)\n{} DPI · {} Hz · {}\nKB: {kb_txt}",
                b.millivolts as f32 / 1000.0,
                dpi,
                prof.poll_rate_hz,
                tel.mode.label()
            )
        }
        None => format!("SuperFrame Hub — Mouse disconnected\nKB: {kb_txt}"),
    };
    let _ = tray_icon.set_tooltip(Some(tip));
}

#[cfg(windows)]
fn is_windows_light_theme() -> bool {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
    };
    let subkey: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let val_name: Vec<u16> = "AppsUseLightTheme"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    unsafe {
        let mut hkey = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }
        let mut reg_type = 0u32;
        let mut value = 0u32;
        let mut len = std::mem::size_of::<u32>() as u32;
        let rc = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            std::ptr::null(),
            &mut reg_type,
            &mut value as *mut _ as *mut u8,
            &mut len,
        );
        RegCloseKey(hkey);
        rc == 0 && reg_type == REG_DWORD && value != 0
    }
}

#[cfg(windows)]
fn resolve_use_dark_titlebar(theme: &str) -> bool {
    match theme {
        "light" => false,
        "system" => !is_windows_light_theme(),
        _ => true,
    }
}

#[cfg(windows)]
fn apply_titlebar_theme(window: &Window, theme: &str) {
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
    let hwnd = window.hwnd() as _;
    let dark = resolve_use_dark_titlebar(theme);
    let enabled: i32 = if dark { 1 } else { 0 };
    // Windows 11 rounded corners (DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_ROUND = 2)
    let corner_pref: u32 = 2;
    // Windows 11 border color (DWMWA_BORDER_COLOR = 34, COLORREF 0x00BBGGRR)
    let border_color: u32 = if dark { 0x003B_261D } else { 0x00E1_D5CB };
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &enabled as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            33,
            &corner_pref as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            34,
            &border_color as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

fn push_json(webview: &Option<WebView>, value: &serde_json::Value) {
    if let Some(wv) = webview.as_ref() {
        let script = format!("window.__FPC_RECEIVE__({});", value);
        let _ = wv.evaluate_script(&script);
    }
}

#[cfg(windows)]
fn show_error_dialog(title: &str, message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let title_w: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
    let msg_w: Vec<u16> = message.encode_utf16().chain(Some(0)).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            msg_w.as_ptr(),
            title_w.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
fn show_error_dialog(title: &str, message: &str) {
    eprintln!("{title}: {message}");
}

fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let path = AppConfig::config_path().with_file_name("panic.log");
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&path, format!("SuperFrame Hub panic:\n{info}\n"));
        default_hook(info);
    }));
}

fn is_allowed_webview_uri(uri: &str) -> bool {
    uri.is_empty()
        || uri == "about:blank"
        || uri.starts_with("data:")
        || uri.starts_with("http://wry.")
        || uri.starts_with("https://wry.")
}

fn create_window_and_webview(
    event_loop: &tao::event_loop::EventLoopWindowTarget<UserEvent>,
    proxy: EventLoopProxy<UserEvent>,
    html: &str,
    theme: &str,
) -> Result<(Window, WebView), String> {
    let icon_rgba = WindowIcon::from_rgba(tray::build_app_icon_rgba(), 32, 32).ok();

    let mut wb = WindowBuilder::new()
        .with_title("SuperFrame Hub")
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(1060.0, 700.0))
        .with_min_inner_size(LogicalSize::new(880.0, 580.0));
    if let Some(ic) = icon_rgba {
        wb = wb.with_window_icon(Some(ic));
    }
    let window = wb
        .build(event_loop)
        .map_err(|e| format!("Failed to create window: {e}"))?;
    #[cfg(windows)]
    apply_titlebar_theme(&window, theme);

    let webview = WebViewBuilder::new()
        .with_html(html)
        .with_navigation_handler(|uri| is_allowed_webview_uri(&uri))
        .with_ipc_handler(move |req| {
            let _ = proxy.send_event(UserEvent::IpcMessage(req.body().to_string()));
        })
        .build(&window)
        .map_err(|e| format!("Failed to initialize WebView2: {e}"))?;

    Ok((window, webview))
}

#[cfg(windows)]
fn ensure_single_instance() -> Option<windows_sys::Win32::Foundation::HANDLE> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let name: Vec<u16> = "Local\\SuperFrameHub_SingleInstance_v1"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if h.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return None;
        }
        Some(h)
    }
}

/// Read-only CLI hardware probe (`--probe`).
fn run_probe() -> i32 {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }

    let devices = enumerate_devices();
    if devices.is_empty() {
        eprintln!("No SuperFrame Flick Pro (VID 248A, PID FA02/FB01 col04) found.");
        return 1;
    }

    let dev = &devices[0];
    println!(
        "Device: {} | VID={:#06X} PID={:#06X} Ver={:#06X} | Mode={}",
        dev.product,
        dev.vid,
        dev.pid,
        dev.version,
        dev.mode.label()
    );
    println!("Path:   {}", dev.path);

    match HidConnection::open(dev.clone()) {
        Ok(conn) => match conn.query_battery() {
            Ok(bat) => {
                if bat.sleeping {
                    println!("Status: Mouse is currently sleeping (move mouse to wake).");
                } else {
                    println!(
                        "Battery: {}% (official stepped) | {}% (smooth) | {} mV ({:.3} V) | raw_adc={} (0x{:04X})",
                        bat.stepped_percent,
                        bat.smooth_percent,
                        bat.millivolts,
                        bat.millivolts as f32 / 1000.0,
                        bat.raw_adc,
                        bat.raw_adc
                    );
                    println!(
                        "Charging: {} | SensorRev: 0x{:02X}",
                        bat.charging, bat.sensor_rev
                    );
                }
                0
            }
            Err(e) => {
                eprintln!("Battery query failed: {e}");
                1
            }
        },
        Err(e) => {
            eprintln!("Failed to open device: {e}");
            1
        }
    }
}

/// Read-only CLI hardware probe for SuperFrame Ribbon RGB (`--probe-kb`).
fn run_probe_kb() -> i32 {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }

    let devs = enumerate_keyboards();
    if devs.is_empty() {
        eprintln!("No SuperFrame Ribbon RGB (VID 5566, PID 0008 MI_02) found.");
        return 1;
    }

    let dev = &devs[0];
    println!(
        "Device: {} | VID={:#06X} PID={:#06X}",
        dev.product, dev.vid, dev.pid
    );
    println!("Path:   {}", dev.path);

    match KeyboardConnection::open(dev.clone()) {
        Ok(conn) => match conn.read_lighting() {
            Ok(st) => {
                println!(
                    "Mode: {} ({}) | Brightness: {}% | Speed: {}/4 | Direction: {}",
                    st.mode,
                    kb_mode_name(st.mode),
                    st.brightness,
                    st.speed,
                    if st.direction == 0 { "Forward" } else { "Reverse" }
                );
                println!(
                    "Color: #{:02X}{:02X}{:02X} | Colorful/Rainbow: {}",
                    st.r, st.g, st.b, st.colorful
                );
                let side_desc = if st.side_mode == 3 {
                    format!("Static · {}", kb_side_color_name(st.side_color))
                } else {
                    kb_side_mode_name(st.side_mode).to_string()
                };
                println!(
                    "Side RGB: {} ({}) | Brightness: {}% | Wheel Mode: {}",
                    st.side_mode,
                    side_desc,
                    st.side_brightness,
                    if st.knob_volume_mode {
                        "Volume"
                    } else {
                        "Side RGB"
                    }
                );
                println!(
                    "Game Mode Locks: Win={} Alt+Tab={} Alt+F4={}",
                    st.disable_win, st.disable_alttab, st.disable_altf4
                );
                0
            }
            Err(e) => {
                eprintln!("Keyboard lighting read failed: {e}");
                1
            }
        },
        Err(e) => {
            eprintln!("Failed to open keyboard: {e}");
            1
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--probe") {
        std::process::exit(run_probe());
    }
    if args.iter().any(|a| a == "--probe-kb") {
        std::process::exit(run_probe_kb());
    }
    let start_minimized = args.iter().any(|a| a == "--minimized");

    install_panic_hook();

    #[cfg(windows)]
    let _mutex_guard = match ensure_single_instance() {
        Some(h) => h,
        None => return,
    };

    let (mut cfg, cfg_notice) = AppConfig::load_or_create_with_notice();
    let mut telemetry = TelemetrySnapshot::default();
    let mut kb_status = KbStatus::default();
    let mut logs: Vec<String> = vec!["SuperFrame Hub started.".into()];
    if let Some(note) = cfg_notice {
        logs.push(note);
    }
    let embedded_html = build_embedded_html();

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // Forward tray clicks and menu actions into tao event loop
    let proxy_tray = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = ev
        {
            let _ = proxy_tray.send_event(UserEvent::TrayClick);
        }
    }));

    let proxy_menu = proxy.clone();
    MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
        let _ = proxy_menu.send_event(UserEvent::MenuAction(ev.id.0));
    }));

    let initial_icon = match tray::build_battery_icon(None, false, false, cfg.tray.icon_style)
        .or_else(|_| tray::build_app_icon())
    {
        Ok(ic) => ic,
        Err(e) => {
            show_error_dialog("SuperFrame Hub", &format!("Failed to build tray icon: {e}"));
            return;
        }
    };
    let tray_icon = match TrayIconBuilder::new()
        .with_icon(initial_icon)
        .with_tooltip("SuperFrame Hub — Scanning...")
        .with_menu(Box::new(build_tray_menu(&cfg)))
        .with_menu_on_left_click(false)
        .build()
    {
        Ok(t) => t,
        Err(e) => {
            show_error_dialog(
                "SuperFrame Hub",
                &format!("Failed to create system tray icon: {e}"),
            );
            return;
        }
    };

    let worker_tx = spawn_hid_worker(proxy.clone(), cfg.tray.poll_interval_secs);
    let kb_tx = spawn_kb_worker(
        proxy.clone(),
        cfg.keyboard.lighting.clone(),
        cfg.keyboard.auto_restore,
        cfg.keyboard.initialized_from_hw,
    );

    let mut window: Option<Window> = None;
    let mut webview: Option<WebView> = None;

    if !start_minimized {
        match create_window_and_webview(&event_loop, proxy.clone(), &embedded_html, &cfg.theme) {
            Ok((w, wv)) => {
                window = Some(w);
                webview = Some(wv);
            }
            Err(e) => {
                logs.push(format!("UI error: {e}"));
                show_error_dialog(
                    "SuperFrame Hub — UI Error",
                    &format!(
                        "{e}\n\nMake sure Microsoft Edge WebView2 Runtime is installed and up to date.\nThe system tray battery monitor and keyboard auto-restore will keep running."
                    ),
                );
            }
        }
    }

    event_loop.run(move |event, elwt, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                // Destroy WebView2 & window when closing to tray -> ~3 MB idle RAM!
                webview = None;
                window = None;
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                if let Some(w) = window.as_ref() {
                    push_json(
                        &webview,
                        &serde_json::json!({
                            "type": "win_state",
                            "maximized": w.is_maximized(),
                        }),
                    );
                }
            }
            Event::UserEvent(ue) => match ue {
                UserEvent::TrayClick => {
                    if let Some(w) = window.as_ref() {
                        w.set_focus();
                    } else {
                        match create_window_and_webview(
                            elwt,
                            proxy.clone(),
                            &embedded_html,
                            &cfg.theme,
                        ) {
                            Ok((w, wv)) => {
                                window = Some(w);
                                webview = Some(wv);
                            }
                            Err(e) => {
                                logs.push(format!("UI error: {e}"));
                                show_error_dialog(
                                    "SuperFrame Hub — UI Error",
                                    &format!(
                                        "{e}\n\nMake sure Microsoft Edge WebView2 Runtime is installed and up to date.\nThe tray monitor will keep running."
                                    ),
                                );
                            }
                        }
                    }
                }
                UserEvent::MenuAction(id) => match id.as_str() {
                    "open" => {
                        if let Some(w) = window.as_ref() {
                            w.set_focus();
                        } else {
                            match create_window_and_webview(
                                elwt,
                                proxy.clone(),
                                &embedded_html,
                                &cfg.theme,
                            ) {
                                Ok((w, wv)) => {
                                    window = Some(w);
                                    webview = Some(wv);
                                }
                                Err(e) => {
                                    logs.push(format!("UI error: {e}"));
                                    show_error_dialog(
                                        "SuperFrame Hub — UI Error",
                                        &format!(
                                            "{e}\n\nMake sure Microsoft Edge WebView2 Runtime is installed and up to date.\nThe tray monitor will keep running."
                                        ),
                                    );
                                }
                            }
                        }
                    }
                    "refresh" => {
                        let _ = worker_tx.send(WorkerCmd::Refresh);
                    }
                    "kb_restore" => {
                        let _ = kb_tx.send(KbWorkerCmd::Apply {
                            lighting: cfg.keyboard.lighting.clone(),
                            reason: "tray restore".into(),
                        });
                    }
                    "kb_read" => {
                        let _ = kb_tx.send(KbWorkerCmd::Read);
                    }
                    "autostart" => {
                        let next = !cfg.tray.autostart;
                        if set_autostart(next).is_ok() {
                            cfg.tray.autostart = next;
                            let _ = cfg.save();
                            tray_icon.set_menu(Some(Box::new(build_tray_menu(&cfg))));
                        }
                    }
                    "quit" => {
                        let _ = worker_tx.send(WorkerCmd::Shutdown);
                        let _ = kb_tx.send(KbWorkerCmd::Shutdown);
                        *control_flow = ControlFlow::Exit;
                    }
                    other if other.starts_with("dpi:") => {
                        if let Ok(idx) = other[4..].parse::<u8>() {
                            cfg.profiles[cfg.active_profile].active_dpi_index = idx.min(7);
                            let _ = cfg.save();
                            tray_icon.set_menu(Some(Box::new(build_tray_menu(&cfg))));
                            update_tray_visuals(&tray_icon, &cfg, &telemetry, &kb_status);
                            let rev = telemetry.battery.as_ref().map(|b| b.sensor_rev).unwrap_or(0x08);
                            let _ = worker_tx.send(WorkerCmd::Apply {
                                payload: cfg.to_write_payload(rev),
                                from_tray: true,
                            });
                        }
                    }
                    other if other.starts_with("poll:") => {
                        if cfg.active_profile != 1 {
                            if let Ok(hz) = other[5..].parse::<u16>() {
                                cfg.profiles[cfg.active_profile].poll_rate_hz = hz;
                                let _ = cfg.save();
                                tray_icon.set_menu(Some(Box::new(build_tray_menu(&cfg))));
                                update_tray_visuals(&tray_icon, &cfg, &telemetry, &kb_status);
                                let rev = telemetry.battery.as_ref().map(|b| b.sensor_rev).unwrap_or(0x08);
                                let _ = worker_tx.send(WorkerCmd::Apply {
                                    payload: cfg.to_write_payload(rev),
                                    from_tray: true,
                                });
                            }
                        }
                    }
                    _ => {}
                },
                UserEvent::Telemetry(tel) => {
                    telemetry = tel;
                    update_tray_visuals(&tray_icon, &cfg, &telemetry, &kb_status);
                    push_json(
                        &webview,
                        &serde_json::json!({
                            "type": "telemetry",
                            "telemetry": telemetry,
                        }),
                    );
                }
                UserEvent::LiveEvent(ev) => {
                    if let Some(p) = cfg.profiles.get_mut(ev.profile as usize) {
                        cfg.active_profile = ev.profile as usize;
                        p.active_dpi_index = ev.dpi_index.min(7);
                        p.poll_rate_hz = ev.poll_rate_hz;
                        let _ = cfg.save();
                    }
                    tray_icon.set_menu(Some(Box::new(build_tray_menu(&cfg))));
                    update_tray_visuals(&tray_icon, &cfg, &telemetry, &kb_status);
                    push_json(
                        &webview,
                        &serde_json::json!({
                            "type": "live_event",
                            "event": ev,
                        }),
                    );
                }
                UserEvent::KbState(st) => {
                    // On initial read-only sync before user has applied anything, mirror live hardware into config view
                    if !cfg.keyboard.initialized_from_hw {
                        if let Some(ref l) = st.lighting {
                            cfg.keyboard.lighting = l.clone();
                        }
                    }
                    kb_status = st;
                    update_tray_visuals(&tray_icon, &cfg, &telemetry, &kb_status);
                    push_json(
                        &webview,
                        &serde_json::json!({
                            "type": "kb_status",
                            "kb_status": kb_status,
                            "keyboard": cfg.keyboard,
                        }),
                    );
                }
                UserEvent::KbResult {
                    ok,
                    message,
                    log,
                    lighting,
                } => {
                    logs.push(log.clone());
                    if logs.len() > 150 {
                        logs.remove(0);
                    }
                    if let Some(l) = lighting {
                        cfg.keyboard.lighting = l;
                        let _ = cfg.save();
                    }
                    push_json(
                        &webview,
                        &serde_json::json!({
                            "type": "kb_result",
                            "ok": ok,
                            "message": message,
                            "log": log,
                            "keyboard": cfg.keyboard,
                        }),
                    );
                }
                UserEvent::ApplyDone {
                    ok,
                    message,
                    log,
                    from_tray,
                } => {
                    logs.push(log.clone());
                    if logs.len() > 150 {
                        logs.remove(0);
                    }
                    if from_tray {
                        push_json(
                            &webview,
                            &serde_json::json!({
                                "type": "toast",
                                "kind": if ok { "ok" } else { "err" },
                                "message": message,
                                "log": log,
                            }),
                        );
                    } else {
                        push_json(
                            &webview,
                            &serde_json::json!({
                                "type": "apply_result",
                                "ok": ok,
                                "message": message,
                                "log": log,
                            }),
                        );
                    }
                }
                UserEvent::Log(line) => {
                    logs.push(line.clone());
                    if logs.len() > 150 {
                        logs.remove(0);
                    }
                    push_json(
                        &webview,
                        &serde_json::json!({
                            "type": "log",
                            "line": line,
                        }),
                    );
                }
                UserEvent::IpcMessage(raw) => {
                    if let Ok(msg) = serde_json::from_str::<IncomingIpc>(&raw) {
                        match msg.cmd.as_str() {
                            "ready" => {
                                let is_max = window
                                    .as_ref()
                                    .map(|w| w.is_maximized())
                                    .unwrap_or(false);
                                push_json(
                                    &webview,
                                    &serde_json::json!({
                                        "type": "init",
                                        "version": env!("CARGO_PKG_VERSION"),
                                        "config": cfg,
                                        "telemetry": telemetry,
                                        "kb_status": kb_status,
                                        "logs": logs,
                                    }),
                                );
                                push_json(
                                    &webview,
                                    &serde_json::json!({
                                        "type": "win_state",
                                        "maximized": is_max,
                                    }),
                                );
                            }
                            "win_drag" => {
                                if let Some(w) = window.as_ref() {
                                    let _ = w.drag_window();
                                }
                            }
                            "win_minimize" => {
                                if let Some(w) = window.as_ref() {
                                    w.set_minimized(true);
                                }
                            }
                            "win_maximize" => {
                                if let Some(w) = window.as_ref() {
                                    let next = !w.is_maximized();
                                    w.set_maximized(next);
                                    push_json(
                                        &webview,
                                        &serde_json::json!({
                                            "type": "win_state",
                                            "maximized": next,
                                        }),
                                    );
                                }
                            }
                            "win_close" => {
                                webview = None;
                                window = None;
                            }
                            "win_resize" => {
                                if let (Some(w), Some(dir)) =
                                    (window.as_ref(), msg.dir.as_deref())
                                {
                                    let rd = match dir {
                                        "n" => Some(ResizeDirection::North),
                                        "s" => Some(ResizeDirection::South),
                                        "e" => Some(ResizeDirection::East),
                                        "w" => Some(ResizeDirection::West),
                                        "ne" => Some(ResizeDirection::NorthEast),
                                        "nw" => Some(ResizeDirection::NorthWest),
                                        "se" => Some(ResizeDirection::SouthEast),
                                        "sw" => Some(ResizeDirection::SouthWest),
                                        _ => None,
                                    };
                                    if let Some(d) = rd {
                                        let _ = w.drag_resize_window(d);
                                    }
                                }
                            }
                            "kb_read" => {
                                let _ = kb_tx.send(KbWorkerCmd::Read);
                            }
                            "kb_apply" => {
                                if let Some(l) = msg.lighting {
                                    cfg.keyboard.lighting = l.clone();
                                    cfg.keyboard.initialized_from_hw = true;
                                    let _ = cfg.save();
                                    let _ = kb_tx.send(KbWorkerCmd::Apply {
                                        lighting: l,
                                        reason: "apply".into(),
                                    });
                                }
                            }
                            "kb_set_autorestore" => {
                                let enable = msg.enable.unwrap_or(true);
                                cfg.keyboard.auto_restore = enable;
                                let _ = cfg.save();
                                let _ = kb_tx.send(KbWorkerCmd::SetAutoRestore {
                                    enable,
                                    lighting: cfg.keyboard.lighting.clone(),
                                    initialized: cfg.keyboard.initialized_from_hw,
                                });
                                push_json(
                                    &webview,
                                    &serde_json::json!({
                                        "type": "toast",
                                        "kind": "ok",
                                        "message": if enable {
                                            "Keyboard RGB auto-restore enabled."
                                        } else {
                                            "Keyboard RGB auto-restore disabled."
                                        },
                                    }),
                                );
                            }
                            "refresh" => {
                                let _ = worker_tx.send(WorkerCmd::Refresh);
                            }
                            "set_theme" => {
                                if let Some(raw_theme) = msg.theme {
                                    cfg.theme = config::normalize_theme(&raw_theme);
                                    let _ = cfg.save();
                                    #[cfg(windows)]
                                    if let Some(w) = window.as_ref() {
                                        apply_titlebar_theme(w, &cfg.theme);
                                    }
                                    push_json(
                                        &webview,
                                        &serde_json::json!({
                                            "type": "theme",
                                            "theme": cfg.theme,
                                        }),
                                    );
                                }
                            }
                            "set_tray_prefs" => {
                                if let Some(t) = msg.tray {
                                    cfg.tray.icon_style = t.icon_style;
                                    cfg.tray.show_smooth_percent = t.show_smooth_percent;
                                    cfg.tray.low_battery_threshold = t.low_battery_threshold.clamp(5, 50);
                                    cfg.tray.poll_interval_secs = t.poll_interval_secs.max(5);
                                    let _ = cfg.save();
                                    let _ = worker_tx.send(WorkerCmd::SetPollInterval(cfg.tray.poll_interval_secs));
                                    update_tray_visuals(&tray_icon, &cfg, &telemetry, &kb_status);
                                }
                            }
                            "set_autostart" => {
                                let enable = msg.enable.unwrap_or(false);
                                match set_autostart(enable) {
                                    Ok(()) => {
                                        cfg.tray.autostart = enable;
                                        let _ = cfg.save();
                                        tray_icon.set_menu(Some(Box::new(build_tray_menu(&cfg))));
                                        push_json(
                                            &webview,
                                            &serde_json::json!({
                                                "type": "toast",
                                                "kind": "ok",
                                                "message": if enable { "Auto-start enabled." } else { "Auto-start disabled." },
                                            }),
                                        );
                                    }
                                    Err(e) => {
                                        push_json(
                                            &webview,
                                            &serde_json::json!({
                                                "type": "toast",
                                                "kind": "err",
                                                "message": format!("Failed to update startup setting: {e}"),
                                            }),
                                        );
                                    }
                                }
                            }
                            "import_official" => {
                                match cfg.import_official_configs() {
                                    Ok(note) => {
                                        let _ = cfg.save();
                                        tray_icon.set_menu(Some(Box::new(build_tray_menu(&cfg))));
                                        push_json(
                                            &webview,
                                            &serde_json::json!({
                                                "type": "init",
                                                "config": cfg,
                                                "telemetry": telemetry,
                                                "kb_status": kb_status,
                                                "logs": logs,
                                            }),
                                        );
                                        push_json(
                                            &webview,
                                            &serde_json::json!({
                                                "type": "toast",
                                                "kind": "ok",
                                                "message": note,
                                            }),
                                        );
                                    }
                                    Err(e) => {
                                        push_json(
                                            &webview,
                                            &serde_json::json!({
                                                "type": "toast",
                                                "kind": "err",
                                                "message": e,
                                            }),
                                        );
                                    }
                                }
                            }
                            "reset_profile" => {
                                let idx = msg.index.unwrap_or(cfg.active_profile).min(4);
                                cfg.profiles[idx] = MouseProfile::factory_default(idx);
                                let _ = cfg.save();
                                tray_icon.set_menu(Some(Box::new(build_tray_menu(&cfg))));
                                push_json(
                                    &webview,
                                    &serde_json::json!({
                                        "type": "init",
                                        "version": env!("CARGO_PKG_VERSION"),
                                        "config": cfg,
                                        "telemetry": telemetry,
                                        "kb_status": kb_status,
                                        "logs": logs,
                                    }),
                                );
                                push_json(
                                    &webview,
                                    &serde_json::json!({
                                        "type": "toast",
                                        "kind": "ok",
                                        "message": format!("Profile {} reset to defaults. Click Apply to write.", idx + 1),
                                    }),
                                );
                            }
                            "apply_config" => {
                                if let Some(mut new_cfg) = msg.config {
                                    new_cfg.normalize();
                                    new_cfg.tray.autostart = cfg.tray.autostart;
                                    let theme_changed = new_cfg.theme != cfg.theme;
                                    cfg = new_cfg;
                                    let _ = cfg.save();
                                    #[cfg(windows)]
                                    if theme_changed {
                                        if let Some(w) = window.as_ref() {
                                            apply_titlebar_theme(w, &cfg.theme);
                                        }
                                    }
                                    tray_icon.set_menu(Some(Box::new(build_tray_menu(&cfg))));
                                    update_tray_visuals(&tray_icon, &cfg, &telemetry, &kb_status);
                                    let rev = telemetry
                                        .battery
                                        .as_ref()
                                        .map(|b| b.sensor_rev)
                                        .unwrap_or(0x08);
                                    let _ = worker_tx.send(WorkerCmd::Apply {
                                        payload: cfg.to_write_payload(rev),
                                        from_tray: false,
                                    });
                                }
                            }
                            _ => {}
                        }
                    }
                }
            },
            _ => {}
        }
    });
}
