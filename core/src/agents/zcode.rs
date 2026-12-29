use super::copied::{self, head, line, read_from_copies};
use super::opencode::joined;
use super::{by_file, database, named, About, Agent, Agents, Copied, Place, Recent, Said, Title, RECENT};
use crate::system::{exists, seconds};
use crate::text::{clock, Json, Lines};
use crate::Result;
use serde_json::Value;
use std::collections::HashMap;

pub struct ZCode;
static ABOUT: About =
    About { key: "zcode", name: "ZCode", places: &[Place::Home(".zcode")], variables: &[], patterns: &["*.jsonl"], identifier: named(by_file), resume: None };

/// The app gives a conversation its name in an index of its own.
fn name(source: &str, identifier: &str) -> Option<String> {
    let index = format!("{}/v2/tasks-index.sqlite", source.split("/cli/").next()?);
    let index = exists(&index).then(|| database(&index).ok()).flatten()?;
    index
        .query_row("select title from tasks where task_id = ? and deleted = 0", [identifier], |row| row.get::<_, String>(0))
        .ok()
        .filter(|name| !name.is_empty())
}

impl Agent for ZCode {
    read_from_copies!();
}
impl Copied for ZCode {
    fn sources(&self, all: &Agents) -> Vec<String> {
        all.homes(self).iter().map(|root| format!("{root}/cli/db/db.sqlite")).filter(|path| exists(path)).collect()
    }

    fn recent(&self, all: &Agents) -> Result<HashMap<String, Recent>> {
        let mut found = HashMap::new();
        for source in self.sources(all) {
            let store = database(&source)?;
            // Older versions delete a conversation for good and have no mark for it.
            let is_marked = store.prepare("select 1 from pragma_table_info('session') where name = 'time_deleted'")?.exists([])?;
            let kept = if is_marked { "time_deleted is null and " } else { "" };
            let words = "(parent_id is null and task_type = 'interactive' or task_type in ('fork', 'workflow_parent')) and time_updated > ?";
            let mut asked = store.prepare(&format!("select id, time_updated from session where {kept}{words}"))?;
            for row in asked.query_map([(seconds() - RECENT) * 1000.0], |row| Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?)))? {
                let (identifier, changed) = row?;
                found.insert(identifier.clone(), Recent { changed: changed / 1000.0, source: source.clone(), table: "session", identifier });
            }
        }
        Ok(found)
    }

    fn copy(&self, _all: &Agents, one: &Recent) -> Result<Vec<Value>> {
        let store = database(&one.source)?;
        let (folder, title) = store.query_row("select coalesce(directory, ''), coalesce(title, '') from session where id = ?", [&one.identifier], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut found = vec![head(&folder, &name(&one.source, &one.identifier).unwrap_or(title))];
        let mut asked = store.prepare("select id, data from message where session_id = ? order by sequence")?;
        let mut asked_parts = store.prepare("select data from part where message_id = ? order by sequence")?;
        for row in asked.query_map([&one.identifier], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))? {
            let (message, data) = row?;
            let data: Value = serde_json::from_str(&data)?;
            // Reminders and notices the app sends to the model stand under the user's role too.
            if !matches!(data["semantics"]["kind"].as_str().unwrap_or("user_prompt"), "user_prompt" | "assistant_response") {
                continue;
            }
            let parts =
                asked_parts.query_map([message], |row| row.get::<_, String>(0))?.map(|part| Ok(serde_json::from_str(&part?)?)).collect::<Result<_>>()?;
            found.push(line(data.text("role"), &joined(parts), &clock(data["time"].number("created"))));
        }
        Ok(found)
    }
}
