use super::{is_spoken, named, said, text_of, titled, within, About, Agent, Agents, Place, Said, Title};
use crate::system::{exists, name_of};
use crate::text::{clock, lines, read, Json, Lines};
use crate::Result;
use regex::Regex;
use serde_json::{json, Value};

pub struct Kimi;
static ABOUT: About = About {
    key: "kimi",
    name: "Kimi Code",
    places: &[Place::Set("KIMI_CODE_HOME", ""), Place::Home(".kimi-code")],
    variables: &[],
    patterns: &["sessions/*/*/agents/main/wire.jsonl"],
    identifier: named(|| Regex::new(r"/([^/]+)/agents/main/wire\.jsonl$").unwrap()),
    resume: Some("kimi --session {}"),
};

fn session(path: &str) -> &str {
    path.split("/agents/main/").next().unwrap_or_default()
}
fn state(path: &str) -> Result<Value> {
    read(&format!("{}/state.json", session(path)))
}

impl Agent for Kimi {
    fn about(&self) -> &About {
        &ABOUT
    }

    fn said(&self, _all: &Agents, path: &str, entries: Lines) -> Result<Vec<Said>> {
        let (state, index) = (state(path)?, format!("{}/../../../session_index.jsonl", session(path)));
        let mut folder = state.either(["cwd", "workDir"]).to_string();
        if folder.is_empty() && exists(&index) {
            folder = lines(&index)?.find(|e| e.text("sessionId") == name_of(session(path))).map(|e| e.text("workDir").to_string()).unwrap_or_default();
        }
        let mut found = vec![within(folder)];
        for e in entries {
            let (event, message, at) = (&e["event"], &e["message"], clock(e.number("time")));
            match e.text("type") {
                "turn.prompt" | "turn.steer" if e["origin"].text("kind") == "user" => found.push(said("user", text_of(&e["input"]), at)),
                "context.append_loop_event" if event.text("type") == "content.part" => found.push(said("assistant", text_of(&json!([event["part"]])), at)),
                // Only conversations brought over from the older kimi-cli have these without a time; elsewhere they repeat what was read above.
                "context.append_message" if at.is_empty() && is_spoken(message.text("role")) => {
                    found.push(said(message.text("role"), text_of(&message["content"]), ""))
                }
                _ => {}
            }
        }
        Ok(found)
    }

    fn title(&self, _all: &Agents, path: &str) -> Result<Title> {
        let state = state(path)?;
        titled(state.either(["title", "customTitle"]))
    }
}
