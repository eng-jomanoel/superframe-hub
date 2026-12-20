#![windows_subsystem = "windows"]

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use tao::platform::windows::WindowExtWindows;
#[cfg(windows)]
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
#[cfg(windows)]
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteKeyW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE,
    REG_SZ,
};

const APP_PAYLOAD: &[u8] = include_bytes!("../target/release/superframe-hub.exe");
const INSTALLER_HTML: &str = include_str!("../ui/installer.html");

const APP_NAME: &str = "SuperFrame Hub";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const APP_PUBLISHER: &str = "SuperFrame Hub";
const APP_EXE_NAME: &str = "superframe-hub.exe";
const LEGACY_EXE_NAME: &str = "flick-pro-control.exe";
const UNINSTALL_EXE_NAME: &str = "Uninstall.exe";
const SHORTCUT_NAME: &str = "SuperFrame Hub.lnk";
const INSTALL_DIR_NAME: &str = "SuperFrame Hub";
const CONFIG_DIR_NAME: &str = "SuperFrameHub";

const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE_NAME: &str = "SuperFrameHub";
const LEGACY_RUN_VALUES: &[&str] = &["SuperFrameFlickPro", "FlickProControl"];
const UNINSTALL_KEY_PATH: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\SuperFrameHub";
const PERSONALIZE_KEY_PATH: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, PartialEq, Eq)]
struct CliOptions {
    silent: bool,
    uninstall: bool,
    purge: bool,
}

#[derive(Debug, Clone)]
struct InstallOptions {
    start_menu_shortcut: bool,
    desktop_shortcut: bool,
    autostart: bool,
    launch_after: bool,
}

impl Default for InstallOptions {
    fn default() -> Self {
        Self {
            start_menu_shortcut: true,
            desktop_shortcut: true,
            autostart: true,
            launch_after: true,
        }
    }
}

#[derive(Debug, Clone)]
struct UninstallOptions {
    purge: bool,
}

#[derive(Debug, Clone, Serialize)]
struct OperationOutcome {
    ok: bool,
    mode: String,
    message: String,
    details: Vec<String>,
    launched: bool,
    purged: bool,
}

#[derive(Debug, Deserialize)]
struct IncomingIpc {
    cmd: String,
    #[serde(default)]
    start_menu: Option<bool>,
    #[serde(default)]
    desktop: Option<bool>,
    #[serde(default)]
    autostart: Option<bool>,
    #[serde(default)]
    launch: Option<bool>,
    #[serde(default)]
    purge: Option<bool>,
}

#[derive(Debug)]
enum UserEvent {
    IpcMessage(String),
    OperationDone(OperationOutcome, Option<PathBuf>),
}

fn parse_cli_args(args: &[String], exe_name: Option<&str>) -> CliOptions {
    let mut silent = false;
    let mut uninstall = exe_name
        .map(|n| n.eq_ignore_ascii_case(UNINSTALL_EXE_NAME))
        .unwrap_or(false);
    let mut purge = false;

    for arg in args {
        let lower = arg.trim().to_ascii_lowercase();
        match lower.as_str() {
            "--silent" | "-silent" | "/silent" | "/quiet" | "--quiet" | "/s" => silent = true,
            "--uninstall" | "-uninstall" | "/uninstall" => uninstall = true,
            "--purge" | "-purge" | "/purge" => purge = true,
            _ => {}
        }
    }

    CliOptions {
        silent,
        uninstall,
        purge,
    }
}

