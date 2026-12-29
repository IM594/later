use super::copied::{self, head, line, read_from_copies};
use super::{by_file, named, text_of, About, Agent, Agents, Copied, Place, Recent, Said, Title};
use crate::system::{changed, find, name_of, names_in};
use crate::text::{clock, lines, read, Json, Lines};
use crate::{pattern, Result};
use serde_json::Value;
use std::collections::HashMap;

pub struct DeepSeek;
static ABOUT: About = About {
    key: "dsh",
    name: "DeepSeek Harness",
    places: &[Place::Set("DSH_HOME", "")],
    variables: &["DSH_DESKTOP_NEXT_HOME"],
    patterns: &["*.jsonl"],
    identifier: named(by_file),
    resume: None,
};

impl Agent for DeepSeek {
    read_from_copies!();
    fn homes(&self, all: &Agents) -> Vec<String> {
        let apps = &all.computer.apps;
        let moved = [("DSH NEXT/home/desktop-next-location.json", "home"), ("DSH Desktop/data-directory/state.json", "activeHome")];
        let moved = moved.map(|(file, name)| read(&format!("{apps}/{file}")).unwrap_or_default().text(name).to_string());
        let mut found = all.places(ABOUT.places);
        found.extend(moved.into_iter().filter(|folder| !folder.is_empty()));
        found.extend(all.places(&[Place::Set("DSH_DESKTOP_NEXT_HOME", ""), Place::Home(".dsh")]));
        found
    }
}
impl Copied for DeepSeek {
    fn sources(&self, all: &Agents) -> Vec<String> {
        self.recent(all).unwrap_or_default().into_values().map(|one| one.source).collect()
    }

    fn recent(&self, all: &Agents) -> Result<HashMap<String, Recent>> {
        let mut found = HashMap::<String, Recent>::new();
        for folder in all.homes(self).iter().flat_map(|root| find(root, "sessions/*/*/")) {
            let versions = names_in(&folder).into_iter().filter_map(|name| {
                let version =
                    pattern!(r"^session(?:\.v([0-9]+))?\.jsonl(\.zstd)?$").captures(&name)?.get(1).map_or(0, |version| version.as_str().parse().unwrap_or(0));
                Some((version, changed(&format!("{folder}/{name}")).ok()?, name))
            });
            // The file of an older format stays behind when a conversation is carried over.
            let Some((_, at, name)) = versions.max_by(|one, other| one.partial_cmp(other).unwrap()) else { continue };
            let identifier = name_of(&folder).to_string();
            if found.get(&identifier).is_none_or(|before| at > before.changed) {
                found.insert(identifier.clone(), Recent { changed: at, source: format!("{folder}/{name}"), table: "", identifier });
            }
        }
        Ok(found)
    }

    fn copy(&self, _all: &Agents, one: &Recent) -> Result<Vec<Value>> {
        let entries: Vec<_> = lines(&one.source)?.collect();
        let Some(first) = entries.first() else { return Err("later: a DeepSeek Harness conversation could not be unpacked".into()) };
        if first["parentSession"].is_set() || first["delegationDepth"].is_set() {
            return Ok(vec![]);
        }
        let title = entries.iter().rfind(|e| e.text("type") == "session/title").map_or("", |e| e["data"].text("title"));
        let mut found = vec![head(first.text("cwd"), title)];
        for e in entries.iter().filter(|e| e["surfaceOp"].text("op") != "replace") {
            let (data, at) = (&e["data"], clock(e.number("time")));
            let source = &data["source"];
            match e.text("type") {
                "user/message" if source.text("kind") == "user" => found.push(line("user", &text_of(&data["content"]), &at)),
                "user/message" if source.text("form") == "relay" || matches!(source.text("kind"), "agent-message" | "team-message") => {
                    found.push(line("agent", &text_of(&data["content"]), &at))
                }
                "assistant/message" => found.push(line("assistant", &text_of(&data["message"]["content"]), &at)),
                _ => {}
            }
        }
        Ok(found)
    }
}
