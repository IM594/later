use super::{named, said, titled, within, About, Agent, Agents, Place, Said, Title};
use crate::system::exists;
use crate::text::{Json, Lines};
use crate::{pattern, Result};
use regex::Regex;

pub struct Copilot;
static ABOUT: About = About {
    key: "copilot",
    name: "Copilot",
    places: &[Place::Set("COPILOT_HOME", ""), Place::Home(".copilot")],
    variables: &[],
    patterns: &["session-state/*/events.jsonl"],
    identifier: named(|| Regex::new(r"/session-state/([^/]+)/events\.jsonl$").unwrap()),
    resume: Some("copilot --resume={}"),
};

impl Agent for Copilot {
    fn about(&self) -> &About {
        &ABOUT
    }

    fn said(&self, _all: &Agents, _path: &str, entries: Lines) -> Result<Vec<Said>> {
        let mut found = vec![];
        for e in entries {
            let data = &e["data"];
            // What a subagent is told and what a skill adds is written down as if the user had said it.
            let is_added = data["parentToolCallId"].is_set() || data["parentAgentTaskId"].is_set() || !(data["source"].is_null() || data["source"] == "user");
            match e.text("type") {
                "session.start" => found.push(within(data["context"].text("cwd"))),
                "user.message" if !is_added => found.push(said("user", data.text("content"), e.text("timestamp"))),
                "assistant.message" if !is_added => found.push(said("assistant", data.text("content"), e.text("timestamp"))),
                _ => {}
            }
        }
        Ok(found)
    }

    fn title(&self, _all: &Agents, path: &str) -> Result<Title> {
        let about = path.replace("events.jsonl", "workspace.yaml");
        if !exists(&about) {
            return Ok(Title::default());
        }
        let words = std::fs::read_to_string(about)?;
        titled(
            pattern!("(?m)^name: *(.+)$").captures(&words).map(|found| found[1].trim_matches([' ', '\'', '"', '\r']).to_string()).unwrap_or_default().as_str(),
        )
    }
}
