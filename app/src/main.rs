#![cfg_attr(windows, windows_subsystem = "windows")]
// The windows, the icon, the clock and the way to the command. What an item means is decided in page/board.js, what is worth keeping in the command.
mod commands;
#[cfg(target_os = "macos")]
mod mac;
mod reminders;
mod windows;

use later_core::system::Computer;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut, ShortcutState};

pub const SHORTCUT: Shortcut = Shortcut { mods: Modifiers::ALT, key: Code::KeyL, id: 0 };

#[derive(Default)]
pub struct State(pub Mutex<Now>);
#[derive(Default)]
pub struct Now {
    // When the small window was last closed; the press that takes its focus away also reaches the icon.
    pub closed: Option<Instant>,
    pub ready: Vec<String>,
    pub wanted: Vec<String>,
    pub is_collecting: bool,
    pub is_first: bool,
    pub is_shortcut_taken: bool,
    pub is_lit: bool,
}
pub fn now(app: &AppHandle) -> std::sync::MutexGuard<'_, Now> {
    app.state::<State>().inner().0.lock().unwrap()
}

// Where the command keeps what it knows.
pub fn root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| Computer::this().root.into())
}
pub fn changed(name: &str) -> Option<SystemTime> {
    std::fs::metadata(root().join(name)).and_then(|about| about.modified()).ok()
}
pub fn age(name: &str) -> f64 {
    changed(name).and_then(|at| at.elapsed().ok()).map_or(f64::MAX, |age| age.as_secs_f64())
}
pub fn seconds() -> f64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs_f64()
}

// What the app itself remembers.
pub fn memory(name: &str) -> Value {
    std::fs::read(root().join("app.json")).ok().and_then(|text| serde_json::from_slice::<Value>(&text).ok()).map_or(Value::Null, |all| all[name].clone())
}
pub fn remember(name: &str, value: Value) {
    let path = root().join("app.json");
    let mut all = std::fs::read(&path).ok().and_then(|text| serde_json::from_slice::<Value>(&text).ok()).filter(Value::is_object).unwrap_or(json!({}));
    all[name] = value;
    let _ = std::fs::create_dir_all(root()).and_then(|_| std::fs::write(path, all.to_string()));
}

pub fn collect(app: &AppHandle, is_wanted: bool) {
    // Longer than the usual ten-minute external schedule, so Dagu or cron always goes first.
    if !is_wanted && age("failures.json") < 900.0 {
        return;
    }
    {
        let mut now = now(app);
        if now.is_collecting {
            return;
        }
        now.is_collecting = true;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = app.emit("collecting", true);
        commands::run(&["collect"], "", true);
        {
            let mut now = now(&app);
            now.is_collecting = false;
            now.is_first = false;
        }
        let _ = app.emit("collecting", false);
    });
}

fn keep_watch(app: AppHandle) {
    let (mut seen, mut last) = (None, Instant::now());
    loop {
        let at = changed("items.json");
        if at != seen {
            seen = at;
            if let Some(store) = std::fs::read(root().join("items.json")).ok().and_then(|text| serde_json::from_slice::<Value>(&text).ok()) {
                reminders::look(&app, &store)
            }
            let _ = app.emit("changed", ());
        }
        if last.elapsed() > Duration::from_secs(60) {
            last = Instant::now();
            let _ = app.emit("tick", ());
            collect(&app, false);
            reminders::announce(&app);
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

fn make_icon(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::new(app)?;
    if !cfg!(target_os = "macos") {
        menu.append_items(&[&MenuItem::with_id(app, "open", "打开 Later", true, None::<&str>)?, &PredefinedMenuItem::separator(app)?])?
    }
    let login = CheckMenuItem::with_id(app, "login", "登录时打开", true, commands::at_login(app), None::<&str>)?;
    menu.append_items(&[
        &login,
        &MenuItem::with_id(app, "settings", "设置…", true, None::<&str>)?,
        &PredefinedMenuItem::separator(app)?,
        &MenuItem::with_id(app, "quit", "退出 Later", true, None::<&str>)?,
    ])?;
    TrayIconBuilder::with_id("later")
        .tooltip("Later")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "open" => windows::show_where_it_lives(app),
            "login" => {
                let _ = commands::log_in(app, !commands::at_login(app));
                let _ = login.set_checked(commands::at_login(app));
            }
            "settings" => windows::show(app, "settings"),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state, rect, .. } = event {
                if button_state == if cfg!(target_os = "macos") { MouseButtonState::Down } else { MouseButtonState::Up } {
                    windows::press_icon(tray.app_handle(), rect)
                }
            }
        })
        .build(app)?;
    windows::light(app, false);
    Ok(())
}

