//! The items: what they consist of, how they come in, change and go, and which one comes first.
use crate::dates::{as_date, as_moment, here_and_now, in_days, now, pin, reached, today};
use crate::text::{plain, Json};
use serde_json::{json, Map, Value};
use sha1::{Digest, Sha1};

pub fn is_open(item: &Value) -> bool {
    !item["done"].is_set()
}
pub fn entries<'a>(data: &'a Value, name: &str) -> impl Iterator<Item = &'a Value> {
    data[name].as_array().into_iter().flatten()
}
pub fn list<'a>(data: &'a mut Value, name: &str) -> &'a mut Vec<Value> {
    let list = &mut data[name];
    if !list.is_array() {
        *list = json!([]);
    }
    list.as_array_mut().unwrap()
}
fn place_of(data: &Value, name: &str, fits: impl Fn(&Value) -> bool) -> Option<usize> {
    entries(data, name).position(fits)
}
pub fn by_id<'a>(data: &'a Value, name: &str, id: &str) -> Option<&'a Value> {
    entries(data, name).find(|entry| entry.text("id") == id)
}
pub fn by_id_mut<'a>(data: &'a mut Value, name: &str, id: &str) -> Option<&'a mut Value> {
    list(data, name).iter_mut().find(|entry| entry.text("id") == id)
}
pub fn drop(item: &mut Value, name: &str) {
    if let Some(fields) = item.as_object_mut() {
        fields.shift_remove(name);
    }
}
/// Copies the fields that hold something.
fn take(from: &Value, names: &[&str]) -> Map<String, Value> {
    names.iter().filter(|name| from[**name].is_set()).map(|name| (name.to_string(), from[*name].clone())).collect()
}
fn update(item: &mut Value, change: Value) {
    if let (Some(item), Value::Object(change)) = (item.as_object_mut(), change) {
        item.extend(change);
    }
}
pub fn new_id(kind: char) -> String {
    format!("{kind}{}", &uuid::Uuid::new_v4().simple().to_string()[..8])
}
pub fn finish(item: &mut Value, by: &str) {
    update(item, json!({ "done": now(), "doneBy": by }));
}

/// From when it is of any use, and until when it must be done. A day on which something begins is easily taken for one on which it ends,
/// so whoever judges has the last word.
fn days(candidate: &Value, verdict: &Value) -> (Option<String>, Option<String>) {
    let when = candidate.text("when");
    if !when.is_empty() && as_moment(when).is_none() {
        return (None, as_date(if verdict["due"].is_set() { verdict.text("due") } else { candidate.text("due") }));
    }
    let mut start = as_moment(when).or_else(|| as_moment(verdict.text("start")));
    let is_a_start = start.is_some() && verdict["start"].is_set();
    let due = as_date(verdict.text("due")).or_else(|| as_date(candidate.text("due")).filter(|_| !is_a_start));
    // A deadline far ahead is of no use to anybody today.
    if let (Some(due), None) = (&due, &start) {
        if *due > in_days(14) {
            start = chrono::NaiveDate::parse_from_str(due, "%Y-%m-%d").ok().map(|day| (day - chrono::Days::new(7)).to_string());
        }
    }
    (start, due)
}
pub fn has_deadline(candidate: &Value, verdict: &Value) -> bool {
    days(candidate, verdict).1.is_some()
}

