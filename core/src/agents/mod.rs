//! Where each agent keeps its conversations and how to read them. One file per format; to support another agent, add it there and list it in `ALL`.
//!
//! Folders and formats were checked against the sources of CC Switch and Magpie, both MIT licensed.
mod antigravity;
mod claude;
mod cline;
mod codebuddy_editor;
mod codex;
mod copied;
mod copilot;
mod cursor;
mod deepseek;
mod doubao;
mod droid;
mod gemini;
mod grok;
mod kimi;
mod minimax;
mod opencode;
mod pi;
mod workbuddy;
mod zcode;

use crate::system::{changed, find, is_dir, make_private_folder, real, seconds, slashed, write_private, Computer};
use crate::text::{json, read, Json, Lines};
use crate::Result;
use regex::Regex;
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::Duration;

/// Conversations older than this are not copied out of an agent's own store.
const RECENT: f64 = 21.0 * 86400.0;
const PROXIES: [&str; 8] = ["http_proxy", "HTTP_PROXY", "https_proxy", "HTTPS_PROXY", "all_proxy", "ALL_PROXY", "no_proxy", "NO_PROXY"];
const KEYS: [&str; 6] = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_BASE_URL", "CLAUDE_CODE_OAUTH_TOKEN", "OPENAI_API_KEY", "OPENAI_BASE_URL"];

pub static ALL: [&dyn Agent; 24] = [
    &claude::CLAUDE,
    &codex::Codex,
    &cursor::Cursor,
    &opencode::OpenCode,
    &antigravity::Antigravity,
    &kimi::Kimi,
    &deepseek::DeepSeek,
    &droid::Droid,
    &pi::PI,
    &copilot::Copilot,
    &gemini::Gemini,
    &workbuddy::WORKBUDDY,
    &workbuddy::CODEBUDDY,
    &codebuddy_editor::CodeBuddyEditor,
    &zcode::ZCode,
    &claude::QODER,
    &claude::QODER_CN,
    &claude::IFLOW,
    &grok::Grok,
    &cline::Cline,
    &minimax::MiniMax,
    &pi::OH_MY_PI,
    &pi::STEP_CODE,
    &doubao::Doubao,
];
pub fn by_key(key: &str) -> Option<&'static dyn Agent> {
    ALL.into_iter().find(|agent| agent.about().key == key)
}

/// A folder conversations may be kept in: named by a variable the user has set, or a usual one.
pub enum Place {
    Set(&'static str, &'static str),
    Home(&'static str),
    Apps(&'static str),
}

pub struct About {
    pub key: &'static str,
    pub name: &'static str,
    pub places: &'static [Place],
    /// Variables that matter beyond those in `places`.
    pub variables: &'static [&'static str],
    pub patterns: &'static [&'static str],
    /// Finds the name of a conversation in the path of its file.
    pub identifier: LazyLock<Regex>,
    /// The command that opens a conversation again.
    pub resume: Option<&'static str>,
}
const fn named(pattern: fn() -> Regex) -> LazyLock<Regex> {
    LazyLock::new(pattern)
}
fn by_file() -> Regex {
    Regex::new(r"([^/]+)\.jsonl$").unwrap()
}
fn by_long_number() -> Regex {
    Regex::new(r"([0-9a-f]{8}-[0-9a-f-]{27})\.jsonl$").unwrap()
}

/// Something an agent's file tells: words, or only the folder they were said in.
#[derive(Default)]
pub struct Said {
    pub role: String,
    pub text: String,
    pub at: String,
    pub folder: String,
}
fn said(role: &str, text: impl Into<String>, at: impl Into<String>) -> Said {
    Said { role: role.to_string(), text: text.into(), at: at.into(), folder: String::new() }
}
fn within(folder: impl Into<String>) -> Said {
    Said { folder: folder.into(), ..Said::default() }
}

/// What a conversation is called in its own app, and the app it was opened in.
#[derive(Default, Debug, PartialEq)]
pub struct Title {
    pub title: String,
    pub app: String,
}
fn titled(title: &str) -> Result<Title> {
    Ok(Title { title: title.to_string(), app: String::new() })
}

pub trait Agent: Sync {
    fn about(&self) -> &About;
    fn homes(&self, all: &Agents) -> Vec<String> {
        all.places(self.about().places)
    }
    fn wanted(&self, _path: &str) -> bool {
        true
    }
    /// `entries` are the lines from where reading stopped the last time.
    fn said(&self, all: &Agents, path: &str, entries: Lines) -> Result<Vec<Said>>;
    fn title(&self, _all: &Agents, _path: &str) -> Result<Title> {
        Ok(Title::default())
    }
    fn copied(&self) -> Option<&dyn Copied> {
        None
    }
    /// A folder below Later's own where the files are, for what is fetched there first.
    fn kept_at(&self) -> Option<String> {
        self.copied().map(|_| format!("copies/{}", self.about().key))
    }
}