fn default_install_dir_from(local_app_data: Option<&str>, user_profile: Option<&str>) -> PathBuf {
    let base = local_app_data
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            user_profile
                .filter(|s| !s.trim().is_empty())
                .map(|p| PathBuf::from(p).join("AppData").join("Local"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Programs").join(INSTALL_DIR_NAME)
}

fn default_install_dir() -> PathBuf {
    let local = std::env::var("LOCALAPPDATA").ok();
    let profile = std::env::var("USERPROFILE").ok();
    default_install_dir_from(local.as_deref(), profile.as_deref())
}

fn start_menu_shortcut_path_from(app_data: Option<&str>) -> Option<PathBuf> {
    app_data.filter(|s| !s.trim().is_empty()).map(|base| {
        PathBuf::from(base)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join(SHORTCUT_NAME)
    })
}

fn start_menu_shortcut_path() -> Option<PathBuf> {
    let app_data = std::env::var("APPDATA").ok();
    start_menu_shortcut_path_from(app_data.as_deref())
}

fn desktop_shortcut_path_from(user_profile: Option<&str>) -> Option<PathBuf> {
    user_profile
        .filter(|s| !s.trim().is_empty())
        .map(|base| PathBuf::from(base).join("Desktop").join(SHORTCUT_NAME))
}

fn desktop_shortcut_path() -> Option<PathBuf> {
    let profile = std::env::var("USERPROFILE").ok();
    desktop_shortcut_path_from(profile.as_deref())
}

fn config_dir_from(app_data: Option<&str>) -> Option<PathBuf> {
    app_data
        .filter(|s| !s.trim().is_empty())
        .map(|base| PathBuf::from(base).join(CONFIG_DIR_NAME))
}

fn config_dir() -> Option<PathBuf> {
    let app_data = std::env::var("APPDATA").ok();
    config_dir_from(app_data.as_deref())
}

fn normalize_windows_path_for_compare(path: &Path) -> String {
    let mut s = path.to_string_lossy().replace('/', "\\");
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        s = stripped.to_string();
    }
    while s.len() > 3 && s.ends_with('\\') {
        s.pop();
    }
    s.to_ascii_lowercase()
}

fn paths_equal_ci(a: &Path, b: &Path) -> bool {
    normalize_windows_path_for_compare(a) == normalize_windows_path_for_compare(b)
}

fn escape_ps_single_quoted(value: &str) -> String {
    value.replace('\'', "''")
}

fn build_shortcut_ps_script(
    lnk_path: &Path,
    target_path: &Path,
    working_dir: &Path,
    description: &str,
) -> String {
    let lnk = escape_ps_single_quoted(&lnk_path.to_string_lossy());
    let target = escape_ps_single_quoted(&target_path.to_string_lossy());
    let workdir = escape_ps_single_quoted(&working_dir.to_string_lossy());
    let desc = escape_ps_single_quoted(description);
    let icon = format!("{target},0");

    format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $s = $ws.CreateShortcut('{lnk}'); \
         $s.TargetPath = '{target}'; \
         $s.WorkingDirectory = '{workdir}'; \
         $s.IconLocation = '{icon}'; \
         $s.Description = '{desc}'; \
         $s.Save()"
    )
}

fn format_uninstall_string(uninstall_exe: &Path) -> String {
    format!("\"{}\" --uninstall", uninstall_exe.display())
}

fn format_autostart_command(app_exe: &Path) -> String {
    format!("\"{}\" --minimized", app_exe.display())
}

fn is_safe_uninstall_dir(dir: &Path) -> bool {
    let raw = dir.to_string_lossy();
    let trimmed = raw.trim().trim_end_matches(['\\', '/']);
    if trimmed.len() <= 3 {
        return false;
    }
    dir.file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.eq_ignore_ascii_case(INSTALL_DIR_NAME))
        .unwrap_or(false)
}

fn build_delayed_rmdir_raw_arg(install_dir: &Path) -> Result<String, String> {
    if !is_safe_uninstall_dir(install_dir) {
        return Err(format!(
            "Refusing to remove unexpected install directory: {}",
            install_dir.display()
        ));
    }
    let clean = install_dir
        .to_string_lossy()
        .replace('"', "")
        .trim_end_matches(['\\', '/'])
        .to_string();
    Ok(format!(
        "/d /s /c \"ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{clean}\"\"",
    ))
}

fn estimated_size_kb(app_bytes: usize, installer_bytes: usize) -> u32 {
    let total = (app_bytes as u64).saturating_add(installer_bytes as u64);
    total.div_ceil(1024).max(1).min(u32::MAX as u64) as u32
}

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

