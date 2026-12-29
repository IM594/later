//! Everything a model is asked and what it answered, word for word, for the user to look into. It stays on this computer and goes after a week.
use crate::ask::Purpose;
use crate::later::Later;
use crate::system::{changed, private_file, seconds};
use crate::text::clip;
use crate::Result;
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};
use std::time::Duration;

fn open(later: &Later) -> Result<Connection> {
    let path = later.path("sent.db");
    crate::system::make_private_folder(&later.agents.computer.root)?;
    private_file(&path, false)?;
    let store = Connection::open(path)?;
    store.busy_timeout(Duration::from_secs(5))?;
    store.execute_batch(
        "pragma journal_mode=wal; pragma secure_delete=on; create table if not exists sent \
         (id integer primary key, at real, engine text, model text, what text, about text, came text, rules text, text text, answer text)",
    )?;
    store.execute("delete from sent where at < ?", [seconds() - 7.0 * 86400.0])?;
    Ok(store)
}

/// Puts a question on record; that this fails must not cost the answer.
#[allow(clippy::too_many_arguments)]
pub fn remember(later: &Later, engine: &str, model: &str, purpose: &Purpose, came: &str, rules: &str, text: &str, answer: &str) {
    let model = model.split('@').next();
    let row = (seconds(), engine, model, purpose.what, clip(purpose.about, 120), came, rules, text, answer);
    let words = "insert into sent (at, engine, model, what, about, came, rules, text, answer) values (?, ?, ?, ?, ?, ?, ?, ?, ?)";
    if let Err(error) = open(later).and_then(|store| Ok(store.execute(words, row)?)) {
        later.log_failure(&format!("sent: {error}"));
    }
}

/// Every question of the last week, without its words.
pub fn all(later: &Later) -> Result<Value> {
    let store = open(later)?;
    let row = |row: &rusqlite::Row| {
        let text = |at: usize| row.get::<_, Option<String>>(at);
        Ok(
            json!({ "id": row.get::<_, i64>(0)?, "at": row.get::<_, f64>(1)?, "engine": text(2)?, "model": text(3)?, "what": text(4)?, "about": text(5)?, "came": text(6)? }),
        )
    };
    let entries = store
        .prepare("select id, at, engine, model, what, about, came from sent order by id desc")?
        .query_map([], row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(store);
    let kept =
        ["sent.db", "sent.db-wal", "conversations.db", "conversations.db-wal"].map(|name| std::fs::metadata(later.path(name)).map_or(0, |about| about.len()));
    let looked = changed(&later.path("collected")).ok().filter(|_| later.engine().is_some());
    Ok(json!({ "looked": looked, "size": kept.iter().sum::<u64>(), "entries": entries }))
}
/// One question in full.
pub fn one(later: &Later, id: i64) -> Result<Value> {
    let row = |row: &rusqlite::Row| {
        let text = |at: usize| row.get::<_, Option<String>>(at);
        Ok(json!({ "rules": text(0)?, "text": text(1)?, "answer": text(2)? }))
    };
    let found = open(later)?.query_row("select rules, text, answer from sent where id = ?", [id], row).optional()?;
    found.ok_or("later: no such record".into())
}
pub fn clear(later: &Later) -> Result<()> {
    Ok(open(later)?.execute_batch("delete from sent; vacuum; pragma wal_checkpoint(truncate)")?)
}