/// Kept in a database or packed, so the recent ones are copied out as plain lines, which an agent given a handoff can read too.
pub trait Copied {
    /// Where the conversations are; none means that there are none.
    fn sources(&self, all: &Agents) -> Vec<String>;
    fn recent(&self, all: &Agents) -> Result<HashMap<String, Recent>>;
    fn copy(&self, all: &Agents, one: &Recent) -> Result<Vec<Value>>;
}
pub struct Recent {
    pub changed: f64,
    pub source: String,
    pub table: &'static str,
    pub identifier: String,
}

fn text_of(content: &Value) -> String {
    if let Some(text) = content.as_str() {
        return text.to_string();
    }
    let blocks = content.as_array().map(Vec::as_slice).unwrap_or_default();
    let words = blocks.iter().filter(|block| matches!(block.text("type"), "text" | "input_text" | "output_text")).map(|block| block.text("text"));
    words.collect::<Vec<_>>().join("\n")
}
/// Some agents put what they know about the project around the words.
fn asked(text: &str) -> Option<String> {
    let found: Vec<_> = crate::pattern!(r"(?s)<user_query>\s*(.*?)\s*</user_query>").captures_iter(text).map(|found| found[1].to_string()).collect();
    (!found.is_empty()).then(|| found.join("\n"))
}
fn typed(text: &str) -> String {
    asked(text).unwrap_or_else(|| crate::pattern!(r"(?m)^@[\w-]+:\S*$").replace_all(text, "").into_owned())
}
fn is_spoken(role: &str) -> bool {
    matches!(role, "user" | "assistant")
}

pub fn database(path: &str) -> Result<Connection> {
    // A WAL database whose owner has quit cannot be opened with mode=ro alone.
    let mode = if Path::new(&format!("{path}-wal")).exists() { "mode=ro" } else { "mode=ro&immutable=1" };
    let place = path.replace('%', "%25").replace('?', "%3f").replace('#', "%23");
    let database = Connection::open_with_flags(format!("file:{place}?{mode}"), OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI)?;
    database.busy_timeout(Duration::from_secs(5))?;
    Ok(database)
}

/// The agents of one computer, and where on it they are looked for.
pub struct Agents {
    pub computer: Computer,
    /// Folders the user has picked, for agents that keep things elsewhere.
    pub chosen: Mutex<HashMap<String, Vec<String>>>,
    roots: Mutex<HashMap<&'static str, Arc<Vec<String>>>>,
    shell: Mutex<Option<Arc<HashMap<String, String>>>>,
    keys: OnceLock<HashMap<String, String>>,
}
impl Agents {
    pub fn new(computer: Computer, chosen: HashMap<String, Vec<String>>) -> Agents {
        Agents { computer, chosen: Mutex::new(chosen), roots: Mutex::default(), shell: Mutex::default(), keys: OnceLock::new() }
    }

