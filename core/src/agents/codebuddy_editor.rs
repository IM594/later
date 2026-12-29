use super::copied::{self, head, line, read_from_copies};
use super::{by_file, is_spoken, named, text_of, typed, About, Agent, Agents, Copied, Place, Recent, Said, Title};
use crate::system::{changed, find, folder_of, is_dir, name_of};
use crate::text::{first, read, Json, Lines};
use crate::{pattern, Result};
use serde_json::Value;
use std::collections::HashMap;

/// The editor keeps every message in a file of its own.
pub struct CodeBuddyEditor;
static ABOUT: About = About {
    key: "codebuddy-ide",
    name: "CodeBuddy 编辑器",
    places: &[Place::Apps("CodeBuddyExtension/Data")],
    variables: &[],
    patterns: &["*.jsonl"],
    identifier: named(by_file),
    resume: None,
};

impl Agent for CodeBuddyEditor {
    read_from_copies!();
}
impl Copied for CodeBuddyEditor {
    fn sources(&self, all: &Agents) -> Vec<String> {
        let found = all.homes(self).iter().flat_map(|root| find(root, "*/CodeBuddyIDE/*/history/*/*/index.json")).collect::<Vec<_>>();
        found.into_iter().filter(|path| is_dir(&format!("{}/messages", folder_of(path)))).collect()
    }

    fn recent(&self, all: &Agents) -> Result<HashMap<String, Recent>> {
        let one = |source: String| {
            let identifier = name_of(folder_of(&source)).to_string();
            Ok((identifier.clone(), Recent { changed: changed(&source)?, source, table: "", identifier }))
        };
        self.sources(all).into_iter().map(one).collect()
    }

    fn copy(&self, _all: &Agents, one: &Recent) -> Result<Vec<Value>> {
        let (folder, mut spoken, mut place) = (folder_of(&one.source), vec![], String::new());
        for entry in read(&one.source)?["messages"].as_array().into_iter().flatten() {
            let message = read(&format!("{folder}/messages/{}.json", entry.text("id")))?;
            let role = message.text("role");
            if !is_spoken(role) {
                continue;
            }
            let mut text = text_of(&serde_json::from_str::<Value>(message.text("message"))?["content"]);
            if role == "user" {
                if place.is_empty() {
                    place = pattern!(r"(?m)^Workspace Folder: *(\S.*?) *$").captures(&text).map(|found| found[1].to_string()).unwrap_or_default();
                }
                text = typed(&text);
            }
            spoken.push(line(role, &text, &format!("{}Z", first(message.text("createdAt"), 19))));
        }
        let listed = read(&format!("{}/index.json", folder_of(folder)))?;
        let title =
            listed["conversations"].as_array().into_iter().flatten().find(|known| known.text("id") == name_of(folder)).map_or("", |known| known.text("name"));
        Ok([head(&place, title)].into_iter().chain(spoken).collect())
    }
}
