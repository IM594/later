//! One user's Later: the agents on their computer, what they have set, and the items.
use crate::agents::{Agent, Agents, ALL};
use crate::config::{write, Config};
use crate::conversations::Conversations;
use crate::system::{make_private_folder, usual_places, Computer};
use crate::text::{first, json, read};
use crate::{dates, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct Later {
    pub agents: Agents,
    pub talks: Conversations,
    pub config: Config,
    /// When a collection has to be over, so that a scheduler never has to break it off; what is left waits for the next one.
    pub end: Mutex<Option<Instant>>,
    /// How the last question went: nothing before the first, otherwise what stood in its way, or an empty text.
    pub trouble: Mutex<Option<&'static str>>,
}

fn log(root: &str, entry: Value) {
    let mut line = json!({ "at": dates::now() });
    line.as_object_mut().unwrap().extend(entry.as_object().cloned().unwrap_or_default());
    if let Ok(mut file) = OpenOptions::new().append(true).create(true).open(format!("{root}/log.jsonl")) {
        let _ = file.write_all((json(&line) + "\n").as_bytes());
    }
}

impl Later {
    pub fn new(computer: Computer) -> Result<Later> {
        let (config, root) = (Config::read(&format!("{}/config.json", computer.root))?, computer.root.clone());
        let agents = Agents::new(computer, config.folders());
        let talks = Conversations::new(
            &format!("{root}/conversations.db"),
            Box::new(move |error| log(&root, json!({ "kind": "failure", "error": first(error, 300) }))),
        );
        Ok(Later { agents, talks, config, end: Mutex::default(), trouble: Mutex::default() })
    }
    pub fn left(&self) -> Duration {
        self.end.lock().unwrap().map_or(Duration::from_secs(3600), |end| end.saturating_duration_since(Instant::now()))
    }
    pub fn within(&self, limit: Duration) -> Duration {
        limit.min(self.left()).max(Duration::from_secs(1))
    }
    /// Neither an app nor a scheduled job has the folders in which the user's commands are.
    pub fn search_path(&self) -> String {
        let computer = &self.agents.computer;
        let own = computer.variables.get("PATH").cloned().unwrap_or("/usr/bin:/bin".into());
        let shell = self.agents.shell().get("PATH").cloned().unwrap_or_default();
        let all = usual_places(&computer.home, &computer.apps).into_iter().chain([own, shell]).filter(|part| !part.is_empty());
        all.collect::<Vec<_>>().join(if cfg!(windows) { ";" } else { ":" })
    }

    pub fn path(&self, name: &str) -> String {
        format!("{}/{name}", self.agents.computer.root)
    }
    pub fn log(&self, entry: Value) {
        log(&self.agents.computer.root, entry);
    }
    pub fn log_failure(&self, error: &str) {
        self.log(json!({ "kind": "failure", "error": first(error, 300) }));
    }

    pub fn items(&self) -> Result<Value> {
        let data = read(&self.path("items.json"))?;
        Ok(if data.is_null() { json!({ "items": [], "triggers": [], "rejected": [] }) } else { data })
    }
    /// Changes the items while nobody else can. When the change fails, nothing of it is kept.
    pub fn change<T>(&self, change: impl FnOnce(&mut Value) -> Result<T>) -> Result<T> {
        make_private_folder(&self.agents.computer.root)?;
        let lock = File::create(self.path("items.json.lock"))?;
        lock.lock()?;
        let mut data = self.items()?;
        let done = change(&mut data)?;
        write(&self.path("items.json"), &data)?;
        Ok(done)
    }
    pub fn save_settings(&self, change: Value) -> Result<()> {
        make_private_folder(&self.agents.computer.root)?;
        crate::config::save(&self.path("config.json"), change.as_object().cloned().unwrap_or_default())
    }

    /// The agents the user lets Later read.
    pub fn read_agents(&self) -> Vec<&'static dyn Agent> {
        let skipped = self.config.texts("skip_agents");
        ALL.into_iter().filter(|agent| !skipped.iter().any(|key| key == agent.about().key)).collect()
    }
    /// The file of every conversation by the agent's key and the conversation's name.
    pub fn files(&self, agents: &[&dyn Agent]) -> BTreeMap<String, String> {
        agents.iter().flat_map(|agent| self.agents.files(*agent).into_iter().map(|(name, path)| (format!("{}:{name}", agent.about().key), path))).collect()
    }
    pub fn read(&self, path: &str) -> Result<Arc<crate::conversations::Conversation>> {
        self.talks.read(&self.agents, path)
    }
}
