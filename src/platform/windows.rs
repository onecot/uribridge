use crate::router::RouteResult;
use std::env;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr;
use windows_sys::Win32::Foundation::{CloseHandle, MAX_PATH};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, CREATE_NO_WINDOW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Shell::{
    SHChangeNotify, ShellExecuteW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, SW_SHOWNOACTIVATE, SW_SHOWNORMAL,
};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;

const PROG_ID: &str = "URIBridgeURL";
const START_MENU_KEY: &str = r"Software\Clients\StartMenuInternet\URIBridge";
const REGISTERED_APPS_KEY: &str = r"Software\RegisteredApplications";
const CLASSES_PROG_ID_KEY: &str = r"Software\Classes\URIBridgeURL";

#[derive(Debug, Clone)]
pub struct RegistrationStatus {
    pub handler_path: PathBuf,
    pub registered: bool,
    pub http_prog_id: Option<String>,
    pub https_prog_id: Option<String>,
}

fn to_wide_null(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

pub fn is_self_target(target: &str) -> bool {
    let lower = target.trim().to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "dev.onecot.uribridge"
            | "uribridge"
            | "uribridge.exe"
            | "uribridge-handler"
            | "uribridge-handler.exe"
    ) {
        return true;
    }
    let path = Path::new(target);
    is_self_executable(path)
}

pub fn is_self_executable(path: &Path) -> bool {
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        let lower = name.to_ascii_lowercase();
        if lower == "uribridge.exe" || lower == "uribridge-handler.exe" {
            return true;
        }
    }
    if let (Ok(cur), Ok(cand)) = (env::current_exe(), path.canonicalize()) {
        if let Ok(cur_canon) = cur.canonicalize() {
            if cur_canon == cand {
                return true;
            }
        }
    }
    false
}

/// Maps a browser/app alias or macOS bundle ID to candidate Windows executable names
/// and well-known relative install paths.
pub fn windows_candidates_for_target(target: &str) -> (&'static [&'static str], &'static [&'static str]) {
    match target.trim().to_ascii_lowercase().as_str() {
        "edge" | "microsoft edge" | "com.microsoft.edgemac" | "msedge" | "msedge.exe" => (
            &["msedge.exe"],
            &[
                r"Microsoft\Edge\Application\msedge.exe",
            ],
        ),
        "chrome" | "google chrome" | "com.google.chrome" | "chrome.exe" => (
            &["chrome.exe"],
            &[
                r"Google\Chrome\Application\chrome.exe",
            ],
        ),
        "firefox" | "org.mozilla.firefox" | "firefox.exe" => (
            &["firefox.exe"],
            &[
                r"Mozilla Firefox\firefox.exe",
            ],
        ),
        "brave" | "com.brave.browser" | "brave.exe" => (
            &["brave.exe"],
            &[
                r"BraveSoftware\Brave-Browser\Application\brave.exe",
            ],
        ),
        "arc" | "company.thebrowser.browser" | "arc.exe" => (
            &["Arc.exe"],
            &[
                r"Microsoft\WindowsApps\Arc.exe",
            ],
        ),
        "vivaldi" | "com.vivaldi.vivaldi" | "vivaldi.exe" => (
            &["vivaldi.exe"],
            &[
                r"Vivaldi\Application\vivaldi.exe",
            ],
        ),
        "opera" | "com.operasoftware.opera" | "opera.exe" => (
            &["opera.exe", "launcher.exe"],
            &[
                r"Programs\Opera\opera.exe",
                r"Programs\Opera\launcher.exe",
                r"Opera\opera.exe",
            ],
        ),
        "zen" | "app.zen-browser.zen" | "zen.exe" => (
            &["zen.exe"],
            &[
                r"Zen Browser\zen.exe",
            ],
        ),
        "chromium" | "chromium.exe" => (
            &["chrome.exe", "chromium.exe"],
            &[
                r"Chromium\Application\chrome.exe",
            ],
        ),
        "librewolf" | "librewolf.exe" => (
            &["librewolf.exe"],
            &[
                r"LibreWolf\librewolf.exe",
            ],
        ),
        "zotero" | "org.zotero.zotero" | "zotero.exe" => (
            &["zotero.exe"],
            &[
                r"Zotero\zotero.exe",
            ],
        ),
        "obsidian" | "md.obsidian" | "obsidian.exe" => (
            &["Obsidian.exe"],
            &[
                r"Programs\Obsidian\Obsidian.exe",
                r"Obsidian\Obsidian.exe",
            ],
        ),
        "slack" | "com.tinyspeck.slackmacgap" | "slack.exe" => (
            &["slack.exe"],
            &[
                r"slack\slack.exe",
            ],
        ),
        "vs code" | "visual studio code" | "com.microsoft.vscode" | "code" | "code.exe" => (
            &["Code.exe"],
            &[
                r"Programs\Microsoft VS Code\Code.exe",
                r"Microsoft VS Code\Code.exe",
            ],
        ),
        "zoom" | "us.zoom.xos" | "zoom.exe" => (
            &["Zoom.exe"],
            &[
                r"Zoom\bin\Zoom.exe",
            ],
        ),
        "notion" | "notion.id" | "notion.exe" => (
            &["Notion.exe"],
            &[
                r"Programs\Notion\Notion.exe",
            ],
        ),
        "linear" | "com.linear" | "linear.exe" => (
            &["Linear.exe"],
            &[
                r"Programs\Linear\Linear.exe",
            ],
        ),
        _ => (&[], &[]),
    }
}

