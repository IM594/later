//! What was said in a conversation, read once and kept, so that a collection only reads what was said since.
use crate::agents::Agents;
use crate::system::private_file;
use crate::text::{first, hide, json, lines_between, strip};
use crate::{pattern, Result};
use rusqlite::{Connection, ErrorCode, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom};
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    /// `user`, `assistant`, `summary` of what came before, or `agent` for another agent that speaks.
    pub role: String,
    pub text: String,
    pub at: String,
}
#[derive(Default)]
pub struct Conversation {
    pub messages: Vec<Message>,
    pub folder: String,
}
impl Conversation {
    /// Adds what lies between two positions of the file.
    fn hear(&mut self, agents: &Agents, path: &str, start: u64, end: u64) -> Result<()> {
        let agent = agents.owner(path).ok_or_else(|| format!("later: no agent keeps {path}"))?;
        for said in agent.said(agents, path, lines_between(path, start, end)?)? {
            if self.folder.is_empty() {
                self.folder = said.folder;
            }
            let text = pattern!("(?s)<system-reminder>.*?</system-reminder>").replace_all(&said.text, "");
            let text = strip(&text);
            if said.role.is_empty() || text.is_empty() {
                continue;
            }
            let mut role = said.role;
            if role == "user" {
                if pattern!(r"^(<artifact-content-authored-by-others/>[^\n]*\n[^\n]*\n)?This session is being continued").is_match(text) {
                    role = "summary".into();
                } else if text.starts_with("<session-message") && first(text, 400).contains("initiator=\"agent\"") {
                    role = "agent".into();
                } else if pattern!(r"^\s*(<(task-notification|session-message|local-command|command-|system-reminder|handover)|# AGENTS\.md|Caveat:)")
                    .is_match(text)
                {
                    continue;
                }
            }
            self.messages.push(Message { role, text: hide(text), at: said.at });
        }
        Ok(())
    }
}
struct Kept {
    /// Which file it was, how long and when it was changed.
    stamp: (u64, u64, i64),
    seam: String,
    conversation: Conversation,
}

enum Store {
    Closed,
    Open(Connection),
    Broken,
}
/// Is told what went wrong.
pub type Tell = Box<dyn Fn(&str) + Send + Sync>;
/// Losing what is kept here costs time, never an item.
pub struct Conversations {
    path: String,
    store: Mutex<Store>,
    tell: Tell,
}

/// The last bytes before a position, or nothing where a line is still being written.
fn seam(path: &str, end: u64) -> Result<String> {
    let mut file = std::fs::File::open(path)?;
    file.seek(SeekFrom::Start(end.saturating_sub(4096)))?;
    let mut last = vec![];
    file.take(end.min(4096)).read_to_end(&mut last)?;
    Ok(if last.ends_with(b"\n") { Sha256::digest(&last).iter().map(|byte| format!("{byte:02x}")).collect() } else { String::new() })
}

impl Conversations {
    pub fn new(path: &str, tell: Tell) -> Conversations {
        Conversations { path: path.to_string(), store: Mutex::new(Store::Closed), tell }
    }

