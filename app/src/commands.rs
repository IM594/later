use crate::{age, changed, memory, now, remember, root, windows, SHORTCUT};
use serde::Serialize;
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::SystemTime;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::GlobalShortcutExt;
use tauri_plugin_opener::OpenerExt;

// MARK: the command

fn python(app: &AppHandle) -> PathBuf {
    #[cfg(windows)]
    { let own = app.path().resource_dir().unwrap_or_default().join("python/python.exe"); if own.exists() { return own } return "python".into() }
    #[cfg(not(windows))]
    { let _ = app; "/usr/bin/python3".into() }
}
// The system blocks a downloaded script that is run by itself, so Python reads it.
pub fn run(app: &AppHandle, words: &[String], input: &str, is_quiet: bool) -> (i32, String) {
    let script = app.path().resource_dir().unwrap_or_default().join("later");
    let mut task = if is_quiet && cfg!(target_os = "macos") { let mut task = Command::new("/usr/sbin/taskpolicy"); task.args(["-c", "utility"]).arg(python(app)); task } else { Command::new(python(app)) };
    task.args(["-I", "-X", "utf8"]).arg(script).args(words).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut task, 0x0800_0000);
    let Ok(mut child) = task.spawn() else { return (-1, String::new()) };
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    child.wait_with_output().map_or((-1, String::new()), |done| (done.status.code().unwrap_or(-1), String::from_utf8_lossy(&done.stdout).into_owned()))
}
#[tauri::command]
pub async fn command(app: AppHandle, arguments: Vec<String>, input: String) -> (i32, String) {
    if !has_tools() { return (-1, String::new()) }
    tauri::async_runtime::spawn_blocking(move || run(&app, &arguments, &input, false)).await.unwrap_or((-1, String::new()))
}

// It runs on the Python that comes with Apple's developer tools; without them the system only offers to install them.
pub fn has_tools() -> bool {
    #[cfg(target_os = "macos")]
    {
        static FOUND: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        if FOUND.get().is_some() { return true }
        let place = Command::new("/usr/bin/xcode-select").arg("-p").stderr(Stdio::null()).output().map(|done| String::from_utf8_lossy(&done.stdout).trim().to_string()).unwrap_or_default();
        let is_there = !place.is_empty() && PathBuf::from(place).join("usr/bin/python3").exists();
        if is_there { let _ = FOUND.set(()); }
        is_there
    }
    #[cfg(not(target_os = "macos"))]
    true
}
#[tauri::command]
pub fn has_tools_now() -> bool { has_tools() }
#[tauri::command]
pub fn install_tools() { let _ = Command::new("/usr/bin/xcode-select").arg("--install").spawn(); }

pub fn is_unasked() -> bool { std::fs::read(root().join("config.json")).ok().and_then(|text| serde_json::from_slice::<Value>(&text).ok()).is_none_or(|config| config["engine"].is_null()) }
#[tauri::command]
pub fn chosen(app: AppHandle, engine: String) {
    crate::reminders::ask(&app);
    let is_first = !windows::is_shown(&app, "settings");
    if engine != "none" { now(&app).is_first = changed("cursors.json").is_none(); crate::collect(&app, true) }
    // From here on it lives under the bookmark.
    if is_first { windows::hide(&app, "main"); windows::show(&app, "small") }
}
#[tauri::command]
pub fn collect(app: AppHandle) { crate::collect(&app, true) }

// MARK: what the pages ask for

