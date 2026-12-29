//! What differs between macOS, Linux and Windows. Everything else only speaks of paths with forward slashes.
use crate::Result;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const IS_MAC: bool = cfg!(target_os = "macos");
pub const IS_WINDOWS: bool = cfg!(windows);

pub fn slashed(path: &str) -> String {
    if IS_WINDOWS {
        path.replace('\\', "/")
    } else {
        path.to_string()
    }
}

/// The path without links in it, also where the end of it does not exist.
pub fn real(path: &str) -> String {
    let (mut there, mut rest) = (Path::new(path), Vec::new());
    loop {
        if let Ok(found) = std::path::absolute(there).and_then(|there| there.canonicalize()) {
            let mut found = slashed(&found.to_string_lossy());
            if IS_WINDOWS {
                found = found.strip_prefix("//?/UNC/").map(|share| format!("//{share}")).unwrap_or_else(|| found.trim_start_matches("//?/").to_string());
            }
            return rest.iter().rev().fold(found, |path, name| format!("{}/{name}", path.trim_end_matches('/')));
        }
        let (Some(name), Some(above)) = (there.file_name(), there.parent()) else { return slashed(path) };
        rest.push(name.to_string_lossy().into_owned());
        there = above;
    }
}
pub fn is_dir(path: &str) -> bool {
    Path::new(path).is_dir()
}
pub fn exists(path: &str) -> bool {
    Path::new(path).exists()
}
pub fn name_of(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or_default()
}
pub fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}
pub fn names_in(folder: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else { return vec![] };
    entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()
}

/// The files below a folder that fit a pattern: `*` stands for anything within a name, `**` for any folders.
pub fn find(root: &str, pattern: &str) -> Vec<String> {
    let (part, rest) = pattern.split_once('/').map_or((pattern, None), |(part, rest)| (part, Some(rest)));
    let go_on = |path: String| match rest {
        Some("") => {
            if is_dir(&path) {
                vec![path]
            } else {
                vec![]
            }
        }
        Some(rest) => find(&path, rest),
        None => vec![path],
    };
    if part == "**" {
        let below = names_in(root).into_iter().filter(|name| !name.starts_with('.')).map(|name| format!("{root}/{name}")).filter(|path| is_dir(path));
        return go_on(root.to_string()).into_iter().chain(below.flat_map(|path| find(&path, pattern))).collect();
    }
    if !part.contains('*') {
        let path = format!("{root}/{part}");
        return if exists(&path) { go_on(path) } else { vec![] };
    }
    let fits = |name: &String| fits(name, part) && (part.starts_with('.') || !name.starts_with('.'));
    names_in(root).into_iter().filter(fits).flat_map(|name| go_on(format!("{root}/{name}"))).collect()
}
fn fits(name: &str, pattern: &str) -> bool {
    let Some((head, tail)) = pattern.split_once('*') else { return name == pattern };
    let Some(rest) = name.strip_prefix(head) else { return false };
    rest.char_indices().map(|(at, _)| at).chain([rest.len()]).any(|at| fits(&rest[at..], tail))
}

pub fn seconds() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64()
}
/// When a file was last changed, in the very number that is kept of it.
pub fn changed(path: &str) -> Result<f64> {
    let since = std::fs::metadata(path)?.modified()?.duration_since(UNIX_EPOCH).unwrap_or_default();
    Ok(since.as_secs() as f64 + 1e-9 * since.subsec_nanos() as f64)
}
pub fn set_changed(path: &str, at: f64) -> Result<()> {
    Ok(OpenOptions::new().write(true).open(path)?.set_modified(UNIX_EPOCH + Duration::from_secs_f64(at))?)
}

/// A folder nobody else may look into.
pub fn make_private_folder(path: &str) -> Result<()> {
    let mut maker = std::fs::DirBuilder::new();
    maker.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut maker, 0o700);
    Ok(maker.create(path)?)
}
pub fn private_file(path: &str, is_emptied: bool) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(is_emptied);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    Ok(options.open(path)?)
}
/// Written beside its place first, so that nobody ever sees half of it.
pub fn write_private(path: &str, words: &str) -> Result<()> {
    let beside = format!("{path}.tmp");
    private_file(&beside, true)?.write_all(words.as_bytes())?;
    Ok(std::fs::rename(beside, path)?)
}

