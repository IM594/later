//! What was said about an item in any conversation, found by the words they share.
use super::left::around;
use super::{in_parallel, is_skipped, LEFT_UNTIL};
use crate::handoff::pieces;
use crate::later::Later;
use crate::system::{changed, seconds};
use crate::text::{first, Json};
use crate::Result;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

struct Spoken {
    role: String,
    text: String,
    at: String,
    words: HashSet<String>,
}
/// Every message of the last two weeks with its words, and how common each word is.
pub struct Everything {
    spoken: Vec<Spoken>,
    common: HashMap<String, usize>,
}
pub fn everything_said(later: &Later, files: &BTreeMap<String, String>) -> Result<Everything> {
    let recent: Vec<_> = files.values().filter(|path| changed(path).is_ok_and(|at| seconds() - at <= LEFT_UNTIL + 86400.0)).collect();
    let read = |path: &&String| -> Result<Vec<Spoken>> {
        let talk = later.read(path)?;
        if talk.messages.is_empty() || !later.config.is_relevant(&talk.folder) || is_skipped(later, &talk.messages[0].text) {
            return Ok(vec![]);
        }
        let heard = talk.messages.iter().filter(|message| !message.at.is_empty() && matches!(message.role.as_str(), "user" | "assistant"));
        Ok(heard
            .map(|message| Spoken { role: message.role.clone(), text: message.text.clone(), at: message.at.clone(), words: pieces(&message.text) })
            .collect())
    };
    let mut all = Everything { spoken: vec![], common: HashMap::new() };
    for spoken in in_parallel(4, &recent, read) {
        all.spoken.extend(spoken?);
    }
    for word in all.spoken.iter().flat_map(|message| &message.words) {
        *all.common.entry(word.clone()).or_default() += 1;
    }
    Ok(all)
}

#[derive(PartialEq, PartialOrd)]
pub struct Hit {
    score: f64,
    pub at: String,
    role: String,
    pub text: String,
}
impl Hit {
    pub fn who(&self) -> &'static str {
        if self.role == "user" {
            "他"
        } else {
            "Agent"
        }
    }
}
/// In a set order, as a sum depends on it in its last digits.
fn sorted<'a>(words: impl Iterator<Item = &'a String>) -> Vec<&'a String> {
    let mut words: Vec<_> = words.collect();
    words.sort();
    words
}
/// What was said about an item after it was written down, in its order; found by the words they share, the rare ones counting most.
pub fn mentions(item: &Value, all: &Everything) -> Vec<Hit> {
    let count = |word: &str| all.common.get(word).copied().unwrap_or(0);
    let score = |words: &[&String]| words.iter().map(|word| (1.0 + all.spoken.len() as f64 / (1 + count(word)) as f64).ln()).sum::<f64>();
    let words = pieces(&["title", "ask", "next"].map(|name| item.text(name)).into_iter().filter(|text| !text.is_empty()).collect::<Vec<_>>().join(" "));
    let enough = score(&sorted(words.iter())) * 0.22;
    let mut hits = vec![];
    for message in all.spoken.iter().filter(|message| first(&message.at, 19) > first(item.text("at"), 19)) {
        let shared = sorted(words.intersection(&message.words));
        let points = score(&shared);
        if shared.len() < 3 || points < enough {
            continue;
        }
        let (rare, low) = (shared.iter().min_by_key(|word| count(word)).unwrap(), message.text.to_lowercase());
        let at = low.find(rare.as_str()).map_or(0, |at| low[..at].chars().count());
        hits.push(Hit { score: points, at: message.at.clone(), role: message.role.clone(), text: around(&message.text, at, 200, 500) });
    }
    hits.sort_by(|one, other| other.partial_cmp(one).unwrap());
    hits.truncate(14);
    hits.sort_by(|one, other| one.at.cmp(&other.at));
    hits
}
