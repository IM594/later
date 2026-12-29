use super::copied::{self, head, line, read_from_copies};
use super::{by_file, database, is_spoken, named, text_of, About, Agent, Agents, Copied, Place, Recent, Said, Title, RECENT};
use crate::system::{exists, seconds};
use crate::text::{clock, Json, Lines};
use crate::Result;
use serde_json::Value;
use std::collections::HashMap;

pub struct MiniMax;
static ABOUT: About = About {
    key: "mcode",
    name: "MiniMax Code",
    places: &[Place::Set("MINIMAX_DATA_DIR", ""), Place::Set("MAVIS_DATA_DIR", ""), Place::Home(".minimax")],
    variables: &[],
    patterns: &["*.jsonl"],
    identifier: named(by_file),
    resume: Some("mcode --session {}"),
};

impl Agent for MiniMax {
    read_from_copies!();
}
impl Copied for MiniMax {
    fn sources(&self, all: &Agents) -> Vec<String> {
        all.homes(self).iter().map(|root| format!("{root}/v2/sqlite/runtime-state.sqlite")).filter(|path| exists(path)).collect()
    }

    fn recent(&self, all: &Agents) -> Result<HashMap<String, Recent>> {
        let mut found = HashMap::new();
        for source in self.sources(all) {
            let store = database(&source)?;
            let mut asked = store.prepare(
                "select session_id, updated_at_ms from local_runtime_sessions where visibility <> 'hidden' and archived = 0 and parent_session_id is null \
                 and session_kind not in ('peek', 'channel', 'cron') and updated_at_ms > ?",
            )?;
            for row in asked.query_map([(seconds() - RECENT) * 1000.0], |row| Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?)))? {
                let (identifier, changed) = row?;
                found.insert(identifier.clone(), Recent { changed: changed / 1000.0, source: source.clone(), table: "", identifier });
            }
        }
        Ok(found)
    }

    fn copy(&self, _all: &Agents, one: &Recent) -> Result<Vec<Value>> {
        let (store, name) = (database(&one.source)?, [&one.identifier]);
        let (folder, title) =
            store.query_row("select coalesce(workspace_dir, ''), coalesce(title, '') from local_runtime_sessions where session_id = ?", name, |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
        let mut said: Vec<(Value, f64)> = vec![];
        if store.prepare("select 1 from local_runtime_message_row_migrations where session_id = ?")?.exists(name)? {
            let mut asked = store.prepare("select data_json, created_at_ms from local_runtime_message_rows where session_id = ? order by id")?;
            for row in asked.query_map(name, |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<f64>>(1)?)))? {
                let (data, at) = row?;
                said.push((serde_json::from_str(&data)?, at.unwrap_or_default()));
            }
        } else {
            let mut asked = store.prepare("select display_messages_json from local_runtime_messages where session_id = ?")?;
            for row in asked.query_map(name, |row| row.get::<_, String>(0))? {
                said.extend(serde_json::from_str::<Vec<Value>>(&row?)?.into_iter().map(|message| (message, 0.0)));
            }
        }
        let number = |value: &Value| value.as_f64().or_else(|| value.as_str()?.parse().ok()).filter(|at| *at != 0.0);
        let spoken = said.into_iter().filter(|(message, _)| is_spoken(message.text("role"))).map(|(message, at)| {
            let at = number(&at.into()).or_else(|| number(&message["timestamp"])).or_else(|| number(&message["created_at"])).unwrap_or_default();
            line(message.text("role"), &text_of(&message["msg_content"]), &clock(at))
        });
        Ok([head(&folder, &title)].into_iter().chain(spoken).collect())
    }
}
