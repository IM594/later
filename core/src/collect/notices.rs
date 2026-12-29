use crate::dates::{live, today};
use crate::items::{entries, is_open};
use crate::later::Later;
use crate::link::Package;
use crate::system::{changed, run, seconds, which, IS_MAC, IS_WINDOWS};
use crate::text::{clock, first, Json};
use crate::Result;
use chrono::Timelike;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::process::Command;
use std::time::Duration;

/// Whether the user is in the middle of a conversation.
fn is_talking(later: &Later, files: &BTreeMap<String, String>) -> Result<bool> {
    let limit = clock((seconds() - 300.0) * 1000.0);
    for path in files.values().filter(|path| changed(path).is_ok_and(|at| seconds() - at < 600.0)) {
        if later.read(path)?.messages.iter().rev().take(12).any(|message| message.role == "user" && first(&message.at, 19) > first(&limit, 19)) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Tells the user what is waiting, all at once, a few times a day at most and never at night.
pub fn deliver(later: &Later, data: &mut Value, files: &BTreeMap<String, String>) -> Result<()> {
    let is_over = |notice: &Value| entries(data, "items").any(|item| !is_open(item) && item["ask"] == notice["body"]);
    let waiting: Vec<_> = entries(data, "notices").filter(|notice| !is_over(notice) && later.config.notices_per_day() != 0).cloned().collect();
    data["notices"] = waiting.clone().into();
    let Some(next) = waiting.first() else { return Ok(()) };
    let (hour, (night, morning)) = (chrono::Local::now().hour() as i64, later.config.quiet());
    let count = if data["sent"].text("day") == today() { data["sent"]["count"].as_i64().unwrap_or(0) } else { 0 };
    let held = seconds() - waiting.iter().map(|notice| notice.number("since")).fold(f64::MAX, f64::min);
    if hour >= night || hour < morning || count >= later.config.notices_per_day() || held < 7200.0 && is_talking(later, files)? {
        return Ok(());
    }
    let item = entries(data, "items")
        .find(|item| is_open(item) && [&item["ask"], &item["next"]].contains(&&next["body"]))
        .map_or(Value::Null, |item| item["id"].clone());
    let titles: Vec<_> = waiting.iter().map(|notice| notice.text("title")).collect();
    if let [title] = titles[..] {
        notify(later, data, title, next.text("body"), item)?;
    } else {
        notify(later, data, &format!("{} 件事到时候了", titles.len()), &titles.join("\n"), item)?;
    }
    data["notices"] = json!([]);
    data["sent"] = json!({ "day": today(), "count": count + 1 });
    later.log(json!({ "kind": "notified", "titles": titles }));
    Ok(())
}

fn is_running(process: &str) -> bool {
    let Ok(process) = process.trim().parse() else { return false };
    #[cfg(unix)]
    return unsafe { libc::kill(process, 0) } == 0;
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
        use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process);
        let mut code = 0;
        let is_running = !handle.is_null() && GetExitCodeProcess(handle, &mut code) != 0 && code == STILL_ACTIVE as u32;
        CloseHandle(handle);
        is_running
    }
}
/// A notification while the app is not there to show one; none where nothing can.
fn banner(title: &str, text: &str) -> Option<Command> {
    if IS_WINDOWS {
        return None;
    }
    let mut command = if IS_MAC && which("terminal-notifier").is_some() {
        let mut command = Command::new("terminal-notifier");
        command.args(["-title", title, "-message", text, "-sound", "Glass", "-group", "later"]);
        if let Ok(package) = Package::this() {
            command.args(["-execute", &format!("/usr/bin/open '{}'", package.app().replace('\'', "'\"'\"'"))]);
        }
        return Some(command);
    } else if IS_MAC {
        let mut command = Command::new("/usr/bin/osascript");
        command.args(["-e", "on run a", "-e", "display notification (item 2 of a) with title (item 1 of a)", "-e", "end run"]);
        command
    } else {
        let mut command = Command::new(which("notify-send")?);
        command.arg("--app-name=Later");
        command
    };
    command.args([title, text]);
    Some(command)
}
fn notify(later: &Later, data: &mut Value, title: &str, body: &str, item: Value) -> Result<()> {
    let body = live(body);
    let text = first(&body.replace('\n', "，"), 140).to_string();
    let is_shown_by_app = std::fs::read_to_string(later.path("banners.pid")).is_ok_and(|process| is_running(&process));
    let own = if is_shown_by_app { None } else { banner(title, &text) };
    if is_shown_by_app {
        data["banner"] = json!({ "id": item, "title": title, "body": text, "at": seconds() });
    }
    let mut also =
        later.config.texts("also_notify").into_iter().map(|part| later.agents.computer.expanded(&part).replace("{title}", title).replace("{body}", &body));
    let also = also.next().map(|name| {
        let mut command = Command::new(which(&name).unwrap_or(name));
        command.args(also);
        command
    });
    let is_own = own.is_some();
    let mut is_told = false;
    for mut command in own.into_iter().chain(also) {
        let done = run(&mut command, "", Duration::from_secs(60)).and_then(|done| {
            if done.status.success() {
                Ok(())
            } else {
                Err(format!("ended with {}", done.status).into())
            }
        });
        match done {
            Ok(()) => is_told = true,
            Err(error) => later.log_failure(&format!("notify: {error}")),
        }
    }
    if is_own && !is_told {
        Err("later: no notification was delivered".into())
    } else {
        Ok(())
    }
}