#[tauri::command]
pub fn about(app: AppHandle) -> Value { json!({ "system": std::env::consts::OS, "version": app.package_info().version.to_string(), "home": std::env::home_dir().unwrap_or_default().to_string_lossy().replace('\\', "/") }) }
#[derive(Serialize)]
pub struct Store { stamp: String, text: String }
#[tauri::command]
pub fn store(stamp: Option<String>) -> Option<Store> {
    let at = format!("{:?}", changed("items.json")?);
    if Some(&at) == stamp.as_ref() { return None }
    Some(Store { stamp: at, text: std::fs::read_to_string(root().join("items.json")).ok()? })
}
// Only when it was tried and went wrong; a computer that was asleep has missed nothing yet.
#[tauri::command]
pub fn health(app: AppHandle) -> Value {
    let is_failing = std::fs::read_to_string(root().join("failures.json")).is_ok_and(|text| text.trim() != "0");
    let since = changed("collected").and_then(|at| at.duration_since(SystemTime::UNIX_EPOCH).ok()).filter(|_| is_failing && age("collected") > 7200.0).map(|at| at.as_secs_f64());
    json!({ "silent_since": since, "is_first": now(&app).is_first })
}
#[tauri::command]
pub fn copy(app: AppHandle, text: String) -> Result<(), String> { app.clipboard().write_text(text).map_err(|error| error.to_string()) }
#[tauri::command]
pub fn light(app: AppHandle, on: bool) { windows::light(&app, on) }
#[tauri::command]
pub fn ready(window: WebviewWindow) { windows::is_ready(window.app_handle(), window.label()) }
#[tauri::command]
pub async fn pick_folders(app: AppHandle, title: String, many: bool) -> Vec<String> {
    let picker = app.dialog().file().set_title(title).set_directory(std::env::home_dir().unwrap_or_default());
    let found = if many { picker.blocking_pick_folders().unwrap_or_default() } else { picker.blocking_pick_folder().into_iter().collect() };
    found.into_iter().map(|folder| { let path = folder.to_string().replace('\\', "/"); if path.len() > 1 { path.trim_end_matches('/').to_string() } else { path } }).collect()
}
#[tauri::command]
pub fn open_path(app: AppHandle, path: String) { let _ = app.opener().open_path(path, None::<&str>); }
#[tauri::command]
pub fn open_url(app: AppHandle, url: String) { let _ = app.opener().open_url(url, None::<&str>); }
#[tauri::command]
pub fn open_notifications(app: AppHandle) { open_url(app.clone(), format!("x-apple.systempreferences:com.apple.Notifications-Settings.extension?id={}", app.config().identifier)) }
#[tauri::command]
pub fn show_data(app: AppHandle) { let _ = if cfg!(target_os = "macos") { app.opener().reveal_item_in_dir(root()) } else { app.opener().open_path(root().to_string_lossy(), None::<&str>) }; }

// MARK: what the system is told

#[tauri::command]
pub fn system(app: AppHandle) -> Value {
    json!({ "at_login": at_login(&app), "may_notify": crate::reminders::may_notify(), "shortcut": app.global_shortcut().is_registered(SHORTCUT), "is_taken": now(&app).is_shortcut_taken, "has_shortcut": if std::env::var_os("WAYLAND_DISPLAY").is_some() { None } else { Some(true) } })
}
pub fn hold_shortcut(app: &AppHandle, is_on: bool) {
    let keys = app.global_shortcut();
    let is_held = if is_on { keys.register(SHORTCUT).is_ok() } else { let _ = keys.unregister(SHORTCUT); false };
    now(app).is_shortcut_taken = is_on && !is_held;
    remember("shortcut", Value::Bool(is_held));
}
#[tauri::command]
pub fn set_shortcut(app: AppHandle, is_on: bool) -> Value { hold_shortcut(&app, is_on); system(app) }
pub fn at_login(app: &AppHandle) -> bool {
    #[cfg(target_os = "macos")]
    { let _ = app; crate::mac::at_login() }
    #[cfg(not(target_os = "macos"))]
    { tauri_plugin_autostart::ManagerExt::autolaunch(app).is_enabled().unwrap_or(false) }
}
pub fn log_in(app: &AppHandle, is_on: bool) -> bool {
    #[cfg(target_os = "macos")]
    { let _ = app; crate::mac::log_in(is_on) }
    #[cfg(not(target_os = "macos"))]
    { let own = tauri_plugin_autostart::ManagerExt::autolaunch(app); if is_on { own.enable() } else { own.disable() }.is_ok() }
}
#[tauri::command]
pub fn set_login(app: AppHandle, is_on: bool) -> Value { log_in(&app, is_on); system(app) }

// MARK: windows

#[tauri::command]
pub fn show_small(app: AppHandle) { windows::show_where_it_lives(&app) }
#[tauri::command]
pub fn close_small(app: AppHandle) { windows::hide(&app, "small") }
#[tauri::command]
pub fn show_main(app: AppHandle) { windows::show(&app, "main") }
#[tauri::command]
pub fn close_main(app: AppHandle) { windows::hide(&app, "main") }
#[tauri::command]
pub fn show_settings(app: AppHandle) { windows::show(&app, if is_unasked() || !has_tools() { "main" } else { "settings" }) }
#[tauri::command]
pub fn close_settings(app: AppHandle) { windows::hide(&app, "settings") }

pub fn last_banner() -> f64 { memory("banner").as_f64().unwrap_or(0.0) }
