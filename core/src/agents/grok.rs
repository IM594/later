use super::{named, said, text_of, titled, within, About, Agent, Agents, Place, Said, Title};
use crate::text::{clock, read, Json, Lines};
use crate::Result;
use regex::Regex;
use serde_json::{json, Value};

pub struct Grok;
static ABOUT: About = About {
    key: "grok",
    name: "Grok Build",
    places: &[Place::Set("GROK_HOME", ""), Place::Home(".grok")],
    variables: &[],
    patterns: &["sessions/*/*/updates.jsonl", "archived_sessions/*/*/updates.jsonl"],
    identifier: named(|| Regex::new(r"/([^/]+)/updates\.jsonl$").unwrap()),
    resume: Some("grok --resume {}"),
};

fn known(path: &str) -> Result<Value> {
    read(&path.replace("updates.jsonl", "summary.json"))
}

impl Agent for Grok {
    fn about(&self) -> &About {
        &ABOUT
    }
    fn wanted(&self, path: &str) -> bool {
        !known(path).unwrap_or_default().text("session_kind").starts_with("subagent")
    }

    /// Every message comes in pieces.
    fn said(&self, _all: &Agents, path: &str, entries: Lines) -> Result<Vec<Said>> {
        let (mut found, mut whole) = (vec![within(known(path)?["info"].text("cwd"))], Said::default());
        for e in entries {
            let update = &e["params"]["update"];
            let is_hidden = ["hidden", "hostTurn", "synthetic", "isSynthetic", "isMeta"].iter().any(|mark| update["_meta"][mark].is_set());
            let speaker = match update.text("sessionUpdate") {
                "user_message_chunk" if !is_hidden => "user",
                "agent_message_chunk" if !is_hidden => "assistant",
                _ => "",
            };
            if speaker != whole.role {
                found.push(std::mem::replace(&mut whole, said(speaker, "", clock(e.number("timestamp") * 1000.0))));
            }
            if !speaker.is_empty() {
                whole.text += &if update["content"].is_array() { text_of(&update["content"]) } else { text_of(&json!([update["content"]])) };
            }
        }
        found.push(whole);
        Ok(found)
    }

    fn title(&self, _all: &Agents, path: &str) -> Result<Title> {
        let known = known(path)?;
        titled(known.either(["generated_title", "session_summary"]))
    }
}