    fn open(&self) -> Result<Connection> {
        private_file(&self.path, false)?;
        let store = Connection::open(&self.path)?;
        store.busy_timeout(Duration::from_secs(5))?;
        store.execute_batch("pragma journal_mode=wal; pragma synchronous=normal; pragma secure_delete=on")?;
        let version: i64 = env!("LATER_READER").parse()?;
        if store.query_row("pragma user_version", [], |row| row.get::<_, i64>(0))? != version {
            store.execute_batch(&format!(
                "begin immediate; drop table if exists conversations; create table conversations (path text primary key, stamp text, seam text, folder text, messages text); \
                 pragma user_version={version}; commit"
            ))?;
        }
        Ok(store)
    }
    fn with<T>(&self, work: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Option<T> {
        let mut store = self.store.lock().unwrap();
        let done = match &*store {
            Store::Broken => return None,
            Store::Open(open) => work(open).map_err(Into::into),
            Store::Closed => self.open().and_then(|open| {
                let done = work(&open);
                *store = Store::Open(open);
                Ok(done?)
            }),
        };
        let error = match done {
            Ok(value) => return Some(value),
            Err(error) => error,
        };
        *store = Store::Broken;
        (self.tell)(&format!("cache: {error}"));
        let is_damaged = error
            .downcast_ref::<rusqlite::Error>()
            .and_then(rusqlite::Error::sqlite_error_code)
            .is_some_and(|code| matches!(code, ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt));
        if is_damaged {
            for end in ["", "-wal", "-shm"] {
                let _ = std::fs::remove_file(format!("{}{end}", self.path));
            }
        }
        None
    }

    fn get(&self, path: &str) -> Option<Kept> {
        let row = self.with(|store| {
            let row = |row: &rusqlite::Row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?));
            store.prepare_cached("select stamp, seam, folder, messages from conversations where path = ?")?.query_row([path], row).optional()
        })??;
        let messages =
            serde_json::from_str::<Vec<(String, String, String)>>(&row.3).ok()?.into_iter().map(|(role, text, at)| Message { role, text, at }).collect();
        Some(Kept { stamp: serde_json::from_str(&row.0).ok()?, seam: row.1, conversation: Conversation { messages, folder: row.2 } })
    }
    fn put(&self, path: &str, kept: &Kept) {
        let messages: Vec<Value> = kept.conversation.messages.iter().map(|message| json!([message.role, message.text, message.at])).collect();
        let words = (json(&kept.stamp), json(&messages));
        self.with(|store| {
            store.execute("insert or replace into conversations values (?, ?, ?, ?, ?)", (path, words.0, &kept.seam, &kept.conversation.folder, words.1))
        });
    }
    /// Forgets every conversation but these.
    pub fn keep(&self, is_kept: impl Fn(&str) -> bool) {
        self.with(|store| {
            let known = store.prepare("select path from conversations")?.query_map([], |row| row.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
            for path in known.iter().filter(|path| !is_kept(path)) {
                store.execute("delete from conversations where path = ?", [path])?;
            }
            Ok(())
        });
    }
    /// Leaves nothing readable of what was forgotten.
    pub fn shrink(&self) {
        self.with(|store| store.execute_batch("vacuum; pragma wal_checkpoint(truncate)"));
    }

    /// Reads the whole of a conversation without keeping it.
    pub fn read_once(agents: &Agents, path: &str) -> Result<Conversation> {
        let mut conversation = Conversation::default();
        conversation.hear(agents, path, 0, std::fs::metadata(path)?.len())?;
        Ok(conversation)
    }
    pub fn read(&self, agents: &Agents, path: &str) -> Result<Arc<Conversation>> {
        let about = std::fs::metadata(path)?;
        #[cfg(unix)]
        let file = std::os::unix::fs::MetadataExt::ino(&about);
        #[cfg(not(unix))]
        let file = 0;
        let stamp = (file, about.len(), about.modified()?.duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as i64);
        let (mut start, mut conversation) = (0, Conversation::default());
        if let Some(kept) = self.get(path) {
            if kept.stamp == stamp {
                return Ok(Arc::new(kept.conversation));
            }
            if !kept.seam.is_empty() && kept.stamp.0 == file && kept.stamp.1 <= about.len() && seam(path, kept.stamp.1)? == kept.seam {
                (start, conversation) = (kept.stamp.1, kept.conversation);
            }
        }
        conversation.hear(agents, path, start, about.len())?;
        // The folder can turn up later in another file.
        if conversation.folder.is_empty() {
            return Ok(Arc::new(conversation));
        }
        let kept = Kept { stamp, seam: if path.ends_with(".jsonl") { seam(path, about.len())? } else { String::new() }, conversation };
        self.put(path, &kept);
        Ok(Arc::new(kept.conversation))
    }
}
