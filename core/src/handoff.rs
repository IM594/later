//! Where an item comes from, and the prompt that hands it to an agent.
use crate::agents::{by_key, ALL};
use crate::conversations::Conversation;
use crate::dates::{days_in, exact, live, local, moments, pin, shown};
use crate::items::{by_id, entries, hexed};
use crate::later::Later;
use crate::system::changed;
use crate::text::{clip, clock, first, hide, json, Json};
use crate::{pattern, Result};
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

/// The words of a text, for telling what is about the same thing: Latin ones whole, Chinese ones in pairs of signs.
pub fn pieces(text: &str) -> HashSet<String> {
    let text = exact(text).to_lowercase();
    let mut found: HashSet<_> = pattern!("[a-z][a-z0-9_.-]{2,}").find_iter(&text).map(|word| word.as_str().to_string()).collect();
    for run in pattern!(r"[\u4e00-\u9fff]{2,}").find_iter(&text) {
        let ends: Vec<_> = run.as_str().char_indices().map(|(at, _)| at).chain([run.len()]).collect();
        found.extend(ends.windows(3).map(|pair| run.as_str()[pair[0]..pair[2]].to_string()));
    }
    found
}

/// Where a conversation can be found again: what it is called, what opened it, when it took place and where it is kept.
struct Origin {
    title: String,
    app: String,
    agent: &'static str,
    id: String,
    end: String,
    talk: Arc<Conversation>,
}
fn origin(later: &Later, key: &str, path: &str) -> Result<Origin> {
    let (source, id) = key.split_once(':').unwrap_or_default();
    let agent = by_key(source).ok_or_else(|| format!("later: no agent {source}"))?;
    let (talk, known) = (later.read(path)?, agent.title(&later.agents, path)?);
    let last = talk.messages.iter().rfind(|message| !message.at.is_empty()).map_or(clock(changed(path)? * 1000.0), |message| message.at.clone());
    let asked = talk.messages.iter().find(|message| message.role == "user").map_or("", |message| &message.text);
    let title = if known.title.is_empty() { asked } else { &known.title };
    let title = first(&hide(&title.split_whitespace().collect::<Vec<_>>().join(" ")), 60).to_string();
    Ok(Origin { title, app: known.app, agent: agent.about().name, id: id.to_string(), end: shown(&last), talk })
}

/// Notes at an item which conversation it comes from and which words its date.
pub fn trace(later: &Later, item: &mut Value, files: &BTreeMap<String, String>) {
    let Some(path) = files.get(item.text("key")) else { return };
    if item.get("said_date").is_none() {
        match later.read(path) {
            Ok(talk) => {
                if let Some(words) = dated_words(item, &talk) {
                    item["said_date"] = words;
                }
            }
            Err(error) => later.log_failure(&format!("date: {error}")),
        }
    }
    if item["source"].is_set() {
        return;
    }
    match origin(later, item.text("key"), path) {
        Ok(found) => {
            let is_before = |at: &str| !at.is_empty() && first(at, 19) <= first(item.text("at"), 19);
            let at = found.talk.messages.iter().rfind(|message| is_before(&message.at)).map_or(found.end.clone(), |message| shown(&message.at));
            item["source"] = json!({ "title": found.title, "app": if found.app.is_empty() { found.agent } else { &found.app }, "at": first(&at, 10) });
        }
        Err(error) => later.log_failure(&format!("origin: {error}")),
    }
}