fn lookup_app_path_registry(exe_name: &str) -> Option<PathBuf> {
    let subkey = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe_name}");
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let hk = RegKey::predef(root);
        if let Ok(key) = hk.open_subkey_with_flags(&subkey, KEY_READ) {
            if let Ok(val) = key.get_value::<String, _>("") {
                let cleaned = val.trim().trim_matches('"');
                if !cleaned.is_empty() {
                    let path = PathBuf::from(cleaned);
                    if path.exists() && !is_self_executable(&path) {
                        return Some(path);
                    }
                }
            }
        }
    }
    None
}

fn lookup_common_install_paths(relative_paths: &[&str]) -> Option<PathBuf> {
    let bases: Vec<PathBuf> = [
        env::var_os("ProgramFiles"),
        env::var_os("ProgramFiles(x86)"),
        env::var_os("LOCALAPPDATA"),
    ]
    .into_iter()
    .flatten()
    .map(PathBuf::from)
    .collect();

    for base in &bases {
        for rel in relative_paths {
            let candidate = base.join(rel);
            if candidate.exists() && !is_self_executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

/// Resolves a target browser/app name, bundle ID, or `.exe` path to an installed Windows executable.
pub fn resolve_windows_executable(target: &str) -> Option<PathBuf> {
    let trimmed = target.trim().trim_matches('"');
    if trimmed.is_empty() || is_self_target(trimmed) {
        return None;
    }

    // 1. Direct path on disk
    let direct = PathBuf::from(trimmed);
    if direct.is_absolute() && direct.exists() && !is_self_executable(&direct) {
        return Some(direct);
    }

    // 2. Known alias or bundle ID
    let (exe_names, rel_paths) = windows_candidates_for_target(trimmed);
    for exe in exe_names {
        if let Some(found) = lookup_app_path_registry(exe) {
            return Some(found);
        }
    }
    if let Some(found) = lookup_common_install_paths(rel_paths) {
        return Some(found);
    }

    // 3. Direct `.exe` name in App Paths or PATH
    if trimmed.to_ascii_lowercase().ends_with(".exe") {
        if let Some(found) = lookup_app_path_registry(trimmed) {
            return Some(found);
        }
        if let Some(paths) = env::var_os("PATH") {
            for dir in env::split_paths(&paths) {
                let candidate = dir.join(trimmed);
                if candidate.exists() && !is_self_executable(&candidate) {
                    return Some(candidate);
                }
            }
        }
    }

    None
}

fn fallback_windows_browser() -> Option<PathBuf> {
    for candidate in ["Edge", "Chrome", "Firefox", "Brave"] {
        if let Some(exe) = resolve_windows_executable(candidate) {
            return Some(exe);
        }
    }
    None
}

fn shell_execute_open(target: &str, open_in_background: bool) -> Result<(), String> {
    let verb = to_wide_null(OsStr::new("open"));
    let file = to_wide_null(OsStr::new(target));
    let show_cmd = if open_in_background {
        SW_SHOWNOACTIVATE
    } else {
        SW_SHOWNORMAL
    };

    let ret = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            ptr::null(),
            ptr::null(),
            show_cmd,
        )
    };

    if (ret as isize) <= 32 {
        Err(format!(
            "ShellExecuteW failed with code {} for {target}",
            ret as isize
        ))
    } else {
        Ok(())
    }
}

fn sanitize_url_arg(url: &str) -> String {
    url.chars()
        .filter(|&c| c != '"' && !c.is_control())
        .collect()
}

fn launch_executable_with_url(
    exe: &Path,
    url: &str,
    open_in_background: bool,
) -> Result<(), String> {
    if is_self_executable(exe) {
        return Err("Refusing to launch URIBridge itself (self-loop prevented)".to_string());
    }

    let safe_url = sanitize_url_arg(url);
    if safe_url.is_empty() || safe_url.starts_with('-') {
        return Err("Refusing to launch executable with unsafe URL argument".to_string());
    }

    if open_in_background {
        // Use ShellExecuteW with SW_SHOWNOACTIVATE so the target opens without stealing focus
        let verb = to_wide_null(OsStr::new("open"));
        let file = to_wide_null(exe.as_os_str());
        let params = to_wide_null(OsStr::new(&format!("\"{}\"", safe_url)));
        let ret = unsafe {
            ShellExecuteW(
                ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                params.as_ptr(),
                ptr::null(),
                SW_SHOWNOACTIVATE,
            )
        };
        if (ret as isize) > 32 {
            return Ok(());
        }
    }

    Command::new(exe)
        .arg(&safe_url)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to launch {}: {e}", exe.display()))
}

pub fn open_route(result: &RouteResult) -> Result<(), String> {
    if result.url_string.trim().is_empty() {
        return Ok(());
    }

    let Some(target) = result.target_bundle_id.as_deref() else {
        return shell_execute_open(&result.url_string, result.open_in_background);
    };

    let resolved_exe = if is_self_target(target) {
        fallback_windows_browser()
    } else {
        resolve_windows_executable(target).or_else(|| {
            if !result.is_custom_scheme {
                fallback_windows_browser()
            } else {
                None
            }
        })
    };

    if let Some(exe) = resolved_exe {
        launch_executable_with_url(&exe, &result.url_string, result.open_in_background)
    } else if result.is_custom_scheme {
        shell_execute_open(&result.url_string, result.open_in_background)
    } else {
        Err(format!(
            "Could not find installed browser for target '{target}'"
        ))
    }
}

pub fn handler_exe_path() -> PathBuf {
    if let Ok(current) = env::current_exe() {
        if let Some(dir) = current.parent() {
            let sibling = dir.join("uribridge-handler.exe");
            if sibling.exists() {
                return sibling;
            }
        }
        return current;
    }
    PathBuf::from("uribridge-handler.exe")
}

pub fn register_handler(open_settings: bool) -> Result<PathBuf, String> {
    let handler = handler_exe_path();
    let handler_str = handler.to_string_lossy().to_string();
    let open_cmd = format!("\"{handler_str}\" \"%1\"");
    let icon_val = format!("\"{handler_str}\",0");

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    // 1. StartMenuInternet\URIBridge
    let (sm_key, _) = hkcu
        .create_subkey(START_MENU_KEY)
        .map_err(|e| e.to_string())?;
    sm_key
        .set_value("", &"URIBridge")
        .map_err(|e| e.to_string())?;

    let (cap_key, _) = sm_key
        .create_subkey("Capabilities")
        .map_err(|e| e.to_string())?;
    cap_key
        .set_value("ApplicationName", &"URIBridge")
        .map_err(|e| e.to_string())?;
    cap_key
        .set_value("ApplicationDescription", &"Lightweight URL router")
        .map_err(|e| e.to_string())?;

    let (assoc_key, _) = cap_key
        .create_subkey("URLAssociations")
        .map_err(|e| e.to_string())?;
    assoc_key
        .set_value("http", &PROG_ID)
        .map_err(|e| e.to_string())?;
    assoc_key
        .set_value("https", &PROG_ID)
        .map_err(|e| e.to_string())?;

    let (sm_cmd_key, _) = sm_key
        .create_subkey(r"shell\open\command")
        .map_err(|e| e.to_string())?;
    sm_cmd_key
        .set_value("", &open_cmd)
        .map_err(|e| e.to_string())?;

    // 2. RegisteredApplications
    let (reg_apps, _) = hkcu
        .create_subkey(REGISTERED_APPS_KEY)
        .map_err(|e| e.to_string())?;
    reg_apps
        .set_value(
            "URIBridge",
            &format!(r"{START_MENU_KEY}\Capabilities"),
        )
        .map_err(|e| e.to_string())?;

    // 3. Classes\URIBridgeURL ProgID
    let (prog_key, _) = hkcu
        .create_subkey(CLASSES_PROG_ID_KEY)
        .map_err(|e| e.to_string())?;
    prog_key
        .set_value("", &"URIBridge URL")
        .map_err(|e| e.to_string())?;
    prog_key
        .set_value("URL Protocol", &"")
        .map_err(|e| e.to_string())?;

    let (icon_key, _) = prog_key
        .create_subkey("DefaultIcon")
        .map_err(|e| e.to_string())?;
    icon_key
        .set_value("", &icon_val)
        .map_err(|e| e.to_string())?;

    let (prog_cmd_key, _) = prog_key
        .create_subkey(r"shell\open\command")
        .map_err(|e| e.to_string())?;
    prog_cmd_key
        .set_value("", &open_cmd)
        .map_err(|e| e.to_string())?;

    notify_shell_assoc_changed();

    if open_settings {
        let _ = shell_execute_open("ms-settings:defaultapps", false);
    }

    Ok(handler)
}

pub fn unregister_handler() -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    let _ = hkcu.delete_subkey_all(START_MENU_KEY);
    let _ = hkcu.delete_subkey_all(CLASSES_PROG_ID_KEY);
    if let Ok(reg_apps) = hkcu.open_subkey_with_flags(
        REGISTERED_APPS_KEY,
        winreg::enums::KEY_SET_VALUE,
    ) {
        let _ = reg_apps.delete_value("URIBridge");
    }

    notify_shell_assoc_changed();
    Ok(())
}