/// Runs a program to its end, or ends it when the time is up.
pub fn run(command: &mut Command, input: &str, limit: Duration) -> Result<Output> {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(command, 0x0800_0000);
    let mut child = command.stdin(if input.is_empty() { Stdio::null() } else { Stdio::piped() }).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let (until, stdin, input) = (Instant::now() + limit, child.stdin.take(), input.to_string());
    std::thread::spawn(move || stdin.map(|mut pipe| pipe.write_all(input.as_bytes())));
    let collect = |pipe: Option<Box<dyn Read + Send>>| {
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut said = Vec::new();
            let _ = pipe.map(|mut pipe| pipe.read_to_end(&mut said));
            let _ = tell.send(said);
        });
        told
    };
    let stdout = collect(child.stdout.take().map(|pipe| Box::new(pipe) as _));
    let stderr = collect(child.stderr.take().map(|pipe| Box::new(pipe) as _));
    let (Ok(stdout), Ok(stderr)) = (stdout.recv_timeout(limit), stderr.recv_timeout(until.saturating_duration_since(Instant::now()))) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err("later: no answer in time".into());
    };
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Output { status, stdout, stderr });
        }
        if Instant::now() > until {
            let _ = child.kill();
            let _ = child.wait();
            return Err("later: no answer in time".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub fn this_program() -> Result<String> {
    Ok(real(&std::env::current_exe()?.to_string_lossy()))
}
/// Starts this program once more, to go on after this one has ended.
pub fn go_on(words: &[&str]) -> Result<()> {
    leave_running(&this_program()?, words)
}
/// Starts a program that goes on after this one has ended.
fn leave_running(program: &str, words: &[&str]) -> Result<()> {
    let mut command = Command::new(program);
    command.args(words).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(unix)]
    unsafe {
        std::os::unix::process::CommandExt::pre_exec(&mut command, || {
            libc::setsid();
            Ok(())
        });
    }
    // Without a window, and in a group of its own.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0000_0208);
    command.spawn()?;
    Ok(())
}

/// Whose computer this is: where they and their apps keep things, and what the environment says.
pub struct Computer {
    pub home: String,
    pub apps: String,
    /// Where Later keeps what it knows.
    pub root: String,
    pub variables: HashMap<String, String>,
}
impl Computer {
    pub fn this() -> Computer {
        let home = std::env::home_dir().unwrap_or_default().to_string_lossy().into_owned();
        Computer::at(
            &slashed(home.trim_end_matches(['/', '\\'])),
            std::env::vars_os().filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?))).collect(),
        )
    }
    pub fn at(home: &str, variables: HashMap<String, String>) -> Computer {
        let set = |name: &str| variables.get(name).filter(|value| !value.is_empty()).map(|value| slashed(value));
        let (apps, root);
        if IS_MAC {
            apps = format!("{home}/Library/Application Support");
            root = format!("{apps}/later");
        } else if IS_WINDOWS {
            apps = set("APPDATA").unwrap_or(format!("{home}/AppData/Roaming"));
            root = format!("{apps}/Later");
        } else {
            apps = set("XDG_CONFIG_HOME").unwrap_or(format!("{home}/.config"));
            root = set("XDG_DATA_HOME").unwrap_or(format!("{home}/.local/share")) + "/later";
        }
        Computer { home: home.to_string(), apps, root, variables }
    }
    pub fn expanded(&self, path: &str) -> String {
        slashed(
            &path
                .strip_prefix('~')
                .filter(|rest| rest.is_empty() || rest.starts_with(['/', '\\']))
                .map_or(path.to_string(), |rest| format!("{}{rest}", self.home)),
        )
    }

    /// What the user's own shell sets. On Windows every program gets that anyway.
    pub fn shell_said(&self) -> Result<HashMap<String, String>> {
        if IS_WINDOWS {
            return Ok(self.variables.clone());
        }
        let shell = self.variables.get("SHELL").filter(|shell| !shell.is_empty()).map_or(if IS_MAC { "/bin/zsh" } else { "/bin/bash" }, |shell| shell);
        let said = run(Command::new(shell).args(["-ilc", "command env"]), "", Duration::from_secs(10))?;
        Ok(String::from_utf8_lossy(&said.stdout)
            .lines()
            .filter_map(|line| line.split_once('='))
            .filter(|(_, value)| !value.is_empty())
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect())
    }

    /// Agents that run inside Linux on Windows keep their conversations there. Only what is running already is looked into.
    pub fn other_homes(&self) -> Vec<String> {
        if !IS_WINDOWS {
            return vec![];
        }
        let Ok(said) = run(Command::new("wsl").args(["--list", "--running", "--quiet"]), "", Duration::from_secs(5)) else { return vec![] };
        let words = String::from_utf16_lossy(&said.stdout.as_chunks().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect::<Vec<_>>());
        let machines = words.split_whitespace().filter(|name| !name.starts_with("docker-")).map(|name| format!("//wsl.localhost/{name}"));
        machines
            .flat_map(|machine| [find(&machine, "home/*"), vec![format!("{machine}/root")]].concat())
            .filter(|home| std::fs::read_dir(home).is_ok())
            .collect()
    }
}

