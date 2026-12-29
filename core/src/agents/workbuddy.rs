use super::{by_file, is_spoken, named, text_of, titled, typed, About, Agent, Agents, Place, Said, Title};
use crate::text::{clock, lines, Json, Lines};
use crate::Result;

/// Tencent's agents write one format, the messages of the OpenAI Agents SDK.
pub struct Buddy(About);

pub static WORKBUDDY: Buddy = Buddy(About {
    key: "workbuddy",
    name: "WorkBuddy",
    places: &[Place::Set("WORKBUDDY_CONFIG_DIR", ""), Place::Set("WORKBUDDY_AI_CONFIG_DIR", ""), Place::Home(".workbuddy"), Place::Home(".workbuddy-ai")],
    variables: &[],
    patterns: &["projects/*/*.jsonl"],
    identifier: named(by_file),
    resume: None,
});
pub static CODEBUDDY: Buddy = Buddy(About {
    key: "codebuddy",
    name: "CodeBuddy",
    places: &[Place::Set("CODEBUDDY_CONFIG_DIR", ""), Place::Home(".codebuddy")],
    variables: &[],
    patterns: &["projects/*/*.jsonl"],
    identifier: named(by_file),
    resume: Some("codebuddy --resume {}"),
});

impl Agent for Buddy {
    fn about(&self) -> &About {
        &self.0
    }

    fn said(&self, _all: &Agents, _path: &str, entries: Lines) -> Result<Vec<Said>> {
        let found = entries.map(|e| {
            let role = if e.text("type") == "message" { e.text("role") } else { "" };
            let text = if is_spoken(role) && !e["providerData"]["isMeta"].is_set() { text_of(&e["content"]) } else { String::new() };
            Said {
                role: role.to_string(),
                text: if role == "user" { typed(&text) } else { text },
                at: clock(e.number("timestamp")),
                folder: e.text("cwd").to_string(),
            }
        });
        Ok(found.collect())
    }

    /// The name the user gave comes before the one the app made up.
    fn title(&self, _all: &Agents, path: &str) -> Result<Title> {
        let (mut own, mut made) = (String::new(), String::new());
        for e in lines(path)? {
            let title = e.either(["customTitle", "aiTitle"]);
            match e.text("type") {
                "custom-title" if !title.is_empty() => own = title.to_string(),
                "ai-title" if !title.is_empty() => made = title.to_string(),
                _ => {}
            }
        }
        titled(if own.is_empty() { &made } else { &own })
    }
}
