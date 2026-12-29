use super::copied::{self, head, line, read_from_copies};
use super::{by_file, named, About, Agent, Agents, Copied, Place, Recent, Said, Title};
use crate::system::{changed, exists, find, folder_of};
use crate::text::{lines, read, strip, Json, Lines};
use crate::{pattern, Result};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// A message is written again when it changes, and going back is one more line.
pub struct Gemini;
static ABOUT: About = About {
    key: "gemini",
    name: "Gemini CLI",
    places: &[Place::Set("GEMINI_CLI_HOME", "/.gemini"), Place::Home(".gemini")],
    variables: &[],
    patterns: &["*.jsonl"],
    identifier: named(by_file),
    resume: Some("gemini --resume {}"),
};

fn words(content: &Value) -> String {
    let parts = || content.as_array().into_iter().flatten().filter(|part| part.is_object()).map(|part| part.text("text"));
    content.as_str().map_or_else(|| parts().collect::<Vec<_>>().join("\n"), str::to_string)
}

impl Agent for Gemini {
    read_from_copies!();
}
impl Copied for Gemini {
    fn sources(&self, all: &Agents) -> Vec<String> {
        self.recent(all).unwrap_or_default().into_values().map(|one| one.source).collect()
    }

    fn recent(&self, all: &Agents) -> Result<HashMap<String, Recent>> {
        let mut paths: Vec<_> = all.homes(self).iter().flat_map(|root| find(root, "tmp/*/chats/*.json*")).collect();
        paths.sort();
        let mut found = HashMap::new();
        for source in paths {
            let head = if source.ends_with(".jsonl") { lines(&source)?.next().unwrap_or_default() } else { read(&source)? };
            let identifier = head.text("sessionId").to_string();
            if !identifier.is_empty() && head.text("kind") != "subagent" {
                found.insert(identifier.clone(), Recent { changed: changed(&source)?, source, table: "", identifier });
            }
        }
        Ok(found)
    }

    fn copy(&self, _all: &Agents, one: &Recent) -> Result<Vec<Value>> {
        let entries = if one.source.ends_with(".jsonl") { lines(&one.source)?.collect() } else { vec![read(&one.source)?] };
        let (mut about, mut spoken) = (Map::new(), Map::new());
        for e in entries {
            let fresh = if e["$set"].is_set() { &e["$set"] } else { &e };
            if let Some(back) = e.get("$rewindTo") {
                let from = back.as_str().and_then(|name| spoken.keys().position(|known| known == name)).unwrap_or(0);
                spoken = spoken.into_iter().take(from).collect();
            } else if let Some(name) = e["id"].as_str() {
                spoken.insert(name.to_string(), e.clone());
            } else {
                if e.get("$set").is_some() && fresh.get("messages").is_some() {
                    spoken.clear();
                }
                about.extend(fresh.as_object().cloned().unwrap_or_default());
                let messages = fresh["messages"].as_array().into_iter().flatten().filter(|message| message["id"].is_set());
                spoken.extend(messages.map(|message| (message.text("id").to_string(), message.clone())));
            }
        }
        let place = format!("{}/.project_root", folder_of(folder_of(&one.source)));
        let folder = if exists(&place) { std::fs::read_to_string(place)? } else { String::new() };
        let mut found = vec![head(strip(&folder), about.get("summary").and_then(Value::as_str).unwrap_or_default())];
        for message in spoken.values() {
            let text = words(&message["content"]);
            let role = match message.text("type") {
                "user" => "user",
                "gemini" => "assistant",
                _ => continue,
            };
            if !pattern!(r"^\s*<(session|hook)_context>").is_match(&text) {
                found.push(line(role, &text, message.text("timestamp")));
            }
        }
        Ok(found)
    }
}