pub fn registration_status() -> RegistrationStatus {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    let has_reg_app = hkcu
        .open_subkey_with_flags(REGISTERED_APPS_KEY, KEY_READ)
        .and_then(|k| k.get_value::<String, _>("URIBridge"))
        .is_ok();
    let has_start_menu = hkcu.open_subkey_with_flags(START_MENU_KEY, KEY_READ).is_ok();
    let has_prog_id = hkcu
        .open_subkey_with_flags(CLASSES_PROG_ID_KEY, KEY_READ)
        .is_ok();

    let http_prog_id = hkcu
        .open_subkey_with_flags(
            r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\http\UserChoice",
            KEY_READ,
        )
        .and_then(|k| k.get_value::<String, _>("ProgId"))
        .ok();

    let https_prog_id = hkcu
        .open_subkey_with_flags(
            r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice",
            KEY_READ,
        )
        .and_then(|k| k.get_value::<String, _>("ProgId"))
        .ok();

    RegistrationStatus {
        handler_path: handler_exe_path(),
        registered: has_reg_app && has_start_menu && has_prog_id,
        http_prog_id,
        https_prog_id,
    }
}

fn notify_shell_assoc_changed() {
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, ptr::null(), ptr::null());
    }
}

/// Best-effort detection of the foreground window's process name for `sourceApp` matching.
pub fn detect_foreground_source_app() -> Option<String> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == std::process::id() {
            return None;
        }

        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }

        let mut buf = vec![0u16; MAX_PATH as usize * 4];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size);
        CloseHandle(handle);

        if ok == 0 || size == 0 {
            return None;
        }

        let path_str = String::from_utf16_lossy(&buf[..size as usize]);
        let stem = Path::new(&path_str)
            .file_stem()
            .and_then(|s| s.to_str())?
            .to_string();

        let lower = stem.to_ascii_lowercase();
        if lower == "uribridge" || lower == "uribridge-handler" {
            return None;
        }

        let mapped = match lower.as_str() {
            "msedge" => "Edge",
            "chrome" => "Chrome",
            "firefox" => "Firefox",
            "brave" => "Brave",
            "vivaldi" => "Vivaldi",
            "opera" => "Opera",
            "zen" => "Zen",
            "slack" => "Slack",
            "obsidian" => "Obsidian",
            "zotero" => "Zotero",
            "code" => "VS Code",
            "zoom" => "Zoom",
            "notion" => "Notion",
            "linear" => "Linear",
            _ => return Some(stem),
        };
        Some(mapped.to_string())
    }
}
