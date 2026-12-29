// The collector decides what is worth a reminder; this shows it and carries the answer back.
use crate::{commands, remember, root, seconds};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};

pub struct Reminder {
    pub id: String,
    pub title: String,
    pub body: String,
    pub first: Option<String>,
}

pub fn look(app: &AppHandle, store: &Value) {
    let empty = vec![];
    let open: Vec<&Value> = store["items"].as_array().unwrap_or(&empty).iter().filter(|item| item["done"].is_null()).collect();
    #[cfg(target_os = "macos")]
    crate::mac::clear_all_but(open.iter().filter_map(|item| item["id"].as_str().map(String::from)).collect());
    let banner = &store["banner"];
    let at = banner["at"].as_f64().unwrap_or(0.0);
    if at <= commands::last_banner() {
        return;
    }
    remember("banner", json!(at));
    if seconds() - at > 600.0 {
        return;
    }
    let id = banner["id"].as_str().unwrap_or("");
    let first = open.iter().find(|item| !id.is_empty() && item["id"] == id).map(|item| {
        let choice = &item["buttons"][0];
        match choice["do"].as_str() {
            None => "做完了".into(),
            Some("reply") => "查看 prompt".into(),
            Some("copy") if choice["then"].is_null() => "查看 prompt".into(),
            _ => choice["label"].as_str().unwrap_or("做完了").to_string(),
        }
    });
    show(app, Reminder { id: id.into(), title: banner["title"].as_str().unwrap_or("Later").into(), body: banner["body"].as_str().unwrap_or("").into(), first });
}

// `first`, `later`, or anything else for a press on the reminder itself.
pub fn answered(app: &AppHandle, id: &str, action: &str) {
    let _ = app.emit_to("small", "answer", (if id.is_empty() { "later" } else { id }, action));
}

// The collector hands its reminders to this process only while the file names a living one.
pub fn announce(app: &AppHandle) {
    let _ = app;
    let file = root().join("banners.pid");
    let _ = if may_notify() == Some(true) { std::fs::write(file, std::process::id().to_string()) } else { std::fs::remove_file(file) };
}

#[cfg(target_os = "macos")]
pub use crate::mac::{ask, may_notify, show};

#[cfg(not(target_os = "macos"))]
pub fn may_notify() -> Option<bool> {
    Some(true)
}
#[cfg(not(target_os = "macos"))]
pub fn ask(app: &AppHandle) {
    announce(app)
}

#[cfg(target_os = "linux")]
fn show(app: &AppHandle, reminder: Reminder) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut note = notify_rust::Notification::new();
        note.appname("Later").summary(&reminder.title).body(&reminder.body).icon("Later").action("default", "打开");
        if let Some(first) = &reminder.first {
            note.action("first", first).action("later", "明天再说");
        }
        if let Ok(shown) = note.show() {
            shown.wait_for_action(|action| {
                if action != "__closed" {
                    answered(&app, &reminder.id, action)
                }
            })
        }
    });
}
#[cfg(windows)]
fn show(app: &AppHandle, reminder: Reminder) {
    use tauri_winrt_notification::Toast;
    let handle = app.clone();
    let mut toast = Toast::new(&app.config().identifier).title(&reminder.title).text1(&reminder.body);
    if let Some(first) = &reminder.first {
        toast = toast.add_button(first, "first").add_button("明天再说", "later");
    }
    let _ = toast
        .on_activated(move |action| {
            answered(&handle, &reminder.id, action.as_deref().unwrap_or("default"));
            Ok(())
        })
        .show();
}
