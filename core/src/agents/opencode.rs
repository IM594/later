use super::copied::{self, head, line, read_from_copies};
use super::{by_file, database, named, text_of, About, Agent, Agents, Copied, Place, Recent, Said, Title, RECENT};
use crate::system::{exists, seconds};
use crate::text::{clock, Json, Lines};
use crate::Result;
use serde_json::Value;
use std::collections::HashMap;

pub struct OpenCode;
static ABOUT: About = About {
    key: "opencode",
    name: "OpenCode",
    places: &[Place::Set("XDG_DATA_HOME", "/opencode"), Place::Home(".local/share/opencode")],
    variables: &["OPENCODE_DB"],
    patterns: &["*.jsonl"],
    identifier: named(by_file),
    resume: Some("opencode --session {}"),
};

/// The words of a message whose parts are kept one by one, without what was put in for the model only.
pub fn joined(parts: Vec<Value>) -> String {
    text_of(&parts.into_iter().filter(|part| !part["synthetic"].is_set() && !part["ignored"].is_set()).collect())
}

impl Agent for OpenCode {
    read_from_copies!();
}
impl Copied for OpenCode {
    fn sources(&self, all: &Agents) -> Vec<String> {
        let (mut found, homes) = (all.places(&[Place::Set("OPENCODE_DB", "")]), all.homes(self));
        found.extend(homes.iter().map(|root| format!("{root}/opencode.db")));
        found.retain(|path| exists(path));
        found.dedup();
        found
    }

    fn recent(&self, all: &Agents) -> Result<HashMap<String, Recent>> {
        let mut found = HashMap::new();
        for source in self.sources(all) {
            let store = database(&source)?;
            // Version 2 copies every conversation into tables of its own.
            for table in ["session", "session_v2"] {
                if !store.prepare("select 1 from sqlite_master where type = 'table' and name = ?")?.exists([table])? {
                    continue;
                }
                let mut asked = store.prepare(&format!("select id, time_updated from {table} where coalesce(parent_id, '') = '' and time_updated > ?"))?;
                for row in asked.query_map([(seconds() - RECENT) * 1000.0], |row| Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?)))? {
                    let (identifier, changed) = row?;
                    found.insert(identifier.clone(), Recent { changed: changed / 1000.0, source: source.clone(), table, identifier });
                }
            }
        }
        Ok(found)
    }

    fn copy(&self, _all: &Agents, one: &Recent) -> Result<Vec<Value>> {
        let store = database(&one.source)?;
        let (folder, title) =
            store.query_row(&format!("select coalesce(directory, ''), coalesce(title, '') from {} where id = ?", one.table), [&one.identifier], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
        let mut found = vec![head(&folder, &title)];
        if one.table == "session_v2" {
            let mut asked =
                store.prepare("select type, data, time_created from session_message where session_id = ? and type in ('user', 'assistant') order by seq")?;
            for row in asked.query_map([&one.identifier], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, Option<f64>>(2)?)))? {
                let (kind, data, at) = row?;
                let data: Value = serde_json::from_str(&data)?;
                let text = if kind == "user" { data.text("text").to_string() } else { text_of(&data["content"]) };
                found.push(line(&kind, &text, &clock(at.unwrap_or_default())));
            }
            return Ok(found);
        }
        let mut asked = store.prepare("select id, data, time_created from message where session_id = ? order by time_created, id")?;
        let mut asked_parts = store.prepare("select data from part where message_id = ? order by id")?;
        for row in asked.query_map([&one.identifier], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, Option<f64>>(2)?)))? {
            let (message, data, at) = row?;
            let parts =
                asked_parts.query_map([message], |row| row.get::<_, String>(0))?.map(|part| Ok(serde_json::from_str(&part?)?)).collect::<Result<_>>()?;
            found.push(line(serde_json::from_str::<Value>(&data)?.text("role"), &joined(parts), &clock(at.unwrap_or_default())));
        }
        Ok(found)
    }
}