/// The condition with this name or id, which is made when there is none yet.
pub fn trigger_for(data: &mut Value, when: &str, check: &str) -> Option<String> {
    if when.is_empty() {
        return None;
    }
    if let Some(known) = entries(data, "triggers").find(|trigger| trigger.text("id") == when || plain(trigger.text("name")) == plain(when)) {
        return Some(known.text("id").to_string());
    }
    let id = format!("t{}", &hexed(&Sha1::digest(plain(when)))[..8]);
    let mut trigger = json!({ "id": id, "name": when });
    if !check.is_empty() {
        trigger["check"] = check.into();
    }
    list(data, "triggers").push(trigger);
    Some(id)
}
pub fn hexed(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn is_reply(candidate: &Value) -> bool {
    candidate["reply"].is_set() && candidate.text("kind") == "reply"
}
fn buttons(candidate: &Value) -> Value {
    let (mut made, or) = (vec![], |name: &str, other: &str| if candidate[name].is_set() { candidate[name].clone() } else { other.into() });
    if candidate["open"].is_set() {
        made.push(json!({ "label": or("open_label", "打开"), "do": "open", "with": candidate["open"] }));
    }
    if is_reply(candidate) {
        made.push(json!({ "label": or("yes", "可以"), "do": "reply", "with": candidate["reply"] }));
    } else if candidate["prompt"].is_set() || candidate["state"].is_set() {
        made.push(json!({ "label": "查看 prompt", "do": "copy" }));
    }
    let finished = if is_reply(candidate) || candidate["state"].is_set() { "已经做完了" } else { "做完了" };
    made.push(json!({ "label": or("did", finished), "do": "done" }));
    made.into()
}
fn sentence(candidate: &Value, verdict: &Value) -> String {
    [verdict.text("ask"), candidate.text("ask"), candidate.text("next")].into_iter().find(|text| !text.is_empty()).unwrap_or_default().to_string()
}

/// What was not taken in can still be found for a while.
pub fn refuse(data: &mut Value, candidate: &Value, verdict: &Value, key: Option<&str>, project: &str, by: &str) {
    let mut fields = take(candidate, &["title", "ask", "buttons", "stop", "next", "quote", "reply", "prompt", "due", "when", "kind", "gone"]);
    let more = json!({ "id": new_id('r'), "proj": project, "said": today(), "at": now(), "why": verdict["loss"], "key": key, "by": by });
    fields.extend(more.as_object().unwrap().clone());
    let (kept, mut screened): (Vec<_>, Vec<_>) = std::mem::take(list(data, "refused")).into_iter().partition(|refused| refused["mine"].is_set());
    screened.push(fields.into());
    let old = screened.len().saturating_sub(60);
    data["refused"] = kept.into_iter().chain(screened.into_iter().skip(old)).collect();
}

/// Takes an item in, unless the same one is there already.
pub fn insert(data: &mut Value, candidate: &Value, verdict: &Value, key: Option<&str>, project: &str, by: &str) -> Option<Value> {
    let title = plain(candidate.text("title"));
    if entries(data, "items").any(|item| is_open(item) && plain(item.text("title")) == title) {
        return None;
    }
    let (start, due) = days(candidate, verdict);
    let pinned = |text: &str| pin(text, here_and_now(), &[due.as_deref(), start.as_deref()]);
    let mut item = json!({
        "id": new_id('i'), "proj": project, "title": candidate["title"], "said": today(), "at": now(), "stop": pinned(candidate.text("stop")), "next": pinned(candidate.text("next")),
        "why": verdict["loss"], "key": key, "by": by, "kind": if is_reply(candidate) || candidate["state"].is_set() { "reply" } else { "do" },
        "ask": pinned(&sentence(candidate, verdict)), "buttons": buttons(candidate),
    });
    if verdict["quiet"].is_set() {
        item["quiet"] = true.into();
    }
    update(&mut item, take(candidate, &["quote", "reply", "prompt", "gone"]).into());
    settle_days(data, &mut item, candidate, verdict, start, due);
    list(data, "items").push(item.clone());
    Some(item)
}
fn settle_days(data: &mut Value, item: &mut Value, candidate: &Value, verdict: &Value, start: Option<String>, due: Option<String>) {
    if let Some(due) = due {
        item["due"] = due.into();
    }
    if verdict["urgent"].is_set() {
        item["urgent"] = true.into();
    }
    if let Some(start) = start.filter(|start| !reached(start)) {
        item["from"] = start.into();
    }
    if as_moment(candidate.text("when")).is_none() {
        if let Some(trigger) = trigger_for(data, candidate.text("when"), candidate.text("check")) {
            item["trigger"] = trigger.into();
        }
    }
}

/// The open item with this id, unless it waits for something the computer itself looks out for.
pub fn replaceable(data: &Value, id: &str) -> Option<String> {
    let is_unmet = |id: &str| entries(data, "triggers").any(|trigger| trigger.text("id") == id && trigger["check"].is_set() && !trigger["fired"].is_set());
    let item = by_id(data, "items", id).filter(|item| is_open(item) && !is_unmet(item.text("trigger")))?;
    Some(item.text("id").to_string())
}
/// Puts what is known now in place of what was. True when the item had to wait until now.
pub fn refresh(data: &mut Value, id: &str, candidate: &Value, verdict: &Value, key: Option<&str>) -> bool {
    let Some(mut item) = by_id(data, "items", id).cloned() else { return false };
    let is_waited = entries(data, "triggers").any(|trigger| !trigger["fired"].is_set() && trigger.text("id") == item.text("trigger"));
    let mut candidate = candidate.clone();
    if !is_reply(&candidate) && item["prompt"].is_set() && !candidate["prompt"].is_set() {
        candidate["prompt"] = item["prompt"].clone();
    }
    for name in ["reply", "prompt", "trigger", "quiet", "source", "heard", "checked", "said_date"] {
        drop(&mut item, name);
    }
    update(&mut item, take(&candidate, &["title", "stop", "next", "quote", "reply", "prompt", "gone"]).into());
    let (start, due) = days(&candidate, verdict);
    let pinned = |text: &str| pin(text, here_and_now(), &[due.as_deref(), start.as_deref()]);
    let change = json!({
        "stop": pinned(item.text("stop")), "next": pinned(item.text("next")), "ask": pinned(&sentence(&candidate, verdict)), "buttons": buttons(&candidate), "why": verdict["loss"],
        "kind": if is_reply(&candidate) { "reply" } else { "do" }, "key": key, "said": today(), "at": now(),
    });
    update(&mut item, change);
    if due.is_none() && verdict.get("due").is_some() {
        drop(&mut item, "due");
    }
    settle_days(data, &mut item, &candidate, verdict, start, due);
    let is_free = !item["trigger"].is_set() && !item["from"].is_set();
    if let Some(place) = by_id_mut(data, "items", id) {
        *place = item;
    }
    is_waited && is_free
}

/// Marks a condition as met; what waited for it is told.
pub fn fire(data: &mut Value, id: &str) -> Option<(String, String)> {
    let trigger = by_id_mut(data, "triggers", id).filter(|trigger| !trigger["fired"].is_set())?;
    trigger["fired"] = now().into();
    let name = trigger.text("name").to_string();
    let first = entries(data, "items").find(|item| is_open(item) && item.text("trigger") == id)?;
    Some((name, first.either(["ask", "next"]).to_string()))
}

/// The open items a user can do something about, what presses most first.
pub fn pressing(data: &Value) -> Vec<Value> {
    let is_fired = |id: &str| entries(data, "triggers").any(|trigger| trigger.text("id") == id && trigger["fired"].is_set());
    let (today, soon, lately) = (today(), in_days(3), in_days(-3));
    let rank = |item: &Value| {
        let (due, said) = (item.text("due").to_string(), item.text("said").to_string());
        if !due.is_empty() && due <= today {
            (0, due)
        } else if item["urgent"].is_set() {
            (1, said)
        } else if !due.is_empty() && due <= soon {
            (2, due)
        // What was put off until a day comes up on that day, and not at the end of the pile.
        } else if item.text("came") > lately.as_str() {
            (2, "9".to_string())
        } else if item.text("kind") == "reply" || item["trigger"].is_set() {
            (3, said)
        } else {
            (4, said)
        }
    };
    let is_ready =
        |item: &&Value| is_open(item) && !item["quiet"].is_set() && !item["from"].is_set() && (!item["trigger"].is_set() || is_fired(item.text("trigger")));
    let mut ready: Vec<_> = entries(data, "items").filter(is_ready).cloned().collect();
    ready.sort_by_key(rank);
    ready
}

/// A change from the app: fields of items, conditions met or not, items that should never have come, and refused ones that should have.
pub fn patch(data: &mut Value, change: &Value) {
    for item in list(data, "items") {
        for (name, value) in change["items"][item.text("id")].as_object().into_iter().flatten() {
            if value.is_null() {
                drop(item, name)
            } else {
                item[name] = value.clone()
            }
        }
    }
    for trigger in list(data, "triggers") {
        if let Some(is_met) = change["triggers"].get(trigger.text("id")) {
            if is_met.is_set() {
                trigger["fired"] = now().into()
            } else {
                drop(trigger, "fired")
            }
        }
    }
    for id in entries(change, "reject").filter_map(Value::as_str) {
        reject(data, id);
    }
    for id in entries(change, "rescue").filter_map(Value::as_str) {
        while let Some(place) = place_of(data, "refused", |item| item.text("id") == id) {
            let mut item = list(data, "refused").remove(place);
            if item["mine"].is_set() {
                let title = item["title"].clone();
                if let Some(place) = place_of(data, "rejected", |rejected| *rejected == title) {
                    list(data, "rejected").remove(place);
                }
            }
            let when = item.text("when").to_string();
            drop(&mut item, "mine");
            drop(&mut item, "when");
            if let Some(start) = as_moment(&when) {
                item["from"] = start.into();
            } else if let Some(trigger) = trigger_for(data, &when, "") {
                item["trigger"] = trigger.into();
            }
            if item["kind"].is_null() {
                item["kind"] = "do".into();
            }
            list(data, "items").push(item);
        }
    }
}
/// Takes an item out for good and remembers its title, so that nothing like it comes again.
pub fn reject(data: &mut Value, id: &str) {
    while let Some(place) = place_of(data, "items", |item| item.text("id") == id) {
        let mut item = list(data, "items").remove(place);
        let title = item["title"].clone();
        item["mine"] = true.into();
        list(data, "refused").push(item);
        list(data, "rejected").push(title);
    }
}