#[cfg(windows)]
fn reg_set_sz(subkey: &str, name: &str, value: &str) -> Result<(), String> {
    unsafe {
        let sk = to_wide(subkey);
        let vn = to_wide(name);
        let data = to_wide(value);
        let mut hkey = std::ptr::null_mut();
        let rc = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            sk.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            std::ptr::null(),
            &mut hkey,
            std::ptr::null_mut(),
        );
        if rc != 0 {
            return Err(format!("RegCreateKeyExW({subkey}) failed with code {rc}"));
        }
        let rc2 = RegSetValueExW(
            hkey,
            vn.as_ptr(),
            0,
            REG_SZ,
            data.as_ptr() as *const u8,
            (data.len() * 2) as u32,
        );
        RegCloseKey(hkey);
        if rc2 != 0 {
            return Err(format!("RegSetValueExW({name}) failed with code {rc2}"));
        }
        Ok(())
    }
}

#[cfg(windows)]
fn reg_set_dword(subkey: &str, name: &str, value: u32) -> Result<(), String> {
    unsafe {
        let sk = to_wide(subkey);
        let vn = to_wide(name);
        let mut hkey = std::ptr::null_mut();
        let rc = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            sk.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            std::ptr::null(),
            &mut hkey,
            std::ptr::null_mut(),
        );
        if rc != 0 {
            return Err(format!("RegCreateKeyExW({subkey}) failed with code {rc}"));
        }
        let bytes = value.to_le_bytes();
        let rc2 = RegSetValueExW(
            hkey,
            vn.as_ptr(),
            0,
            REG_DWORD,
            bytes.as_ptr(),
            bytes.len() as u32,
        );
        RegCloseKey(hkey);
        if rc2 != 0 {
            return Err(format!("RegSetValueExW({name}) failed with code {rc2}"));
        }
        Ok(())
    }
}

#[cfg(windows)]
fn reg_delete_value(subkey: &str, name: &str) -> Result<(), String> {
    unsafe {
        let sk = to_wide(subkey);
        let vn = to_wide(name);
        let mut hkey = std::ptr::null_mut();
        let rc = RegOpenKeyExW(HKEY_CURRENT_USER, sk.as_ptr(), 0, KEY_WRITE, &mut hkey);
        if rc == 2 {
            return Ok(());
        }
        if rc != 0 {
            return Err(format!("RegOpenKeyExW({subkey}) failed with code {rc}"));
        }
        let rc2 = RegDeleteValueW(hkey, vn.as_ptr());
        RegCloseKey(hkey);
        if rc2 == 0 || rc2 == 2 {
            Ok(())
        } else {
            Err(format!("RegDeleteValueW({name}) failed with code {rc2}"))
        }
    }
}

#[cfg(windows)]
fn reg_delete_key(subkey: &str) -> Result<(), String> {
    unsafe {
        let sk = to_wide(subkey);
        let rc = RegDeleteKeyW(HKEY_CURRENT_USER, sk.as_ptr());
        if rc == 0 || rc == 2 {
            Ok(())
        } else {
            Err(format!("RegDeleteKeyW({subkey}) failed with code {rc}"))
        }
    }
}

#[cfg(windows)]
fn system_prefers_dark() -> bool {
    unsafe {
        let sk = to_wide(PERSONALIZE_KEY_PATH);
        let vn = to_wide("AppsUseLightTheme");
        let mut hkey = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, sk.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }
        let mut data: u32 = 1;
        let mut data_len = std::mem::size_of::<u32>() as u32;
        let mut val_type: u32 = 0;
        let rc = RegQueryValueExW(
            hkey,
            vn.as_ptr(),
            std::ptr::null(),
            &mut val_type,
            &mut data as *mut u32 as *mut u8,
            &mut data_len,
        );
        RegCloseKey(hkey);
        rc == 0 && val_type == REG_DWORD && data == 0
    }
}

