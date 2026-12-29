use super::{by_long_number, is_spoken, named, said, text_of, within, About, Agent, Agents, Place, Said};
use crate::text::{Json, Lines};
use crate::Result;

/// Pi, and those that grew out of it and kept its format.
pub struct Pi(About);

pub static PI: Pi = Pi(About {
    key: "pi",
    name: "Pi",
    places: &[Place::Set("PI_CODING_AGENT_SESSION_DIR", ""), Place::Set("PI_CODING_AGENT_DIR", ""), Place::Home(".pi/agent")],
    variables: &[],
    patterns: &["sessions/*/*.jsonl", "*/*.jsonl", "*.jsonl"],
    identifier: named(by_long_number),
    resume: Some("pi --session {}"),
});
pub static OH_MY_PI: Pi = Pi(About {
    key: "omp",
    name: "Oh My Pi",
    places: &[Place::Home(".omp")],
    variables: &[],
    patterns: &["agent/sessions/*/*.jsonl", "profiles/*/agent/sessions/*/*.jsonl"],
    identifier: named(by_long_number),
    resume: Some("omp --resume {}"),
});
pub static STEP_CODE: Pi = Pi(About {
    key: "stepcode",
    name: "Step Code",
    places: &[Place::Set("STEP_CODING_AGENT_SESSION_DIR", ""), Place::Set("STEP_CODING_AGENT_DIR", ""), Place::Home(".stepcode/agent")],
    variables: &[],
    patterns: &["sessions/*/*.jsonl", "*/*.jsonl", "*.jsonl"],
    identifier: named(by_long_number),
    resume: Some("step --session {}"),
});

impl Agent for Pi {
    fn about(&self) -> &About {
        &self.0
    }

    fn said(&self, _all: &Agents, _path: &str, entries: Lines) -> Result<Vec<Said>> {
        let mut found = vec![];
        for e in entries {
            let message = &e["message"];
            match e.text("type") {
                "session" => found.push(within(e.text("cwd"))),
                "message" if is_spoken(message.text("role")) => found.push(said(message.text("role"), text_of(&message["content"]), e.text("timestamp"))),
                _ => {}
            }
        }
        Ok(found)
    }
}