    /// Neither an app nor a scheduled job sees what the shell sets, so a login shell is asked once a day. Of keys only the names are kept.
    pub fn shell(&self) -> Arc<HashMap<String, String>> {
        let mut known = self.shell.lock().unwrap();
        known.get_or_insert_with(|| Arc::new(self.ask_shell(false))).clone()
    }
    fn ask_shell(&self, again: bool) -> HashMap<String, String> {
        let path = format!("{}/shell.json", self.computer.root);
        let known = read(&path).unwrap_or_default();
        let kept = || known["set"].as_object().into_iter().flatten().filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_string()))).collect();
        if !again && seconds() - known.number("at") < 86400.0 {
            return kept();
        }
        let Ok(said) = self.computer.shell_said() else { return kept() };
        let places = ALL.iter().flat_map(|agent| agent.about().places).filter_map(|place| if let Place::Set(name, _) = place { Some(*name) } else { None });
        let names: Vec<_> = ["PATH"].into_iter().chain(PROXIES).chain(places).chain(ALL.iter().flat_map(|agent| agent.about().variables).copied()).collect();
        let mut found: HashMap<_, _> =
            said.iter().filter(|(name, _)| names.contains(&name.as_str())).map(|(name, value)| (name.clone(), value.clone())).collect();
        let keys: Vec<_> = KEYS.into_iter().filter(|name| said.contains_key(*name)).collect();
        if !keys.is_empty() {
            found.insert("KEYS".into(), keys.join(" "));
        }
        let set: Map<_, _> = found.iter().map(|(name, value)| (name.clone(), json!(value))).collect();
        let _ = make_private_folder(&self.computer.root).and_then(|_| write_private(&path, &json(&json!({ "at": seconds(), "set": set }))));
        found
    }
    /// Asks the shell once more where things are; for when an agent's conversations are no longer where they were.
    pub fn look_again(&self) {
        let said = self.ask_shell(true);
        *self.shell.lock().unwrap() = Some(Arc::new(said));
        self.forget_roots();
    }
    pub fn forget_roots(&self) {
        self.roots.lock().unwrap().clear();
    }

    /// Only what a command needs to reach its model, as the user's own terminal has it. Keys are asked for when they are used and never stored.
    pub fn surroundings(&self) -> HashMap<String, String> {
        let known = self.shell();
        let mut found: HashMap<_, _> = known
            .iter()
            .filter(|(name, _)| PROXIES.contains(&name.as_str()) && !self.computer.variables.contains_key(*name))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        if let Some(names) = known.get("KEYS") {
            let said = self.keys.get_or_init(|| self.computer.shell_said().unwrap_or_default());
            found.extend(names.split_whitespace().filter_map(|name| Some((name.to_string(), said.get(name)?.clone()))));
        }
        found
    }

    fn setting(&self, name: &str) -> Option<String> {
        let value = self.computer.variables.get(name).filter(|value| !value.is_empty()).cloned().or_else(|| self.shell().get(name).cloned())?;
        (value.starts_with('~') || Path::new(&value).is_absolute()).then(|| self.computer.expanded(&slashed(&value)))
    }
    fn places(&self, places: &[Place]) -> Vec<String> {
        let found = places.iter().filter_map(|place| match place {
            Place::Set(name, below) => self.setting(name).map(|folder| folder + below),
            Place::Home(below) => Some(format!("{}/{below}", self.computer.home)),
            Place::Apps(below) => Some(format!("{}/{below}", self.computer.apps)),
        });
        found.collect()
    }

    /// Where an agent itself keeps things. A folder that has moved is read at its old and its new place; what the user picked comes first.
    pub fn homes(&self, agent: &dyn Agent) -> Arc<Vec<String>> {
        let key = agent.about().key;
        if let Some(known) = self.roots.lock().unwrap().get(key) {
            return known.clone();
        }
        let own = agent.homes(self);
        let chosen = self.chosen.lock().unwrap().get(key).cloned().unwrap_or_default().iter().map(|folder| self.computer.expanded(folder)).collect::<Vec<_>>();
        let others = self.computer.other_homes().into_iter().flat_map(|other| {
            let below = own.iter().filter_map(|folder| folder.strip_prefix(&self.computer.home).filter(|rest| rest.starts_with('/')));
            below.map(|rest| format!("{other}{rest}")).filter(|folder| is_dir(folder)).collect::<Vec<_>>()
        });
        let mut found: Vec<String> = vec![];
        for folder in chosen.into_iter().chain(own.iter().cloned()).chain(others.collect::<Vec<_>>()) {
            let folder = real(&folder);
            if !found.contains(&folder) {
                found.push(folder);
            }
        }
        let found = Arc::new(found);
        self.roots.lock().unwrap().insert(key, found.clone());
        found
    }
    /// Where an agent's conversations come from, for the user to see.
    pub fn places_of(&self, agent: &dyn Agent) -> Arc<Vec<String>> {
        if agent.about().places.is_empty() {
            self.roots(agent)
        } else {
            self.homes(agent)
        }
    }
    /// Where the files are that are read.
    pub fn roots(&self, agent: &dyn Agent) -> Arc<Vec<String>> {
        match agent.kept_at() {
            Some(folder) => Arc::new(vec![format!("{}/{folder}", self.computer.root)]),
            None => self.homes(agent),
        }
    }

    /// Every conversation of an agent by its name; of two copies the later one counts.
    pub fn files(&self, agent: &dyn Agent) -> HashMap<String, String> {
        let (about, mut found) = (agent.about(), HashMap::<String, (String, f64)>::new());
        for path in self.roots(agent).iter().flat_map(|root| about.patterns.iter().flat_map(|pattern| find(root, pattern))) {
            let Some(name) = about.identifier.captures(&path).map(|found| found[1].to_string()).filter(|_| agent.wanted(&path)) else { continue };
            let Ok(at) = changed(&path) else { continue };
            if found.get(&name).is_none_or(|(_, before)| at > *before) {
                found.insert(name, (path, at));
            }
        }
        found.into_iter().map(|(name, (path, _))| (name, path)).collect()
    }
    pub fn is_empty(&self, agent: &dyn Agent) -> bool {
        agent.copied().map_or_else(|| self.files(agent).is_empty(), |copied| copied.sources(self).is_empty())
    }
    pub fn is_kept_in(&self, agent: &dyn Agent, folder: &str) -> bool {
        let paths = agent.copied().map_or_else(|| self.files(agent).into_values().collect(), |copied| copied.sources(self));
        paths.iter().any(|path| path.starts_with(&format!("{folder}/")))
    }
    pub fn owner(&self, path: &str) -> Option<&'static dyn Agent> {
        ALL.into_iter().find(|agent| self.roots(*agent).iter().any(|root| path.strip_prefix(root.as_str()).is_some_and(|rest| rest.starts_with('/'))))
    }

    /// Brings copies up to date. `keep` names the conversations something still waits on.
    pub fn refresh(&self, agent: &dyn Agent, keep: &[String]) -> Result<()> {
        agent.copied().map_or(Ok(()), |copied| copied::refresh(self, agent, copied, keep))
    }
}
