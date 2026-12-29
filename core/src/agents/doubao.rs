use super::{named, said, About, Agent, Agents, Said};
use crate::text::{read, Json, Lines};
use crate::Result;
use regex::Regex;

/// Kept in the cloud; what the command exports is laid down beside the items.
pub struct Doubao;
static ABOUT: About = About {
    key: "doubao",
    name: "豆包",
    places: &[],
    variables: &[],
    patterns: &["*.json"],
    identifier: named(|| Regex::new(r"([0-9]+)\.json$").unwrap()),
    resume: Some("doubao --resume {}"),
};

impl Agent for Doubao {
    fn about(&self) -> &About {
        &ABOUT
    }
    fn kept_at(&self) -> Option<String> {
        Some("doubao".into())
    }

    fn said(&self, _all: &Agents, path: &str, _entries: Lines) -> Result<Vec<Said>> {
        let turns = read(path)?;
        Ok(turns
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|turn| [said("user", turn.text("query"), ""), said("assistant", turn.text("response"), "")])
            .collect())
    }
}
