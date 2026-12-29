//! Looks through what has been said since the last time, and brings up what is due.
mod briefs;
mod find;
mod left;
mod notices;
mod review;

use crate::agents::by_key;
use crate::config::write;
use crate::conversations::{Conversations, Message};
use crate::dates::{in_days, now, reached, today};
use crate::handoff::trace;
use crate::items::{by_id, by_id_mut, drop, entries, finish, fire, insert, is_open, list, pressing, refresh, refuse, replaceable};
use crate::judge::{confirm, judge, Claim};
use crate::later::Later;
use crate::system::{changed, exists, is_met, make_private_folder, seconds};
use crate::text::{clip, first, read, Json};
use crate::{doubao, Result};
use chrono::Timelike;
use find::Seen;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub use briefs::write_briefs;
pub use review::{everything_said, mentions};

/// A conversation is looked at once it has been quiet for this long.
const IDLE: f64 = 30.0 * 60.0;
/// How far back a conversation can still matter.
const LEFT_UNTIL: f64 = 14.0 * 86400.0;
/// Only what is younger is read when an agent is seen for the first time.
const RECENT: f64 = 21.0 * 86400.0;
const AT_ONCE: usize = 6;

/// Does the same with every entry, some at a time, and keeps their order.
fn in_parallel<T: Sync, R: Send>(limit: usize, entries: &[T], work: impl Fn(&T) -> Result<R> + Sync) -> Vec<Result<R>> {
    let (next, done) = (AtomicUsize::new(0), Mutex::new(vec![]));
    std::thread::scope(|scope| {
        for _ in 0..limit.min(entries.len()) {
            scope.spawn(|| {
                while let Some((n, entry)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|n| Some((n, entries.get(n)?))) {
                    let result = work(entry);
                    done.lock().unwrap().push((n, result));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|(n, _)| *n);
    done.into_iter().map(|(_, result)| result).collect()
}
/// Whether a conversation begins with words the user does not want looked at, or is one of Later's own.
fn is_skipped(later: &Later, opening: &str) -> bool {
    opening.starts_with(doubao::MARKER) || later.config.texts("skip_openings").iter().any(|skipped| opening.starts_with(skipped.as_str()))
}
fn is_young(path: &str) -> bool {
    changed(path).is_ok_and(|at| seconds() - at < LEFT_UNTIL + 86400.0)
}
/// What the user knows a conversation by.
fn called(later: &Later, key: &str, path: Option<&str>, messages: &[Message]) -> String {
    let (source, id) = key.split_once(':').unwrap_or_default();
    let Some(agent) = by_key(source) else { return String::new() };
    let path = path.map(str::to_string).or_else(|| later.agents.files(agent).remove(id));
    let title = path.and_then(|path| agent.title(&later.agents, &path).ok()).unwrap_or_default().title;
    let asked = messages.iter().find(|message| message.role == "user").map_or("", |message| &message.text);
    format!("{} · {}", agent.about().name, if title.is_empty() { clip(asked, 40) } else { title })
}

/// Whether the command should end as one that failed.
pub fn collect(later: &Later) -> Result<bool> {
    make_private_folder(&later.agents.computer.root)?;
    let path = later.path("failures.json");
    *later.end.lock().unwrap() = Some(Instant::now() + Duration::from_secs(420));
    if let Err(error) = collect_once(later) {
        let failures = read(&path)?.as_i64().unwrap_or(0) + 1;
        write(&path, &failures.into())?;
        later.log(json!({ "kind": "failure", "error": first(&error.to_string(), 500) }));
        println!("failed {failures} times in a row: {error}");
        // A scheduler may report every failed run, so only the third hour of failures counts as one.
        return Ok(failures == 18);
    }
    write(&path, &0.into())?;
    File::create(later.path("collected"))?;
    Ok(false)
}

type Files = BTreeMap<String, String>;
fn source(key: &str) -> &str {
    key.split(':').next().unwrap_or_default()
}

/// The conversations of all agents that are read, fetched or copied first where that is needed.
fn find_files(later: &Later) -> Result<Files> {
    doubao::keep_fetched(later);
    let agents = later.read_agents();
    let cursors = read(&later.path("cursors.json"))?;
    let known: HashSet<_> = cursors.as_object().into_iter().flatten().map(|(key, _)| source(key)).collect();
    if agents.iter().any(|agent| known.contains(agent.about().key) && later.agents.is_empty(*agent)) {
        later.agents.look_again();
    }
    let data = later.items()?;
    let waited: Vec<_> = entries(&data, "items").filter(|item| is_open(item)).filter_map(|item| item.text("key").split_once(':')).collect();
    for agent in &agents {
        let keep: Vec<_> = waited.iter().filter(|(key, _)| *key == agent.about().key).map(|(_, id)| id.to_string()).collect();
        if let Err(error) = later.agents.refresh(*agent, &keep) {
            later.log_failure(&format!("{}: {error}", agent.about().key));
        }
    }
    Ok(later.files(&agents))
}

/// How far every conversation has been looked at. One that is seen for the first time starts from now.
fn find_cursors(later: &Later, files: &Files) -> Result<Value> {
    let path = later.path("cursors.json");
    let count = |path: &str| -> Result<usize> { Ok(if seconds() - changed(path)? < RECENT { later.read(path)?.messages.len() } else { 0 }) };
    let sources: Value = json!({ "known": later.read_agents().iter().map(|agent| agent.about().key).collect::<Vec<_>>() });
    let mut cursors = read(&path)?;
    if cursors.is_null() {
        cursors = json!({});
        for (key, path) in files {
            cursors[key] = json!({ "m": changed(path)?, "n": count(path)? });
        }
        cursors["sources"] = sources.clone();
        write(&path, &cursors)?;
        println!("baseline set for {} sessions", files.len() + 1);
    }
    // So does a source that is switched on again, and an old conversation that turns up in a folder nobody had looked in.
    let before = changed(&path)? - 2.0 * 86400.0;
    let is_known = |key: &str| entries(&cursors["sources"], "known").any(|known| known == source(key));
    let is_new = |key: &str, path: &str| !is_known(key) || cursors.get(key).is_none() && changed(path).is_ok_and(|at| at < before);
    let new: Vec<_> = files.iter().filter(|(key, path)| is_new(key, path)).collect();
    let counts = in_parallel(4, &new, |(_, path)| Ok((changed(path)?, Conversations::read_once(&later.agents, path)?.messages.len())));
    for ((key, _), count) in new.iter().zip(counts) {
        let (at, count) = count?;
        cursors[*key] = json!({ "m": at, "n": count, "left": count });
    }
    cursors["sources"] = sources;
    Ok(cursors)
}

/// An item that waited for an answer is over once the user has given one.
fn settle_replies(later: &Later, files: &Files) -> Result<()> {
    let (data, mut answered) = (later.items()?, vec![]);
    for item in entries(&data, "items").filter(|item| is_open(item) && item.text("kind") == "reply") {
        let Some(path) = files.get(item.text("key")) else { continue };
        if later.read(path)?.messages.iter().any(|message| message.role == "user" && first(&message.at, 19) > first(item.text("at"), 19)) {
            answered.push(item.text("id"));
        }
    }
    if answered.is_empty() {
        return Ok(());
    }
    later.change(|data| {
        for item in list(data, "items").iter_mut().filter(|item| is_open(item) && answered.contains(&item.text("id"))) {
            finish(item, "你已经回过了");
            later.log(json!({ "kind": "answered", "title": item["title"] }));
        }
        Ok(())
    })
}

/// Agents used in the last two weeks whose conversations are gone or no longer make sense; nothing may be missed in silence.
fn unread_agents(later: &Later, files: &Files, cursors: &Value) -> Result<Vec<Value>> {
    let (mut unread, quiet) = (vec![], seconds() - LEFT_UNTIL);
    for agent in later.read_agents() {
        let about = agent.about();
        let newest =
            cursors.as_object().into_iter().flatten().filter(|(key, _)| source(key) == about.key).map(|(_, seen)| seen.number("m")).fold(0.0, f64::max);
        if newest < quiet {
            continue;
        }
        if later.agents.is_empty(agent) {
            unread.push(json!({ "key": about.key, "name": about.name, "why": "missing" }));
            continue;
        }
        let at = |path: &str| changed(path).unwrap_or_default();
        let mut recent: Vec<_> = files
            .iter()
            .filter(|(key, path)| source(key) == about.key && at(path) > quiet && std::fs::metadata(path).is_ok_and(|about| about.len() > 2000))
            .map(|(_, path)| path)
            .collect();
        recent.sort_by(|one, other| at(one).total_cmp(&at(other)));
        let recent = &recent[recent.len().saturating_sub(5)..];
        let mut makes_sense = recent.len() < 3;
        for path in recent {
            let talk = later.read(path)?;
            makes_sense |= ["user", "assistant"].iter().all(|role| talk.messages.iter().any(|message| message.role == *role));
        }
        if !makes_sense {
            unread.push(json!({ "key": about.key, "name": about.name, "why": "unreadable" }));
        }
    }
    Ok(unread)
}

/// Something the user is told: a few words, and the sentence of the item.
type Notice = (String, String);
fn told(title: &str, item: &Value) -> Notice {
    (title.to_string(), item.either(["ask", "next"]).to_string())
}

/// What was found and holds goes into the items; the rest is kept aside.
fn take_in(later: &Later, data: &mut Value, results: &BTreeMap<String, Option<Seen>>, judged: &[(String, Value, Value)], claims: &[Claim]) -> Vec<Notice> {
    const BY: &str = "自动收集";
    let mut notices = vec![];
    for (key, candidate, verdict) in judged {
        let (title, is_kept) = (&candidate["title"], verdict["keep"].is_set());
        let project = results.get(key).and_then(Option::as_ref).map_or("", |seen| &seen.project);
        if let Some(old) = replaceable(data, verdict.text("same")).filter(|_| is_kept) {
            let was = by_id(data, "items", &old).map_or("", |item| item.either(["ask", "title"])).to_string();
            later.log(json!({ "kind": "refreshed", "title": title, "was": was, "session": key }));
            if refresh(data, &old, candidate, verdict, Some(key)) {
                notices.extend(by_id(data, "items", &old).map(|item| told("可以动了", item)));
            }
            continue;
        }
        let kept = if is_kept { insert(data, candidate, verdict, Some(key), project, BY) } else { None };
        notices.extend(
            kept.iter().filter(|item| item["urgent"].is_set() && !item["from"].is_set() && !item["trigger"].is_set()).map(|item| told("要尽快处理", item)),
        );
        if !is_kept {
            refuse(data, candidate, verdict, Some(key), project, BY);
        }
        later.log(json!({ "kind": if kept.is_some() { "kept" } else { "refused" }, "title": title, "loss": verdict["loss"], "session": key }));
    }
    for claim in claims {
        if claim.kind == "done" {
            if let Some(item) = by_id_mut(data, "items", &claim.id).filter(|item| is_open(item)) {
                finish(item, "对话里说做完了");
                item["doneQuote"] = claim.quote.clone().into();
            }
        } else if by_id(data, "triggers", &claim.id).is_some_and(|trigger| !trigger["check"].is_set()) {
            notices.extend(fire(data, &claim.id));
        }
    }
    notices
}

/// Checks what the computer can see for itself, and brings up what has come due.
fn look_around(later: &Later, data: &mut Value, failures: &mut Vec<String>) -> Vec<Notice> {
    let mut notices = vec![];
    let watched = |trigger: &&Value| trigger["check"].is_set() && !trigger["fired"].is_set();
    let checks: Vec<_> = entries(data, "triggers").filter(watched).map(|trigger| ["id", "name", "check"].map(|name| trigger.text(name).to_string())).collect();
    for [id, name, check] in checks {
        match is_met(&check) {
            Ok(true) => {
                notices.extend(fire(data, &id));
                later.log(json!({ "kind": "fired", "title": name }));
            }
            Ok(false) => {}
            Err(error) => failures.push(format!("later: condition check failed: {error}")),
        }
    }
    for item in list(data, "items").iter_mut().filter(|item| is_open(item) && item["gone"].is_set()) {
        match is_met(item.text("gone")) {
            Ok(true) => {
                finish(item, "查到已经好了");
                later.log(json!({ "kind": "gone", "title": item["title"] }));
            }
            Ok(false) => {}
            Err(error) => failures.push(format!("later: item check failed: {error}")),
        }
    }
    for item in list(data, "items").iter_mut().filter(|item| is_open(item) && item["from"].is_set() && reached(item.text("from"))) {
        drop(item, "from");
        item["at"] = now().into();
        item["came"] = today().into();
        notices.push(told("到时候了", item));
    }
    let used: HashSet<_> = entries(data, "items").filter(|item| is_open(item)).map(|item| item.text("trigger").to_string()).collect();
    list(data, "triggers").retain(|trigger| used.contains(trigger.text("id")));
    if data.text("reminded") != today() && chrono::Local::now().hour() >= 10 {
        data["reminded"] = today().into();
        // Calling somebody for what can wait costs more than it saves.
        let is_near = |item: &&Value| item["urgent"].is_set() || item["due"].is_set() && item.text("due") <= in_days(2).as_str();
        notices.extend(pressing(data).first().filter(is_near).map(|item| told("今天先做这件", item)));
    }
    notices
}

fn collect_once(later: &Later) -> Result<()> {
    let lock = File::create(later.path("cursors.json.lock"))?;
    if lock.try_lock().is_err() {
        println!("already running");
        return Ok(());
    }
    let (mut failures, mut files, mut cursors, mut due) = (vec![], Files::new(), Value::Null, vec![]);
    if later.engine().is_some() {
        files = find_files(later)?;
        cursors = find_cursors(later, &files)?;
        settle_replies(later, &files)?;
        for (key, path) in &files {
            let at = changed(path)?;
            if cursors[key]["m"].as_f64() != Some(at) && seconds() - at > IDLE {
                due.push((at, key, path));
            }
        }
        due.sort_by(|one, other| one.0.total_cmp(&other.0));
        due.truncate(AT_ONCE);
    }
    let data = later.items()?;
    let looks = in_parallel(3, &due, |(_, key, path)| find::examine(later, key, path, cursors[key]["n"].as_u64().unwrap_or(0) as usize, &data));
    let mut results = BTreeMap::new();
    for ((_, key, _), look) in due.iter().zip(looks) {
        match look {
            Ok(seen) => {
                results.insert(key.to_string(), seen);
            }
            Err(error) => failures.push(error.to_string()),
        }
    }
    // In the order in which they were last spoken in.
    let seen: Vec<_> = due.iter().filter_map(|(_, key, _)| Some((*key, results.get(*key)?.as_ref()?))).collect();
    let pairs: Vec<_> = seen.iter().flat_map(|(key, seen)| seen.add.iter().map(|one| (key.to_string(), one.clone()))).collect();
    let claims: Vec<_> = seen.iter().flat_map(|(_, seen)| seen.claims.clone()).collect();
    // Whatever happens to the model, reminders that are due still go out; the conversations are looked at again next time.
    let decided =
        judge(later, &pairs.iter().map(|(_, one)| one.clone()).collect::<Vec<_>>(), &data).and_then(|verdicts| Ok((verdicts, confirm(later, claims, &data)?)));
    let (verdicts, claims) = decided.unwrap_or_else(|error| {
        failures.push(error.to_string());
        results.clear();
        (vec![], vec![])
    });
    let judged: Vec<_> = pairs.into_iter().zip(verdicts).map(|((key, one), verdict)| (key, one, verdict)).collect();
    let mut notices = later.change(|data| {
        let mut notices = take_in(later, data, &results, &judged, &claims);
        notices.extend(look_around(later, data, &mut failures));
        Ok(notices)
    })?;
    for (at, key, _) in &due {
        let Some(seen) = results.get(*key) else { continue };
        cursors[*key]["m"] = (*at).into();
        cursors[*key]["n"] = seen.as_ref().map_or(cursors[*key]["n"].as_u64().unwrap_or(0), |seen| seen.count as u64).into();
    }
    let mut unread = vec![];
    if later.engine().is_some() {
        write(&later.path("cursors.json"), &cursors)?;
        type Step = fn(&Later, &Files, &mut Value) -> Result<()>;
        let steps: [(&str, Step); 3] =
            [("unanswered check", left::review), ("review", review::review), ("writing a brief", |later, files, _| write_briefs(later, files, None))];
        for (name, step) in steps {
            if later.left() < Duration::from_secs(120) {
                println!("{name} left for the next time");
            } else if let Err(error) = step(later, &files, &mut cursors) {
                failures.push(format!("later: {name} failed: {error}"));
            }
        }
        unread = unread_agents(later, &files, &cursors).unwrap_or_else(|error| {
            failures.push(format!("later: agents check failed: {error}"));
            vec![]
        });
    }
    later.change(|data| {
        list(data, "notices").extend(notices.drain(..).map(|(title, body)| json!({ "title": title, "body": body, "since": seconds() })));
        for item in list(data, "items").iter_mut().filter(|item| is_open(item)) {
            trace(later, item, &files);
        }
        notices::deliver(later, data, &files)?;
        data["unread"] = unread.into();
        let trouble = *later.trouble.lock().unwrap();
        if trouble.is_some() || later.engine().is_none() {
            let named = later.engine().zip(trouble.filter(|why| !why.is_empty()));
            data["trouble"] = named.map_or(Value::Null, |(engine, why)| json!({ "name": engine.about().name, "why": why }));
        }
        Ok(())
    })?;
    if later.engine().is_some() {
        let data = later.items()?;
        let waited: HashSet<_> = entries(&data, "items").filter(|item| is_open(item)).map(|item| item.text("key")).collect();
        let kept: HashSet<_> =
            files.iter().filter(|(key, path)| waited.contains(key.as_str()) || exists(path) && is_young(path)).map(|(_, path)| path.as_str()).collect();
        later.talks.keep(|path| kept.contains(path));
    }
    doubao::tidy(later);
    println!(
        "checked {}, candidates {}, kept {}, failed {}",
        results.len(),
        judged.len(),
        judged.iter().filter(|(_, _, verdict)| verdict["keep"].is_set()).count(),
        failures.len()
    );
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n").into())
    }
}
