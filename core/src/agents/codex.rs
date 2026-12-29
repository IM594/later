use super::{is_spoken, named, said, text_of, titled, within, About, Agent, Agents, Place, Said, Title};
use crate::system::exists;
use crate::text::{lines, Json, Lines};
use crate::Result;
use regex::Regex;

pub struct Codex;
static ABOUT: About = About {
    key: "codex",
    name: "Codex",
    places: &[Place::Set("CODEX_HOME", ""), Place::Home(".codex")],
    variables: &[],
    // After a while Codex packs what it keeps.
    patterns: &["sessions/**/*.jsonl", "archived_sessions/*.jsonl", "sessions/**/*.jsonl.zst", "archived_sessions/*.jsonl.zst"],
    identifier: named(|| Regex::new(r"([0-9a-f]{8}-[0-9a-f-]{27})\.jsonl(?:\.zst)?$").unwrap()),
    resume: Some("codex resume {}"),
};

impl Agent for Codex {
    fn about(&self) -> &About {
        &ABOUT
    }

    fn said(&self, _all: &Agents, _path: &str, entries: Lines) -> Result<Vec<Said>> {
        let mut found = vec![];
        for e in entries {
            let body = &e["payload"];
            match e.text("type") {
                "session_meta" => found.push(within(body.text("cwd"))),
                "response_item" if body.text("type") == "message" && is_spoken(body.text("role")) => {
                    found.push(said(body.text("role"), text_of(&body["content"]), e.text("timestamp")))
                }
                _ => {}
            }
        }
        Ok(found)
    }

    fn title(&self, all: &Agents, path: &str) -> Result<Title> {
        let roots = all.roots(self);
        let root = roots.iter().find(|root| path.starts_with(&format!("{root}/"))).map(String::as_str).unwrap_or_default();
        let (index, name) = (format!("{root}/session_index.jsonl"), ABOUT.identifier.captures(path).map(|found| found[1].to_string()).unwrap_or_default());
        if !exists(&index) {
            return Ok(Title::default());
        }
        titled(lines(&index)?.filter(|e| e.text("id") == name).last().map(|e| e.text("thread_name").to_string()).unwrap_or_default().as_str())
    }
}
