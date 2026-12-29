use super::{asked, by_file, named, said, text_of, titled, within, About, Agent, Agents, Place, Said, Title};
use crate::system::{changed, find, folder_of, is_dir, name_of, names_in};
use crate::text::{clock, read, Json, Lines};
use crate::{pattern, Result};
use chrono::{NaiveDateTime, TimeDelta};
use serde_json::Value;

pub struct Cursor;
static ABOUT: About = About {
    key: "cursor",
    name: "Cursor",
    places: &[Place::Set("CURSOR_DATA_DIR", ""), Place::Home(".cursor")],
    variables: &["CURSOR_CONFIG_DIR"],
    patterns: &["projects/*/agent-transcripts/*/*.jsonl", "projects/*/agent-transcripts/*.jsonl"],
    identifier: named(by_file),
    resume: Some("cursor-agent --resume {}"),
};

fn name(path: &str) -> &str {
    name_of(path).trim_end_matches(".jsonl")
}
fn known(all: &Agents, path: &str) -> Result<Value> {
    let (own, roots) = (all.places(&[Place::Set("CURSOR_CONFIG_DIR", ""), Place::Home(".cursor")]), all.roots(&Cursor));
    let found = own.iter().chain(roots.iter()).flat_map(|root| find(&format!("{root}/chats"), "*")).map(|chat| format!("{chat}/{}/meta.json", name(path)));
    found.into_iter().find(|about| crate::system::exists(about)).map_or(Ok(Value::Null), |about| read(&about))
}
fn flat(name: &str) -> String {
    pattern!("[^a-zA-Z0-9]+").replace_all(name, "-").trim_matches('-').to_string()
}
/// The folder's name is the path with every sign turned into a dash.
fn place(path: &str) -> String {
    let mut slug = path.split_once("/projects/").and_then(|(_, rest)| rest.split('/').next()).unwrap_or_default().to_string();
    let mut folder = String::new();
    while !slug.is_empty() {
        let mut names = names_in(&format!("{folder}/"));
        names.sort_by_key(|name| std::cmp::Reverse(name.chars().count()));
        let fits = |name: &String| {
            let flat = flat(name);
            !flat.is_empty() && (slug == flat || slug.starts_with(&format!("{flat}-"))) && is_dir(&format!("{folder}/{name}"))
        };
        let Some(step) = names.into_iter().find(fits) else { return String::new() };
        slug = slug.get(flat(&step).len() + 1..).unwrap_or_default().to_string();
        folder = format!("{folder}/{step}");
    }
    folder
}
fn moment(text: &str) -> Option<String> {
    let found = pattern!(r"<timestamp>\w+, (\w+ \d+, \d+, \d+:\d+ [AP]M) \(UTC([+-]\d+)?(?::(\d+))?\)</timestamp>").captures(text)?;
    let ahead = found.get(2).map_or("+0", |hours| hours.as_str());
    let (hours, minutes) = (ahead[1..].parse::<i64>().ok()?, found.get(3).map_or(Some(0), |minutes| minutes.as_str().parse::<i64>().ok())?);
    let ahead = TimeDelta::minutes((hours * 60 + minutes) * if ahead.starts_with('-') { -1 } else { 1 });
    Some((NaiveDateTime::parse_from_str(&found[1], "%b %d, %Y, %I:%M %p").ok()? - ahead).format("%Y-%m-%dT%H:%M:%SZ").to_string())
}

impl Agent for Cursor {
    fn about(&self) -> &About {
        &ABOUT
    }
    /// A subagent's transcript lies in the folder of the conversation it worked for.
    fn wanted(&self, path: &str) -> bool {
        let folder = name_of(folder_of(path));
        folder == "agent-transcripts" || folder == name(path)
    }

    fn said(&self, all: &Agents, path: &str, entries: Lines) -> Result<Vec<Said>> {
        let known = known(all, path)?;
        let mut found = vec![within(if known.text("cwd").is_empty() { place(path) } else { known.text("cwd").to_string() })];
        let mut at = clock(changed(path)? * 1000.0);
        for e in entries {
            let text = text_of(&e["message"]["content"]);
            if e.text("role") == "user" {
                at = moment(&text).unwrap_or(at);
                let words = asked(&text).unwrap_or_else(|| pattern!("<timestamp>.*?</timestamp>").replace_all(&text, "").into_owned());
                found.push(said("user", words, at.clone()));
            } else if e.text("role") == "assistant" {
                found.push(said("assistant", text, at.clone()));
            }
        }
        Ok(found)
    }

    fn title(&self, all: &Agents, path: &str) -> Result<Title> {
        titled(known(all, path)?.text("title"))
    }
}
