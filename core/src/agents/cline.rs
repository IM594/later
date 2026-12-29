use super::{named, said, text_of, titled, within, About, Agent, Agents, Place, Said, Title};
use crate::system::{folder_of, name_of};
use crate::text::{clock, read, Json, Lines};
use crate::{pattern, Result};
use regex::Regex;
use serde_json::Value;

pub struct Cline;
static ABOUT: About = About {
    key: "cline",
    name: "Cline",
    places: &[Place::Set("CLINE_SESSION_DATA_DIR", ""), Place::Set("CLINE_DATA_DIR", ""), Place::Set("CLINE_DIR", "/data"), Place::Home(".cline/data")],
    variables: &[],
    patterns: &["sessions/*/*.messages.json", "*/*.messages.json"],
    identifier: named(|| Regex::new(r"/([^/]+)\.messages\.json$").unwrap()),
    resume: Some("cline --id {}"),
};

fn known(path: &str) -> Result<Value> {
    read(&path.replace(".messages.json", ".json"))
}

impl Agent for Cline {
    fn about(&self) -> &About {
        &ABOUT
    }
    /// A subagent's messages lie in the folder of the conversation it worked for.
    fn wanted(&self, path: &str) -> bool {
        name_of(path).strip_suffix(".messages.json") == Some(name_of(folder_of(path)))
    }

    fn said(&self, _all: &Agents, path: &str, _entries: Lines) -> Result<Vec<Said>> {
        let mut found = vec![within(known(path)?.text("cwd"))];
        for message in read(path)?["messages"].as_array().into_iter().flatten() {
            let (about, text) = (&message["metadata"], text_of(&message["content"]));
            let is_added = about["displayOnly"].is_set() || about["kind"].is_set() || matches!(about.text("displayRole"), "system" | "status" | "error");
            if is_added || about["userRunSpan"].as_f64() == Some(0.0) && !text.contains("<user_input") {
                continue;
            }
            let asked =
                pattern!("(?s)<user_input[^>]*>(.*?)</user_input>").captures_iter(&text).map(|found| found[1].to_string()).collect::<Vec<_>>().join("\n");
            let is_asked = message.text("role") == "user" && !asked.is_empty();
            found.push(said(message.text("role"), if is_asked { asked } else { text }, clock(message.number("ts"))));
        }
        Ok(found)
    }

    fn title(&self, _all: &Agents, path: &str) -> Result<Title> {
        titled(known(path)?["metadata"].text("title"))
    }
}
