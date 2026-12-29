use super::{within, Agent, Agents, Copied, Said, Title, RECENT};
use crate::system::{changed, exists, make_private_folder, names_in, private_file, seconds, set_changed};
use crate::text::{hide, json, lines, Json, Lines};
use crate::Result;
use serde_json::{json, Value};
use std::io::Write;

/// The first line of a copy, before what was said.
pub fn head(folder: &str, title: &str) -> Value {
    json!({ "folder": folder, "title": title })
}
pub fn line(role: &str, text: &str, at: &str) -> Value {
    json!({ "role": role, "text": text, "at": at })
}

pub fn said(entries: Lines) -> Result<Vec<Said>> {
    Ok(entries.map(|e| if e["folder"].is_null() { super::said(e.text("role"), e.text("text"), e.text("at")) } else { within(e.text("folder")) }).collect())
}
pub fn title(path: &str) -> Result<Title> {
    super::titled(lines(path)?.next().unwrap_or_default().text("title"))
}

pub fn refresh(all: &Agents, agent: &dyn Agent, copied: &dyn Copied, keep: &[String]) -> Result<()> {
    let (folder, recent) = (all.roots(agent)[0].clone(), copied.recent(all)?);
    if recent.is_empty() {
        return Ok(());
    }
    make_private_folder(&folder)?;
    for name in names_in(&folder) {
        let (path, identifier) = (format!("{folder}/{name}"), name.trim_end_matches(".jsonl").to_string());
        // Gone from its own app, or too old for anything to come of it.
        if !recent.contains_key(&identifier) && !(seconds() - changed(&path)? > RECENT && keep.contains(&identifier)) {
            std::fs::remove_file(path)?;
        }
    }
    for (identifier, one) in &recent {
        let path = format!("{folder}/{identifier}.jsonl");
        if seconds() - one.changed > RECENT || exists(&path) && (changed(&path)? - one.changed).abs() < 0.01 {
            continue;
        }
        let words: String = copied.copy(all, one)?.iter().map(|entry| hide(&json(entry)) + "\n").collect();
        let beside = format!("{path}.tmp");
        private_file(&beside, true)?.write_all(words.as_bytes())?;
        set_changed(&beside, one.changed)?;
        std::fs::rename(beside, path)?;
    }
    Ok(())
}

/// The parts of `Agent` that are the same for all that are copied.
macro_rules! read_from_copies {
    () => {
        fn about(&self) -> &About {
            &ABOUT
        }
        fn copied(&self) -> Option<&dyn Copied> {
            Some(self)
        }
        fn said(&self, _all: &Agents, _path: &str, entries: Lines) -> Result<Vec<Said>> {
            copied::said(entries)
        }
        fn title(&self, _all: &Agents, path: &str) -> Result<Title> {
            copied::title(path)
        }
    };
}
pub(super) use read_from_copies;
