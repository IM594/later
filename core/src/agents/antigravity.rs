use super::{database, named, said, within, About, Agent, Agents, Place, Said};
use crate::text::{Json, Lines};
use crate::{pattern, Result};
use regex::Regex;
use rusqlite::OptionalExtension;
use serde_json::Value;

pub struct Antigravity;
static ABOUT: About = About {
    key: "antigravity",
    name: "Antigravity",
    places: &[Place::Home(".gemini/antigravity-cli")],
    variables: &[],
    patterns: &["brain/*/.system_generated/logs/transcript.jsonl"],
    identifier: named(|| Regex::new("/brain/([^/]+)/").unwrap()),
    resume: Some("agy --conversation {}"),
};

impl Agent for Antigravity {
    fn about(&self) -> &About {
        &ABOUT
    }

    fn said(&self, _all: &Agents, path: &str, entries: Lines) -> Result<Vec<Said>> {
        let (root, rest) = path.split_once("/brain/").unwrap_or_default();
        let summaries = database(&format!("{root}/conversation_summaries.db"))?;
        let name = rest.split('/').next().unwrap_or_default();
        let places = summaries
            .query_row("select workspace_uris from conversation_summaries where conversation_id = ?", [name], |row| row.get::<_, Option<String>>(0))
            .optional()?
            .flatten();
        let places: Value = places.filter(|text| !text.is_empty()).map(|text| serde_json::from_str(&text)).transpose()?.unwrap_or_default();
        let mut found = vec![within(places[0].as_str().unwrap_or_default().replace("file://", ""))];
        for e in entries {
            let content = e.text("content");
            if e.text("type") == "USER_INPUT" {
                let asked = pattern!("(?s)<USER_REQUEST>(.*?)</USER_REQUEST>").captures(content).map(|found| found[1].to_string());
                found.push(said("user", asked.unwrap_or(content.to_string()), e.text("created_at")));
            } else if e.text("source") == "MODEL" && e.text("type") == "PLANNER_RESPONSE" {
                found.push(said("assistant", content, e.text("created_at")));
            }
        }
        Ok(found)
    }
}