#[cfg(target_os = "macos")]
fn make_menu(app: &AppHandle) -> tauri::Result<()> {
    use tauri::menu::Submenu;
    let first = Submenu::with_items(
        app,
        "Later",
        true,
        &[
            &MenuItem::with_id(app, "settings", "设置…", true, Some("Cmd+,"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, Some("退出 Later"))?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        "编辑",
        true,
        &[
            &PredefinedMenuItem::undo(app, Some("撤销"))?,
            &PredefinedMenuItem::cut(app, Some("剪切"))?,
            &PredefinedMenuItem::copy(app, Some("拷贝"))?,
            &PredefinedMenuItem::paste(app, Some("粘贴"))?,
            &PredefinedMenuItem::select_all(app, Some("全选"))?,
        ],
    )?;
    let window = Submenu::with_items(app, "窗口", true, &[&PredefinedMenuItem::close_window(app, Some("关闭窗口"))?])?;
    app.set_menu(Menu::with_items(app, &[&first, &edit, &window])?)?;
    app.on_menu_event(|app, event| {
        if event.id.as_ref() == "settings" {
            windows::show(app, "settings")
        }
    });
    Ok(())
}

fn main() {
    let builder = tauri::Builder::default()
        .manage(State::default())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    if event.state == ShortcutState::Pressed {
                        windows::press_shortcut(app)
                    }
                })
                .build(),
        );
    #[cfg(not(target_os = "macos"))]
    let builder = builder
        .plugin(tauri_plugin_single_instance::init(|app, _, _| windows::show_where_it_lives(app)))
        .plugin(tauri_plugin_autostart::init(Default::default(), Some(vec!["--at-login"])));
    builder
        .invoke_handler(tauri::generate_handler![
            commands::about,
            commands::command,
            commands::store,
            commands::health,
            commands::copy,
            commands::light,
            commands::ready,
            commands::collect,
            commands::chosen,
            commands::pick_folders,
            commands::open_path,
            commands::open_url,
            commands::open_notifications,
            commands::show_data,
            commands::system,
            commands::set_shortcut,
            commands::set_login,
            commands::show_small,
            commands::close_small,
            commands::show_main,
            commands::close_main,
            commands::show_settings,
            commands::close_settings
        ])
        .setup(|app| {
            let app = app.handle().clone();
            #[cfg(target_os = "macos")]
            {
                app.set_activation_policy(tauri::ActivationPolicy::Accessory)?;
                make_menu(&app)?;
                mac::watch_fingers(&app);
            }
            let is_at_login = std::env::args().any(|word| word == "--at-login");
            #[cfg(target_os = "macos")]
            let is_at_login = is_at_login || mac::is_at_login();
            make_icon(&app)?;
            if memory("shortcut") == Value::Bool(true) {
                commands::hold_shortcut(&app, true);
            }
            // One question at a time: about reminders only once the first one has been answered.
            let is_unasked = commands::is_unasked();
            if !is_unasked {
                reminders::ask(&app)
            }
            windows::make(&app, "small")?;
            if is_unasked {
                windows::show(&app, "main")
            } else if !is_at_login {
                windows::show(&app, "small")
            }
            std::thread::spawn(move || {
                // The command an earlier version has laid down for agents may not lead here any more.
                commands::run(&["link", "keep"], "", true);
                keep_watch(app)
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("later: the app could not start")
        .run(|_app, event| match event {
            tauri::RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
            tauri::RunEvent::Exit => {
                let _ = std::fs::remove_file(root().join("banners.pid"));
            }
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen { .. } => windows::show_where_it_lives(_app),
            _ => {}
        });
}