/// Where commands are looked for, besides what the environment says.
pub fn usual_places(home: &str, apps: &str) -> Vec<String> {
    if IS_WINDOWS {
        return vec![format!("{home}/.local/bin"), format!("{apps}/npm")];
    }
    let mut versions = find(home, ".nvm/versions/node/*/bin");
    versions.sort_by(|one, other| other.cmp(one));
    [vec![format!("{home}/.local/bin")], versions, vec!["/opt/homebrew/bin".into(), "/usr/local/bin".into()]].concat()
}
/// The full path of a command, if there is one.
pub fn which(name: &str) -> Option<String> {
    let endings: &[&str] = if IS_WINDOWS { &[".exe", ".cmd", ".bat"] } else { &[""] };
    let paths = std::env::var_os("PATH")?;
    let found =
        std::env::split_paths(&paths).flat_map(|folder| endings.iter().map(move |ending| folder.join(format!("{name}{ending}")))).find(|path| is_command(path));
    found.map(|path| path.to_string_lossy().into_owned())
}
fn is_command(path: &Path) -> bool {
    #[cfg(unix)]
    return path.is_file() && std::fs::metadata(path).is_ok_and(|about| std::os::unix::fs::PermissionsExt::mode(&about.permissions()) & 0o111 != 0);
    #[cfg(not(unix))]
    path.is_file()
}
/// How a program is started. What npm installs on Windows is a batch file, which would garble long texts; what it points to is run instead.
pub fn program(name: &str) -> Command {
    let path = which(name).unwrap_or(name.to_string());
    if path.to_lowercase().ends_with(".cmd") || path.to_lowercase().ends_with(".bat") {
        let words = std::fs::read(&path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default();
        let target = crate::pattern!(r#"%dp0%\\([^"%]+?\.(?:js|cjs|mjs|exe))""#)
            .captures_iter(&words)
            .last()
            .map(|found| Path::new(&path).with_file_name("").join(&found[1]));
        match target {
            Some(target) if target.extension().is_some_and(|ending| ending == "exe") => return Command::new(target),
            Some(target) => {
                let mut node = Command::new("node");
                node.arg(target);
                return node;
            }
            None => {}
        }
    }
    Command::new(path)
}

/// Whether a check the user or an agent has written down comes out well.
pub fn is_met(check: &str) -> Result<bool> {
    let mut command = Command::new(if IS_WINDOWS { "cmd" } else { "/bin/bash" });
    #[cfg(windows)]
    std::os::windows::process::CommandExt::raw_arg(command.arg("/c"), check);
    #[cfg(not(windows))]
    command.args(["-c", check]);
    Ok(run(&mut command, "", Duration::from_secs(40))?.status.success())
}

/// Items can come from conversation text, so only web pages, system settings, apps and plain documents may be opened.
pub fn openable(target: &str, computer: &Computer) -> Option<String> {
    let settings = if IS_MAC { "x-apple.systempreferences:" } else { "ms-settings:" };
    let is_setting = !cfg!(target_os = "linux") && target.strip_prefix(settings).is_some_and(|page| crate::pattern!(r"^[\w.?=-]+$").is_match(page));
    if is_setting || crate::pattern!(r"^https://\S+$").is_match(target) {
        return Some(target.to_string());
    }
    let path = real(&computer.expanded(target));
    let is_document = crate::pattern!(r"\.(md|txt|pdf|png|jpe?g|docx|pages)$").is_match(&path) && Path::new(&path).is_file();
    let is_among_apps = ["/Applications/".to_string(), "/System/Applications/".to_string(), format!("{}/Applications/", computer.home)]
        .iter()
        .any(|place| path.starts_with(place));
    (is_document || IS_MAC && is_among_apps && path.ends_with(".app") && is_dir(&path)).then_some(path)
}
pub fn open(target: &str) -> Result<()> {
    let mut command = Command::new(if IS_MAC {
        "/usr/bin/open"
    } else if IS_WINDOWS {
        "explorer"
    } else {
        "xdg-open"
    });
    let done = run(command.arg(if IS_WINDOWS && !target.contains(':') { target.replace('/', "\\") } else { target.to_string() }), "", Duration::from_secs(40))?;
    // Windows answers with 1 however it went.
    if done.status.success() || IS_WINDOWS {
        Ok(())
    } else {
        Err("later: this could not be opened".into())
    }
}

/// A folder seen in two places. Windows only lets administrators make links, so there it is a copy.
pub fn show_at(folder: &str, at: &str) -> Result<()> {
    #[cfg(unix)]
    std::os::unix::fs::symlink(folder, at)?;
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(at)?;
        for name in names_in(folder) {
            std::fs::copy(format!("{folder}/{name}"), format!("{at}/{name}"))?;
        }
        std::fs::write(format!("{at}/.later"), "")?;
    }
    Ok(())
}
pub fn is_shown_at(folder: &str, at: &str) -> bool {
    if !IS_WINDOWS {
        return exists(at) && real(at) == real(folder);
    }
    let words = |folder: &str| std::fs::read(format!("{folder}/SKILL.md")).ok();
    exists(&format!("{at}/.later")) && words(at) == words(folder)
}
pub fn is_link(path: &str) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|about| about.is_symlink())
}
pub fn take_away(at: &str) -> Result<()> {
    let done = if is_dir(at) && !is_link(at) { std::fs::remove_dir_all(at) } else { std::fs::remove_file(at) };
    Ok(done?)
}