#[cfg(windows)]
fn apply_dwm_theme(window: &tao::window::Window, dark: bool) {
    let hwnd = window.hwnd() as _;
    let enabled: i32 = if dark { 1 } else { 0 };
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &enabled as *const i32 as *const std::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

#[cfg(windows)]
fn stop_running_processes() {
    for image in [APP_EXE_NAME, LEGACY_EXE_NAME] {
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", image])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    thread::sleep(Duration::from_millis(250));
}

#[cfg(windows)]
fn create_shortcut(
    lnk_path: &Path,
    target_path: &Path,
    working_dir: &Path,
    description: &str,
) -> Result<(), String> {
    if let Some(parent) = lnk_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create shortcut directory: {e}"))?;
    }
    let script = build_shortcut_ps_script(lnk_path, target_path, working_dir, description);
    let status = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("Failed to launch PowerShell for shortcut: {e}"))?;

    if !status.success() {
        return Err(format!(
            "Shortcut creation failed for {} (exit code {:?})",
            lnk_path.display(),
            status.code()
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn write_file_with_retry(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut last_err = None;
    for attempt in 0..4 {
        match fs::write(path, bytes) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                if attempt < 3 {
                    thread::sleep(Duration::from_millis(250));
                }
            }
        }
    }
    Err(format!(
        "Failed to write {}: {}",
        path.display(),
        last_err.map(|e| e.to_string()).unwrap_or_default()
    ))
}

#[cfg(windows)]
fn perform_install(opts: &InstallOptions) -> Result<OperationOutcome, String> {
    let mut details = Vec::new();

    stop_running_processes();

    let install_dir = default_install_dir();
    fs::create_dir_all(&install_dir).map_err(|e| {
        format!(
            "Failed to create install directory {}: {e}",
            install_dir.display()
        )
    })?;

    let app_exe = install_dir.join(APP_EXE_NAME);
    write_file_with_retry(&app_exe, APP_PAYLOAD)?;
    details.push(format!("Installed {}", app_exe.display()));

    let uninstall_exe = install_dir.join(UNINSTALL_EXE_NAME);
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Failed to locate current installer executable: {e}"))?;
    let mut installer_size = 0usize;
    if let Ok(meta) = fs::metadata(&current_exe) {
        installer_size = meta.len() as usize;
    }

    if !paths_equal_ci(&current_exe, &uninstall_exe) {
        fs::copy(&current_exe, &uninstall_exe).map_err(|e| {
            format!(
                "Failed to copy uninstaller to {}: {e}",
                uninstall_exe.display()
            )
        })?;
        details.push(format!("Installed {}", uninstall_exe.display()));
    } else {
        details.push("Uninstaller already in place".into());
    }

    if opts.start_menu_shortcut {
        if let Some(lnk) = start_menu_shortcut_path() {
            create_shortcut(&lnk, &app_exe, &install_dir, APP_NAME)?;
            details.push("Created Start Menu shortcut".into());
        }
    }

    if opts.desktop_shortcut {
        if let Some(lnk) = desktop_shortcut_path() {
            create_shortcut(&lnk, &app_exe, &install_dir, APP_NAME)?;
            details.push("Created Desktop shortcut".into());
        }
    }

    // Register Windows Installed Apps / Add or Remove Programs entry.
    let uninstall_string = format_uninstall_string(&uninstall_exe);
    let display_icon = format!("{},0", app_exe.display());
    let est_kb = estimated_size_kb(APP_PAYLOAD.len(), installer_size);

    reg_set_sz(UNINSTALL_KEY_PATH, "DisplayName", APP_NAME)?;
    reg_set_sz(UNINSTALL_KEY_PATH, "DisplayVersion", APP_VERSION)?;
    reg_set_sz(UNINSTALL_KEY_PATH, "Publisher", APP_PUBLISHER)?;
    reg_set_sz(
        UNINSTALL_KEY_PATH,
        "InstallLocation",
        &install_dir.to_string_lossy(),
    )?;
    reg_set_sz(UNINSTALL_KEY_PATH, "DisplayIcon", &display_icon)?;
    reg_set_sz(UNINSTALL_KEY_PATH, "UninstallString", &uninstall_string)?;
    reg_set_dword(UNINSTALL_KEY_PATH, "EstimatedSize", est_kb)?;
    reg_set_dword(UNINSTALL_KEY_PATH, "NoModify", 1)?;
    reg_set_dword(UNINSTALL_KEY_PATH, "NoRepair", 1)?;
    details.push("Registered in Windows Installed Apps".into());

    // Configure startup entry and clean up legacy Run values.
    if opts.autostart {
        let cmd = format_autostart_command(&app_exe);
        reg_set_sz(RUN_KEY_PATH, RUN_VALUE_NAME, &cmd)?;
        for legacy in LEGACY_RUN_VALUES {
            let _ = reg_delete_value(RUN_KEY_PATH, legacy);
        }
        details.push("Enabled automatic startup with Windows".into());
    } else {
        let _ = reg_delete_value(RUN_KEY_PATH, RUN_VALUE_NAME);
        for legacy in LEGACY_RUN_VALUES {
            let _ = reg_delete_value(RUN_KEY_PATH, legacy);
        }
    }

    let mut launched = false;
    if opts.launch_after {
        Command::new(&app_exe)
            .current_dir(&install_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Installed, but failed to launch {APP_NAME}: {e}"))?;
        launched = true;
        details.push(format!("Launched {APP_NAME}"));
    }

    Ok(OperationOutcome {
        ok: true,
        mode: "install".into(),
        message: format!("{APP_NAME} v{APP_VERSION} has been installed successfully."),
        details,
        launched,
        purged: false,
    })
}

#[cfg(windows)]
fn schedule_dir_removal(install_dir: &Path) -> Result<(), String> {
    let raw_arg = build_delayed_rmdir_raw_arg(install_dir)?;
    Command::new("cmd")
        .raw_arg(raw_arg)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to schedule directory cleanup: {e}"))?;
    Ok(())
}

#[cfg(windows)]
fn perform_uninstall(opts: &UninstallOptions) -> Result<(OperationOutcome, Option<PathBuf>), String> {
    let mut details = Vec::new();

    stop_running_processes();
    details.push("Stopped running SuperFrame processes".into());

    if let Some(lnk) = start_menu_shortcut_path() {
        if lnk.exists() {
            fs::remove_file(&lnk)
                .map_err(|e| format!("Failed to remove Start Menu shortcut: {e}"))?;
            details.push("Removed Start Menu shortcut".into());
        }
    }

    if let Some(lnk) = desktop_shortcut_path() {
        if lnk.exists() {
            fs::remove_file(&lnk)
                .map_err(|e| format!("Failed to remove Desktop shortcut: {e}"))?;
            details.push("Removed Desktop shortcut".into());
        }
    }

    reg_delete_value(RUN_KEY_PATH, RUN_VALUE_NAME)?;
    for legacy in LEGACY_RUN_VALUES {
        let _ = reg_delete_value(RUN_KEY_PATH, legacy);
    }
    details.push("Removed Windows startup entry".into());

    reg_delete_key(UNINSTALL_KEY_PATH)?;
    details.push("Removed Windows Installed Apps entry".into());

    let mut purged = false;
    if opts.purge {
        if let Some(cfg_dir) = config_dir() {
            if cfg_dir.exists() {
                fs::remove_dir_all(&cfg_dir).map_err(|e| {
                    format!(
                        "Failed to remove saved settings at {}: {e}",
                        cfg_dir.display()
                    )
                })?;
                purged = true;
                details.push(format!("Removed saved settings ({})", cfg_dir.display()));
            }
        }
    }

    let install_dir = default_install_dir();
    let cleanup_dir = if install_dir.exists() && is_safe_uninstall_dir(&install_dir) {
        details.push(format!(
            "Scheduled removal of {}",
            install_dir.display()
        ));
        Some(install_dir)
    } else {
        None
    };

    Ok((
        OperationOutcome {
            ok: true,
            mode: "uninstall".into(),
            message: format!("{APP_NAME} has been uninstalled from your computer."),
            details,
            launched: false,
            purged,
        },
        cleanup_dir,
    ))
}

fn push_json(webview: &wry::WebView, payload: &serde_json::Value) {
    if let Ok(json) = serde_json::to_string(payload) {
        let script = format!("window.__installerReceive && window.__installerReceive({json});");
        let _ = webview.evaluate_script(&script);
    }
}

fn start_worker_install(proxy: EventLoopProxy<UserEvent>, opts: InstallOptions) {
    thread::spawn(move || {
        let outcome = match perform_install(&opts) {
            Ok(out) => out,
            Err(err) => OperationOutcome {
                ok: false,
                mode: "install".into(),
                message: err,
                details: Vec::new(),
                launched: false,
                purged: false,
            },
        };
        let _ = proxy.send_event(UserEvent::OperationDone(outcome, None));
    });
}

fn start_worker_uninstall(proxy: EventLoopProxy<UserEvent>, opts: UninstallOptions) {
    thread::spawn(move || {
        let (outcome, cleanup_dir) = match perform_uninstall(&opts) {
            Ok(pair) => pair,
            Err(err) => (
                OperationOutcome {
                    ok: false,
                    mode: "uninstall".into(),
                    message: err,
                    details: Vec::new(),
                    launched: false,
                    purged: false,
                },
                None,
            ),
        };
        let _ = proxy.send_event(UserEvent::OperationDone(outcome, cleanup_dir));
    });
}

fn run_gui(cli: CliOptions) {
    let initial_mode = if cli.uninstall { "uninstall" } else { "install" };
    let title = if cli.uninstall {
        format!("Uninstall {APP_NAME}")
    } else {
        format!("{APP_NAME} Setup")
    };

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title(title)
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(540.0, 496.0))
        .with_resizable(false)
        .with_maximizable(false)
        .build(&event_loop)
        .expect("Failed to create installer window");

    #[cfg(windows)]
    {
        apply_dwm_theme(&window, system_prefers_dark());
        let corner_pref: u32 = 2; // DWMWCP_ROUND
        unsafe {
            let _ = DwmSetWindowAttribute(
                window.hwnd() as _,
                33,
                &corner_pref as *const _ as *const _,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }

    let ipc_proxy = proxy.clone();
    let webview = WebViewBuilder::new()
        .with_html(INSTALLER_HTML)
        .with_navigation_handler(|uri| {
            uri.is_empty()
                || uri == "about:blank"
                || uri.starts_with("data:")
                || uri.starts_with("http://wry.")
                || uri.starts_with("https://wry.")
        })
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(UserEvent::IpcMessage(req.body().to_string()));
        })
        .build(&window)
        .expect("Failed to create installer WebView");

    let install_dir = default_install_dir();
    let cfg_dir = config_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| r"%APPDATA%\SuperFrameHub".into());
    let app_size_mb = format!("{:.1} MB", APP_PAYLOAD.len() as f64 / (1024.0 * 1024.0));
    let mut pending_cleanup_dir: Option<PathBuf> = None;
    let mut busy = false;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if busy {
                    return;
                }
                if let Some(dir) = pending_cleanup_dir.take() {
                    let _ = schedule_dir_removal(&dir);
                }
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(user_event) => match user_event {
                UserEvent::OperationDone(outcome, cleanup_dir) => {
                    busy = false;
                    if cleanup_dir.is_some() {
                        pending_cleanup_dir = cleanup_dir;
                    }
                    push_json(
                        &webview,
                        &serde_json::json!({
                            "type": "done",
                            "ok": outcome.ok,
                            "mode": outcome.mode,
                            "message": outcome.message,
                            "details": outcome.details,
                            "launched": outcome.launched,
                            "purged": outcome.purged,
                        }),
                    );
                }
                UserEvent::IpcMessage(raw) => {
                    if let Ok(msg) = serde_json::from_str::<IncomingIpc>(&raw) {
                        match msg.cmd.as_str() {
                            "ready" => {
                                push_json(
                                    &webview,
                                    &serde_json::json!({
                                        "type": "init",
                                        "mode": initial_mode,
                                        "app_name": APP_NAME,
                                        "version": APP_VERSION,
                                        "install_dir": install_dir.to_string_lossy(),
                                        "config_dir": cfg_dir,
                                        "app_size_mb": app_size_mb,
                                        "purge_default": cli.purge,
                                    }),
                                );
                            }
                            "install" if !busy => {
                                busy = true;
                                let opts = InstallOptions {
                                    start_menu_shortcut: msg.start_menu.unwrap_or(true),
                                    desktop_shortcut: msg.desktop.unwrap_or(true),
                                    autostart: msg.autostart.unwrap_or(true),
                                    launch_after: msg.launch.unwrap_or(true),
                                };
                                start_worker_install(proxy.clone(), opts);
                            }
                            "uninstall" if !busy => {
                                busy = true;
                                let opts = UninstallOptions {
                                    purge: msg.purge.unwrap_or(false),
                                };
                                start_worker_uninstall(proxy.clone(), opts);
                            }
                            "win_drag" => {
                                let _ = window.drag_window();
                            }
                            "win_minimize" => {
                                window.set_minimized(true);
                            }
                            "close" if !busy => {
                                if let Some(dir) = pending_cleanup_dir.take() {
                                    let _ = schedule_dir_removal(&dir);
                                }
                                *control_flow = ControlFlow::Exit;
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let exe_name = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()));
    let cli = parse_cli_args(&args, exe_name.as_deref());

    if cli.silent {
        let code = if cli.uninstall {
            match perform_uninstall(&UninstallOptions { purge: cli.purge }) {
                Ok((_, cleanup_dir)) => {
                    if let Some(dir) = cleanup_dir {
                        let _ = schedule_dir_removal(&dir);
                    }
                    0
                }
                Err(_) => 1,
            }
        } else {
            match perform_install(&InstallOptions::default()) {
                Ok(_) => 0,
                Err(_) => 1,
            }
        };
        std::process::exit(code);
    }

    run_gui(cli);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_defaults_to_gui_install() {
        let opts = parse_cli_args(&[], Some("SuperFrame-Hub-Setup-1.0.0.exe"));
        assert_eq!(
            opts,
            CliOptions {
                silent: false,
                uninstall: false,
                purge: false,
            }
        );
    }

    #[test]
    fn cli_detects_uninstall_exe_name_case_insensitively() {
        let opts = parse_cli_args(&[], Some("uninstall.EXE"));
        assert!(opts.uninstall);
        assert!(!opts.silent);
        assert!(!opts.purge);
    }

    #[test]
    fn cli_parses_silent_uninstall_and_purge_flags() {
        let args = vec![
            "--silent".to_string(),
            "--uninstall".to_string(),
            "--purge".to_string(),
        ];
        let opts = parse_cli_args(&args, Some("SuperFrame-Hub-Setup.exe"));
        assert_eq!(
            opts,
            CliOptions {
                silent: true,
                uninstall: true,
                purge: true,
            }
        );
    }

    #[test]
    fn cli_parses_slash_silent_flag() {
        let args = vec!["/S".to_string(), "--unknown".to_string()];
        let opts = parse_cli_args(&args, None);
        assert!(opts.silent);
        assert!(!opts.uninstall);
        assert!(!opts.purge);
    }

    #[test]
    fn path_helpers_build_expected_windows_locations() {
        let install = default_install_dir_from(Some(r"C:\Users\Alice\AppData\Local"), None);
        assert_eq!(
            install,
            PathBuf::from(r"C:\Users\Alice\AppData\Local")
                .join("Programs")
                .join("SuperFrame Hub")
        );

        let install_fallback = default_install_dir_from(None, Some(r"C:\Users\Alice"));
        assert_eq!(
            install_fallback,
            PathBuf::from(r"C:\Users\Alice")
                .join("AppData")
                .join("Local")
                .join("Programs")
                .join("SuperFrame Hub")
        );

        let start = start_menu_shortcut_path_from(Some(r"C:\Users\Alice\AppData\Roaming"));
        assert_eq!(
            start,
            Some(
                PathBuf::from(r"C:\Users\Alice\AppData\Roaming")
                    .join("Microsoft")
                    .join("Windows")
                    .join("Start Menu")
                    .join("Programs")
                    .join("SuperFrame Hub.lnk")
            )
        );

        let desktop = desktop_shortcut_path_from(Some(r"C:\Users\Alice"));
        assert_eq!(
            desktop,
            Some(
                PathBuf::from(r"C:\Users\Alice")
                    .join("Desktop")
                    .join("SuperFrame Hub.lnk")
            )
        );

        let cfg = config_dir_from(Some(r"C:\Users\Alice\AppData\Roaming"));
        assert_eq!(
            cfg,
            Some(PathBuf::from(r"C:\Users\Alice\AppData\Roaming").join("SuperFrameHub"))
        );
    }

    #[test]
    fn paths_equal_ci_normalizes_case_slashes_and_prefix() {
        let a = Path::new(r"\\?\C:\Users\Alice\AppData\Local\Programs\SuperFrame Hub\Uninstall.exe");
        let b = Path::new(r"c:/users/alice/appdata/local/programs/superframe hub/uninstall.exe");
        assert!(paths_equal_ci(a, b));

        let c = Path::new(r"C:\Users\Alice\Downloads\SuperFrame-Hub-Setup.exe");
        assert!(!paths_equal_ci(a, c));
    }

    #[test]
    fn powershell_escaping_doubles_single_quotes() {
        let s = r"C:\Users\O'Brien\Desktop\SuperFrame Hub.lnk";
        assert_eq!(
            escape_ps_single_quoted(s),
            r"C:\Users\O''Brien\Desktop\SuperFrame Hub.lnk"
        );

        let script = build_shortcut_ps_script(
            Path::new(r"C:\Users\O'Brien\Desktop\SuperFrame Hub.lnk"),
            Path::new(r"C:\Users\O'Brien\AppData\Local\Programs\SuperFrame Hub\superframe-hub.exe"),
            Path::new(r"C:\Users\O'Brien\AppData\Local\Programs\SuperFrame Hub"),
            "SuperFrame Hub",
        );
        assert!(script.contains("O''Brien"));
        assert!(script.contains("CreateShortcut("));
        assert!(script.contains("$s.Save()"));
    }

    #[test]
    fn uninstall_and_autostart_commands_are_properly_quoted() {
        assert_eq!(
            format_uninstall_string(Path::new(
                r"C:\Users\Alice\AppData\Local\Programs\SuperFrame Hub\Uninstall.exe"
            )),
            r#""C:\Users\Alice\AppData\Local\Programs\SuperFrame Hub\Uninstall.exe" --uninstall"#
        );
        assert_eq!(
            format_autostart_command(Path::new(
                r"C:\Users\Alice\AppData\Local\Programs\SuperFrame Hub\superframe-hub.exe"
            )),
            r#""C:\Users\Alice\AppData\Local\Programs\SuperFrame Hub\superframe-hub.exe" --minimized"#
        );
    }

    #[test]
    fn delayed_rmdir_validates_target_directory_and_formats_cmd() {
        assert!(is_safe_uninstall_dir(Path::new(
            r"C:\Users\Alice\AppData\Local\Programs\SuperFrame Hub"
        )));
        assert!(!is_safe_uninstall_dir(Path::new(r"C:\")));
        assert!(!is_safe_uninstall_dir(Path::new(r"C:\Users\Alice")));

        let raw = build_delayed_rmdir_raw_arg(Path::new(
            r"C:\Users\Alice\AppData\Local\Programs\SuperFrame Hub\",
        ))
        .expect("safe dir");
        assert!(raw.contains("ping -n 3 127.0.0.1 >nul & rmdir /s /q"));
        assert!(raw.contains(r#""C:\Users\Alice\AppData\Local\Programs\SuperFrame Hub""#));

        assert!(build_delayed_rmdir_raw_arg(Path::new(r"C:\Windows")).is_err());
    }

    #[test]
    fn estimated_size_kb_rounds_up_and_has_floor_of_1() {
        assert_eq!(estimated_size_kb(0, 0), 1);
        assert_eq!(estimated_size_kb(1024, 0), 1);
        assert_eq!(estimated_size_kb(1025, 0), 2);
        assert_eq!(estimated_size_kb(2000, 1000), 3);
    }
}
