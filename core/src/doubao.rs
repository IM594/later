//! Doubao keeps its conversations in the cloud: they are fetched to be read, and those that questions to it leave behind are cleared away.
use crate::agents::by_key;
use crate::config::write;
use crate::engines::Trouble;
use crate::later::Later;
use crate::system::{changed, find, go_on, make_private_folder, names_in, private_file, program, run, seconds, set_changed, which};
use crate::text::{first, read, Json};
use crate::Result;
use serde_json::{json, Value};
use std::io::Write;
use std::process::Output;
use std::time::{Duration, Instant};

/// Stands at the beginning of every question.
pub const MARKER: &str = "later-run:";

fn call(words: &[&str], limit: Duration) -> Result<Output> {
    run(program("doubao").args(words), "", limit)
}
fn call_quickly(later: &Later, words: &[&str]) -> Result<Output> {
    call(words, later.within(Duration::from_secs(20)))
}
fn answer(done: Output) -> Result<Value> {
    let (said, error) = (String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
    let failed = || format!("later: doubao failed: {}", crate::text::last(if error.is_empty() { &said } else { &error }, 300));
    let mut answer: Value = serde_json::from_str(&said).map_err(|_| failed())?;
    if let Some(result) = answer["result"].as_str().map(serde_json::from_str) {
        answer["result"] = result.map_err(|_| failed())?;
    }
    Ok(answer)
}
fn sessions(later: &Later, more: &[&str]) -> Result<Vec<Value>> {
    let answer = answer(call_quickly(later, &[&["--list"], more, &["--json"]].concat())?)?;
    Ok(answer["result"]["sessions"].as_array().cloned().ok_or("later: doubao lists no conversations")?)
}
fn updated(session: &Value) -> Result<f64> {
    let text = session.text("updated_at");
    if let Ok(at) = chrono::DateTime::parse_from_rfc3339(text) {
        return Ok(at.timestamp_micros() as f64 / 1e6);
    }
    let at = text.parse::<chrono::NaiveDateTime>().map_err(|error| format!("later: doubao time {text}: {error}"))?;
    let at = at.and_local_timezone(chrono::Local).earliest().ok_or("later: doubao time cannot be")?;
    Ok(at.timestamp_micros() as f64 / 1e6)
}

/// The models of this account, each with how hard it usually thinks.
pub fn models(later: &Later) -> Result<Vec<(String, String)>> {
    let answer = answer(call_quickly(later, &["model", "list", "--json"])?).map_err(|error| Trouble::told_by(&error.to_string()))?;
    let models = answer["result"]["models"].as_array().ok_or("later: doubao lists no models")?;
    Ok(models.iter().map(|model| (format!("{}@{}", model.text("id"), model.text("default_effort")), model.text("name").to_string())).collect())
}

/// Asks one question. The conversation it leaves behind is deleted afterwards by a process of its own, as that takes seconds nobody has to wait for.
pub fn ask(later: &Later, model: &str, text: &str) -> Result<String> {
    let (folder, name) = (later.path("doubao-runs"), uuid::Uuid::new_v4().simple().to_string());
    std::fs::create_dir_all(&folder)?;
    std::fs::create_dir_all(later.path("empty"))?;
    std::fs::write(format!("{folder}/{name}"), "")?;
    let (model, effort) = model.split_once('@').ok_or_else(|| Trouble::new("model", model))?;
    let mut command = program("doubao");
    command.args(["-p", "-", "--model", model, "--effort", effort, "--permission-mode", "ask_always", "--json"]);
    command.current_dir(later.path("empty")).envs(later.agents.surroundings());
    let done = run(&mut command, &format!("{MARKER}{name}\n{text}"), later.within(Duration::from_secs(300)))?;
    let answer = answer(done).map_err(|error| Trouble::told_by(&error.to_string()))?;
    if answer["session_id"].is_set() {
        go_on(&["forget", answer.text("session_id"), &name])?;
    }
    if answer["is_error"].is_set() {
        let words = ["result", "errors", "error"].map(|name| &answer[name]).into_iter().filter(|said| said.is_set()).map(Value::to_string);
        return Err(Trouble::told_by(&words.collect::<Vec<_>>().join(" ")).into());
    }
    Ok(answer["result"].text("content").to_string())
}
pub fn forget(later: &Later, session: &str, name: &str) {
    let done = delete(later, session).and_then(|_| Ok(std::fs::remove_file(format!("{}/{name}", later.path("doubao-runs")))?));
    if let Err(error) = done {
        later.log_failure(&error.to_string());
    }
}
fn delete(later: &Later, session: &str) -> Result<()> {
    let done = call(&["delete", session, "--yes"], Duration::from_secs(60))?;
    if !done.status.success() {
        return Err(format!("later: doubao delete failed: {}", crate::text::last(&String::from_utf8_lossy(&done.stderr), 200)).into());
    }
    if session.is_empty() || !session.bytes().all(|sign| sign.is_ascii_digit()) {
        return Ok(());
    }
    for folder in find(&format!("{}/doubao_cli/agent_mode", later.agents.computer.apps), &format!("*/workspace/.sessions/{session}")) {
        std::fs::remove_dir_all(folder)?;
    }
    Ok(())
}
/// A run that dies before reporting its session is found again by the marker in its question.
fn sweep(later: &Later) -> Result<()> {
    let folder = later.path("doubao-runs");
    let left: Vec<_> = names_in(&folder).into_iter().filter(|name| changed(&format!("{folder}/{name}")).is_ok_and(|at| seconds() - at > 600.0)).collect();
    if left.is_empty() {
        return Ok(());
    }
    for session in sessions(later, &["--limit", "30"])? {
        let exported = call_quickly(later, &["--export", session.text("session_id")])?;
        let opening = first(&String::from_utf8_lossy(&exported.stdout), 400).to_string();
        if left.iter().any(|name| opening.contains(&format!("{MARKER}{name}"))) {
            delete(later, session.text("session_id"))?;
        }
    }
    left.iter().try_for_each(|name| Ok(std::fs::remove_file(format!("{folder}/{name}"))?))
}

/// Fetches the latest conversations, twice an hour at most.
pub fn keep_fetched(later: &Later) {
    let stamp = later.path("doubao.stamp");
    if changed(&stamp).is_ok_and(|at| seconds() - at <= 1800.0) {
        return;
    }
    let is_read = later.read_agents().iter().any(|agent| agent.about().key == "doubao");
    let done = if is_read { fetch(later, Duration::from_secs(40)) } else { Ok(true) };
    match done.and_then(|is_all| if is_all { Ok(std::fs::write(&stamp, "")?) } else { Ok(()) }) {
        Ok(()) => {}
        Err(error) => later.log_failure(&format!("doubao: {error}")),
    }
}
/// True when nothing is left to fetch.
pub fn fetch(later: &Later, limit: Duration) -> Result<bool> {
    if which("doubao").is_none() {
        return Ok(true);
    }
    let (until, folder) = (Instant::now() + limit, later.agents.roots(by_key("doubao").unwrap())[0].clone());
    make_private_folder(&folder)?;
    let current: Vec<_> = sessions(later, &["--limit", "20"])?
        .iter()
        .map(|session| Ok((format!("{}.json", session.text("session_id")), updated(session)?)))
        .collect::<Result<_>>()?;
    for (name, at) in &current {
        let path = format!("{folder}/{name}");
        if seconds() - at > 21.0 * 86400.0 || changed(&path).is_ok_and(|kept| kept == *at) {
            continue;
        }
        if Instant::now() > until {
            return Ok(false);
        }
        let exported = call_quickly(later, &["--export", name.trim_end_matches(".json")])?;
        if exported.status.success() {
            private_file(&path, true)?.write_all(&exported.stdout)?;
            set_changed(&path, *at)?;
        }
    }
    for name in names_in(&folder).into_iter().filter(|name| !current.iter().any(|(kept, _)| kept == name)) {
        std::fs::remove_file(format!("{folder}/{name}"))?;
    }
    Ok(true)
}

/// Clearing up comes last and only when there is time: nobody waits for it.
pub fn tidy(later: &Later) {
    let stamp = later.path("doubao-tidy.stamp");
    if later.left() < Duration::from_secs(150) || changed(&stamp).is_ok_and(|at| seconds() - at < 1800.0) {
        return;
    }
    let done = std::fs::write(&stamp, "").map_err(Into::into).and_then(|_| sweep(later)).and_then(|_| archive_scheduled(later));
    if let Err(error) = done {
        later.log_failure(&format!("doubao: {error}"));
    }
}
/// Archives what scheduled jobs of the user leave behind, where they have asked for it.
fn archive_scheduled(later: &Later) -> Result<()> {
    let (rule, path) = (&later.config.0["archive_doubao"], later.path("doubao-keep.json"));
    if !rule.is_set() {
        return Ok(());
    }
    let before = seconds() - rule.number("after_days") * 86400.0;
    let mut keep: Vec<String> = read(&path)?.as_array().into_iter().flatten().filter_map(|id| Some(id.as_str()?.to_string())).collect();
    let mut picked = vec![];
    for session in sessions(later, &["--all"])? {
        let id = session.text("session_id").to_string();
        if keep.contains(&id) || !session.text("cwd").contains(rule.text("folder")) || updated(&session)? > before {
            continue;
        }
        let turns: Value = serde_json::from_slice(&call_quickly(later, &["--export", &id])?.stdout)?;
        let is_one = turns.as_array().is_some_and(|turns| turns.len() == 1);
        if is_one && crate::text::strip(turns[0].text("query")).starts_with(rule.text("opening")) {
            picked.push(id)
        } else {
            keep.push(id)
        }
        if picked.len() == 4 {
            break;
        }
    }
    write(&path, &json!(keep))?;
    for id in picked {
        if later.left() < Duration::from_secs(90) {
            break;
        }
        archive(later, &id)?;
        later.log(json!({ "kind": "archived", "session": format!("doubao:{id}") }));
    }
    Ok(())
}

#[cfg(not(unix))]
pub fn archive(_later: &Later, _session: &str) -> Result<()> {
    Err("later: conversations can only be archived on macOS and Linux".into())
}
/// The command offers archiving only inside its interactive screen, so this types /archive there and checks every step.
#[cfg(unix)]
pub fn archive(later: &Later, session: &str) -> Result<()> {
    let mut screen = screen::Screen::open(later, session)?;
    let pause = |seconds: f64| std::thread::sleep(Duration::from_secs_f64(seconds));
    screen.wait(&["Ask Doubao to do anything"], 20)?;
    pause(1.5);
    screen.say(b"/archive")?;
    screen.wait(&["Archive the current session after confirmation"], 6)?;
    screen.say(b"\r")?;
    screen.wait(&["Archive session?", session], 8)?;
    screen.say(b"\x1b[B")?;
    screen.wait(&["❯ Archive session"], 4)?;
    screen.say(b"\r")?;
    screen.wait(&["Ask Doubao to do anything"], 12)?;
    pause(1.0);
    Ok(())
}

#[cfg(unix)]
mod screen {
    use super::*;
    use std::fs::File;
    use std::io::Read;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Stdio};

    /// A terminal nobody sees.
    pub struct Screen {
        child: Child,
        terminal: Option<File>,
    }
    impl Screen {
        pub fn open(later: &Later, session: &str) -> Result<Screen> {
            let (mut own, mut other) = (0, 0);
            let mut size = libc::winsize { ws_row: 40, ws_col: 120, ws_xpixel: 0, ws_ypixel: 0 };
            let made = unsafe { libc::openpty(&mut own, &mut other, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) };
            if made != 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            let (own, other) = unsafe { (OwnedFd::from_raw_fd(own), OwnedFd::from_raw_fd(other)) };
            std::fs::create_dir_all(later.path("empty"))?;
            let mut command = program("doubao");
            command.args(["--resume", session]).current_dir(later.path("empty")).env("TERM", "xterm-256color");
            command.stdin(Stdio::from(other.try_clone()?)).stdout(Stdio::from(other.try_clone()?)).stderr(Stdio::from(other));
            let own_number = own.as_raw_fd();
            unsafe {
                command.pre_exec(move || {
                    libc::close(own_number);
                    libc::setsid();
                    libc::ioctl(0, libc::TIOCSCTTY as _, 0);
                    Ok(())
                });
            }
            Ok(Screen { child: command.spawn()?, terminal: Some(own.into()) })
        }
        pub fn say(&mut self, keys: &[u8]) -> Result<()> {
            Ok(self.terminal.as_mut().unwrap().write_all(keys)?)
        }
        pub fn wait(&mut self, expected: &[&str], limit: u64) -> Result<()> {
            let (mut shown, until) = (vec![], Instant::now() + Duration::from_secs(limit));
            while Instant::now() < until {
                let mut look = libc::pollfd { fd: self.terminal.as_ref().unwrap().as_raw_fd(), events: libc::POLLIN, revents: 0 };
                if unsafe { libc::poll(&mut look, 1, 100) } < 1 {
                    continue;
                }
                let mut chunk = [0; 65536];
                let Ok(count) = self.terminal.as_mut().unwrap().read(&mut chunk) else { break };
                let chunk = &chunk[..count];
                if count == 0 {
                    break;
                }
                // Asked where the cursor is, a terminal answers.
                if chunk.windows(4).any(|signs| signs == b"\x1b[6n") {
                    self.say(b"\x1b[1;1R")?;
                }
                shown.extend_from_slice(chunk);
                let words = String::from_utf8_lossy(&shown);
                let text = crate::pattern!(r"\x1b\[[0-9;?>=]*[A-Za-z]|\x1b[\]P][^\x07\x1b]*(\x07|\x1b\\)|\x1b.").replace_all(&words, "");
                if expected.iter().all(|part| text.contains(part)) {
                    return Ok(());
                }
            }
            Err(format!("later: doubao archive stopped before {:?}", expected[0]).into())
        }
    }
    impl Drop for Screen {
        fn drop(&mut self) {
            unsafe { libc::kill(self.child.id() as i32, libc::SIGTERM) };
            // It cannot end while it still has something to show to somebody.
            self.terminal = None;
            for _ in 0..50 {
                if !matches!(self.child.try_wait(), Ok(None)) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
