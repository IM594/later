//! What the user has set, in `config.json`. Everything but the engine has a value of its own when nothing is set.
use crate::text::{json_indented, read, Json};
use crate::Result;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

pub struct Config(pub Value);

fn texts(value: &Value) -> Vec<String> {
    value.as_array().into_iter().flatten().filter_map(|text| Some(text.as_str()?.to_string())).collect()
}
impl Config {
    pub fn read(path: &str) -> Result<Config> {
        let mut all = json!({
            "engine": null, "projects": [], "other_project": "个人", "skip_folders": [], "skip_agents": [], "skip_openings": [], "quiet": [22, 9], "notices_per_day": 3,
        });
        let set = read(path)?;
        all.as_object_mut().unwrap().extend(set.as_object().cloned().unwrap_or_default());
        Ok(Config(all))
    }

    /// Without an engine nothing is read and nothing is sent; `none` means the user was asked and said no.
    pub fn engine(&self) -> &str {
        self.0.text("engine")
    }
    pub fn texts(&self, name: &str) -> Vec<String> {
        texts(&self.0[name])
    }
    pub fn folders(&self) -> HashMap<String, Vec<String>> {
        self.0["folders"].as_object().into_iter().flatten().map(|(key, folders)| (key.clone(), texts(folders))).collect()
    }
    /// The projects by a part of their folders' path.
    pub fn projects(&self) -> Vec<(String, String)> {
        let pairs = self.0["projects"].as_array().into_iter().flatten().map(texts);
        pairs.filter_map(|pair| Some((pair.first()?.clone(), pair.get(1)?.clone()))).collect()
    }
    pub fn project(&self, folder: &str) -> String {
        let named = self.projects().into_iter().find(|(part, _)| folder.contains(part.as_str())).map(|(_, name)| name);
        named.unwrap_or_else(|| self.0.text("other_project").to_string())
    }
    /// The hours between which nobody is disturbed.
    pub fn quiet(&self) -> (i64, i64) {
        (self.0["quiet"][0].as_i64().unwrap_or(22), self.0["quiet"][1].as_i64().unwrap_or(9))
    }
    pub fn notices_per_day(&self) -> i64 {
        self.0["notices_per_day"].as_i64().unwrap_or(3)
    }

    /// Whether a conversation in this folder may be looked at. A name skips every folder that has it in its path; a whole path skips that folder and what is in it.
    pub fn is_relevant(&self, folder: &str) -> bool {
        if folder.contains("/private/") || folder.contains("/var/folders") || folder.starts_with("/tmp") || folder.contains("Application Support/later") {
            return false;
        }
        let is_in = |part: &String| match std::path::Path::new(part).is_absolute() {
            true => format!("{folder}/").starts_with(&format!("{}/", part.trim_end_matches('/'))),
            false => folder.contains(part.as_str()),
        };
        !self.texts("skip_folders").iter().any(is_in)
    }
}

/// Changes what is set; nothing in place of a value takes it out.
pub fn save(path: &str, change: Map<String, Value>) -> Result<()> {
    let mut all = read(path)?.as_object().cloned().unwrap_or_default();
    all.extend(change);
    all.retain(|_, value| !value.is_null());
    write(path, &Value::Object(all))
}
/// Written beside its place first, so that nobody ever sees half of it.
pub fn write(path: &str, value: &Value) -> Result<()> {
    let beside = format!("{path}.tmp");
    std::fs::write(&beside, json_indented(value, 1))?;
    Ok(std::fs::rename(beside, path)?)
}
