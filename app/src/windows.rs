use crate::{commands, now, seconds};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Rect, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

const SMALL: (f64, f64) = (360.0, 456.0);

pub fn window(app: &AppHandle, name: &str) -> Option<WebviewWindow> {
    app.get_webview_window(name)
}
pub fn is_shown(app: &AppHandle, name: &str) -> bool {
    window(app, name).is_some_and(|window| window.is_visible().unwrap_or(false))
}

pub fn make(app: &AppHandle, name: &str) -> tauri::Result<WebviewWindow> {
    let page = WebviewWindowBuilder::new(app, name, WebviewUrl::App(format!("{name}.html").into()))
        .visible(false)
        .background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Disabled);
    let page = match name {
        "small" => page
            .title("Later")
            .inner_size(SMALL.0, SMALL.1)
            .resizable(false)
            .decorations(false)
            .transparent(true)
            .shadow(cfg!(target_os = "macos"))
            .always_on_top(true)
            .visible_on_all_workspaces(true)
            .skip_taskbar(true)
            .accept_first_mouse(true),
        "settings" => page.title("设置").inner_size(500.0, 620.0).resizable(false).maximizable(false).minimizable(false).center(),
        _ => {
            let page = page.title("Later").inner_size(780.0, 540.0).min_inner_size(640.0, 540.0).max_inner_size(900.0, 700.0).maximizable(false).center();
            #[cfg(target_os = "macos")]
            let page = page.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true).traffic_light_position(tauri::LogicalPosition::new(19.0, 26.0));
            page
        }
    };
    let made = page.build()?;
    let (handle, name) = (app.clone(), name.to_string());
    made.on_window_event(move |event| match event {
        WindowEvent::Focused(false) if name == "small" => hide(&handle, "small"),
        // Nothing has to be read again when it is opened the next time.
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            hide(&handle, &name)
        }
        _ => {}
    });
    Ok(made)
}

// A window is only seen once its page has drawn itself.
pub fn is_ready(app: &AppHandle, name: &str) {
    let is_wanted = {
        let mut now = now(app);
        now.ready.push(name.into());
        let count = now.wanted.len();
        now.wanted.retain(|other| other != name);
        now.wanted.len() < count
    };
    if is_wanted {
        show(app, name)
    }
}

pub fn show(app: &AppHandle, name: &str) {
    let (handle, name) = (app.clone(), name.to_string());
    let _ = app.run_on_main_thread(move || show_now(&handle, &name));
}
fn show_now(app: &AppHandle, name: &str) {
    if window(app, name).is_none() && make(app, name).is_err() {
        return;
    }
    {
        let mut now = now(app);
        if !now.ready.iter().any(|other| other == name) {
            if !now.wanted.iter().any(|other| other == name) {
                now.wanted.push(name.into())
            }
            return;
        }
    }
    let window = window(app, name).unwrap();
    if name == "small" {
        if !place(app, &window, None) && !cfg!(target_os = "linux") {
            return show_now(app, "main");
        }
    } else {
        hide(app, "small");
        #[cfg(target_os = "macos")]
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    }
    if !is_shown(app, name) {
        let _ = window.emit_to(name, "opened", ());
    }
    let _ = window.show();
    let _ = window.set_focus();
    // A window manager may only take note of the window after it has been asked to give it the keyboard.
    #[cfg(target_os = "linux")]
    std::thread::spawn(move || {
        for _ in 0..5 {
            std::thread::sleep(Duration::from_millis(60));
            if window.is_focused().unwrap_or(true) || !window.is_visible().unwrap_or(false) {
                return;
            }
            let _ = window.set_focus();
        }
    });
}

pub fn hide(app: &AppHandle, name: &str) {
    if !is_shown(app, name) {
        return;
    }
    let window = window(app, name).unwrap();
    if name == "small" {
        now(app).closed = Some(Instant::now())
    }
    let _ = window.hide();
    let _ = window.emit_to(name, "closed", ());
    // Leaving the Dock takes the keyboard away, also from a small window that has just been opened.
    #[cfg(target_os = "macos")]
    if !["main", "settings", "small"].iter().any(|name| is_shown(app, name)) {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    }
}

// Beside its icon. False when the icon cannot be seen, because a full menu bar leaves it out.
fn place(app: &AppHandle, window: &WebviewWindow, icon: Option<Rect>) -> bool {
    let Some(icon) = icon.or_else(|| app.tray_by_id("later").and_then(|tray| tray.rect().ok().flatten())) else { return false };
    let (at, size) = (icon.position.to_physical::<f64>(1.0), icon.size.to_physical::<f64>(1.0));
    let Some(screen) = window.available_monitors().ok().and_then(|all| {
        all.into_iter().find(|screen| {
            let (from, extent) = (screen.position().cast::<f64>(), screen.size().cast::<f64>());
            at.x >= from.x && at.x < from.x + extent.width && at.y >= from.y - 1.0 && at.y < from.y + extent.height
        })
    }) else {
        return false;
    };
    let (scale, from, extent) = (screen.scale_factor(), screen.position().cast::<f64>(), screen.size().cast::<f64>());
    let (width, height, gap) = (SMALL.0 * scale, SMALL.1 * scale, 4.0 * scale);
    let x = (at.x + size.width / 2.0 - width / 2.0).clamp(from.x + 2.0 * gap, from.x + extent.width - width - 2.0 * gap);
    let y = if at.y - from.y > extent.height / 2.0 { at.y - height - gap } else { at.y + size.height + gap };
    window.set_position(PhysicalPosition::new(x, y)).is_ok()
}

pub fn press_icon(app: &AppHandle, icon: Rect) {
    if is_shown(app, "main") || commands::is_unasked() {
        return show(app, "main");
    }
    if is_shown(app, "small") {
        return hide(app, "small");
    }
    if now(app).closed.is_some_and(|at| at.elapsed() < Duration::from_millis(300)) {
        return;
    }
    if let Some(window) = window(app, "small") {
        place(app, &window, Some(icon));
    }
    show(app, "small");
}
pub fn press_shortcut(app: &AppHandle) {
    if is_shown(app, "small") {
        return hide(app, "small");
    }
    if window(app, "main").is_some_and(|window| window.is_focused().unwrap_or(false)) {
        return hide(app, "main");
    }
    show_where_it_lives(app);
}
pub fn show_where_it_lives(app: &AppHandle) {
    show(app, if is_shown(app, "main") || commands::is_unasked() { "main" } else { "small" })
}

pub fn light(app: &AppHandle, is_on: bool) {
    let is_on = is_on && !is_shown(app, "small") && !is_shown(app, "main");
    if std::mem::replace(&mut now(app).is_lit, is_on) == is_on && seconds() - started() > 5.0 {
        return;
    }
    let Some(tray) = app.tray_by_id("later") else { return };
    #[cfg(target_os = "macos")]
    let _ = tray.set_icon_templated(Some(if is_on { tauri::include_image!("icons/mark-news.png") } else { tauri::include_image!("icons/mark.png") }));
    #[cfg(not(target_os = "macos"))]
    let _ = tray.set_icon(Some(if is_on { tauri::include_image!("icons/tray-news.png") } else { tauri::include_image!("icons/tray.png") }));
    let _ = tray.set_tooltip(Some(if is_on { "Later，有新的事" } else { "Later" }));
}
fn started() -> f64 {
    static AT: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *AT.get_or_init(seconds)
}