/// The words a date comes from, whichever way it was put: “31 号”, “12-31” or “后天” said two days before.
pub fn dated_words(item: &Value, talk: &Conversation) -> Option<Value> {
    let dates: HashSet<&str> = if item["due"].is_set() { [item.text("due")].into() } else { days_in(item.text("ask")).collect() };
    if dates.is_empty() {
        return None;
    }
    let words = ["title", "ask", "next", "stop"].map(|name| item.text(name)).join(" ");
    let own = pieces(&moments().replace_all(&words, ""));
    let mut best: Option<((usize, bool, &str), &str)> = None;
    for message in talk.messages.iter().filter(|message| matches!(message.role.as_str(), "user" | "assistant")) {
        if !message.at.is_empty() && first(&message.at, 19) > first(item.text("at"), 19) {
            continue;
        }
        let base = local(&message.at).unwrap_or_else(crate::dates::here_and_now);
        for sentence in message.text.split_inclusive(['。', '！', '？', '\n']) {
            // A sentence with the same date about something else proves nothing.
            let shared = || own.intersection(&pieces(sentence)).count();
            if crate::text::strip(sentence).chars().count() <= 5 || !days_in(&pin(sentence, base, &[])).any(|day| dates.contains(day)) {
                continue;
            }
            let rank = (shared(), message.role == "user", message.at.as_str());
            if rank.0 > 1 && best.as_ref().is_none_or(|(before, _)| rank > *before) {
                best = Some((rank, sentence));
            }
        }
    }
    let Some(((_, is_own, at), sentence)) = best else { return Some(json!({ "text": "" })) };
    let text = pattern!(r"[*`#>]+|^\s*[-|]\s*").replace_all(sentence, "");
    Some(json!({ "text": first(crate::text::strip(&text), 120), "by": if is_own { "你" } else { "Agent" }, "at": first(&shown(at), 10) }))
}

/// What a brief was written from; once that has changed it no longer holds.
pub fn basis(item: &Value) -> String {
    hexed(&Sha1::digest(json(&json!([item["title"], item["stop"], item["next"], item["due"]]))))[..12].to_string()
}
/// The prompt for an item, if there is one that still holds.
pub fn brief_of(item: &Value) -> Option<String> {
    let brief = &item["brief"];
    if brief["text"].is_set() && brief.text("of") == basis(item) {
        return Some(brief.text("text").to_string());
    }
    // What an agent wrote itself holds until the user has changed the item.
    let is_changed = entries(item, "told").any(|told| told.text("did") == "changed");
    (!is_changed && item["prompt"].is_set()).then(|| item.text("prompt").to_string())
}

/// Everything a new agent needs for an item. `decision` is what pressing the button stands for.
pub fn handoff(later: &Later, id: &str, decision: &str) -> Result<String> {
    let data = later.items()?;
    let item = by_id(&data, "items", id).or_else(|| by_id(&data, "refused", id)).ok_or("later: no such item")?;
    let mut text: Vec<String> = vec![];
    // It comes first, where it is seen before it is copied.
    if !decision.is_empty() {
        text.extend([format!("我的决定：{decision}"), String::new()]);
    }
    if let Some(brief) = brief_of(item) {
        text.push(brief);
    } else {
        text.extend([live_exact(item, "next"), String::new(), format!("现在的情况：{}", live_exact(item, "stop"))]);
        if item["due"].is_set() {
            text.extend([String::new(), format!("最晚 {} 前完成。", item.text("due"))]);
        }
        if item["told"].is_set() {
            text.extend([String::new(), "我补充过：".into()]);
            text.extend(entries(item, "told").map(|told| format!("- {}", told.text("text"))));
        }
        text.extend([String::new(), "提交、付款、对外发布和回消息这类要我本人做的，先准备好，再告诉我怎么做。".into()]);
    }
    let files = later.files(&ALL);
    if let Some(path) = files.get(item.text("key")) {
        let found = origin(later, item.text("key"), path)?;
        text.extend([
            String::new(),
            "---".into(),
            format!("之前的对话：{}“{}”，Session ID {}", found.agent, clip(&found.title, 40), found.id),
            format!("对话记录：{path}"),
        ]);
        if !found.talk.folder.is_empty() {
            text.push(format!("项目文件夹：{}", found.talk.folder));
        }
        text.extend([String::new(), "先核对现在的状态再动手，拿不准的去对话记录里查，那次对话里的其他事不用管。".into()]);
    } else {
        text.extend([String::new(), "---".into(), "先核对现在的状态再动手。".into()]);
    }
    text.push(last_words(id));
    Ok(text.join("\n"))
}
fn last_words(id: &str) -> String {
    format!("全部做完后运行 `later done {id}`。")
}
/// Whether somebody pasted the prompt of this item.
pub fn is_handed_over(text: &str, id: &str) -> bool {
    text.contains(&last_words(id))
}
fn live_exact(item: &Value, name: &str) -> String {
    exact(item.text(name))
}
/// The one sentence an item is shown with.
pub fn sentence(item: &Value) -> String {
    live(item.either(["ask", "next"]))
}
