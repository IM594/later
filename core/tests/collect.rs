//! Whole collections, with a model played by a small local server.
mod home;
use home::{home, Home};
use later_core::dates::in_days;
use later_core::system::{seconds, set_changed};
use later_core::text::clock;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

/// What the server is to say, and what it has heard.
struct Script {
    status: u16,
    is_judging: bool,
    told: Value,
    verdict: Value,
    followed: Value,
    heard: Vec<Heard>,
}
#[derive(Clone)]
struct Heard {
    model: String,
    key: Option<String>,
    text: String,
}
struct Model {
    address: String,
    script: Arc<Mutex<Script>>,
}
impl Model {
    fn start() -> Model {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let script = Arc::new(Mutex::new(Script {
            status: 200,
            is_judging: true,
            told: json!({}),
            verdict: json!({}),
            followed: json!({ "quote": null, "settled": false }),
            heard: vec![],
        }));
        let shared = script.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let script = shared.clone();
                std::thread::spawn(move || answer(stream, &script));
            }
        });
        Model { address, script }
    }
    fn set(&self, change: impl FnOnce(&mut Script)) {
        change(&mut self.script.lock().unwrap());
    }
    fn heard(&self) -> Vec<Heard> {
        self.script.lock().unwrap().heard.clone()
    }
    fn last(&self) -> String {
        self.heard().last().unwrap().text.clone()
    }
    fn forget(&self) {
        self.set(|script| script.heard.clear());
    }
}
fn answer(mut stream: TcpStream, script: &Mutex<Script>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut lines = vec![];
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
            break;
        }
        lines.push(line.trim().to_string());
    }
    let header =
        |name: &str| lines.iter().find_map(|line| line.split_once(": ").filter(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value.to_string()));
    let mut body = vec![0; header("content-length").and_then(|length| length.parse().ok()).unwrap_or(0)];
    reader.read_exact(&mut body).unwrap();
    let asked: Value = serde_json::from_slice(&body).unwrap();
    let text = asked["messages"][1]["content"].as_str().unwrap().to_string();
    let mut script = script.lock().unwrap();
    let mut status = if lines[0].contains(" /v1/chat/completions ") { script.status } else { 404 };
    let with = |mut base: Value, more: &Value| {
        base.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        base
    };
    let said = if text.contains("\"word\"") {
        json!({ "word": "好" })
    } else if text.contains("\"required\": [\"text\"]") {
        json!({ "text": "把周报发给组里。" })
    } else if text.contains("\"keep_button\"") {
        with(json!({ "reply": "好", "title": null, "ask": null, "stop": null, "next": null, "due": null, "when": null, "keep_button": true }), &script.told)
    } else if text.contains("\"verdicts\"") {
        if !script.is_judging {
            status = 429;
        }
        let verdict =
            json!({ "n": 0, "loss": "会晚", "keep": true, "urgent": false, "ask": "周报写好了。发出去吗？", "same": null, "start": null, "due": null });
        json!({ "verdicts": [with(verdict, &script.verdict)] })
    } else if text.contains("之后在对话里说的") {
        script.followed.clone()
    } else if text.contains("\"add\"") {
        let add = json!({ "title": "发周报", "ask": "周报写好了。发吗？", "yes": null, "stop": "写好了", "next": "发周报", "kind": "do", "why": "会晚", "quote": "周报我写好了", "due": null, "when": null, "reply": null });
        json!({ "add": if text.contains("周报我写好了") || text.contains("报销单填好了") { json!([add]) } else { json!([]) }, "done": [], "fired": [] })
    } else {
        json!({ "state": "none", "title": null, "stop": null, "ask": null, "yes": null, "reply": null, "loss": null, "due": null, "words": [], "quote": null, "settled": false })
    };
    script.heard.push(Heard { model: asked["model"].as_str().unwrap().to_string(), key: header("authorization"), text });
    let said = if status == 200 {
        json!({ "choices": [{ "message": { "content": format!("<think>{{想}}</think>```json\n{said}\n```") } }] })
    } else {
        json!({ "error": { "message": "no" } })
    }
    .to_string();
    let _ = write!(stream, "HTTP/1.1 {status} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}", said.len());
}

const REPORT: &str = "周报我写好了，就等你发出去。";
trait Talks {
    fn talk(&self, name: &str, said: &[(&str, &str)], ago: f64);
    fn collect(&self) -> String;
    fn titles(&self) -> Vec<String>;
    fn change_item(&self, place: usize, change: Value);
    fn sent(&self) -> Value;
}
impl Talks for Home {
    fn talk(&self, name: &str, said: &[(&str, &str)], ago: f64) {
        let place = format!(".claude/projects/work/{name}.jsonl");
        let (path, at) = (format!("{}/{place}", self.path), clock((seconds() - ago) * 1000.0));
        let line = |(role, text): &(&str, &str)| {
            json!({ "type": role, "message": { "content": text }, "timestamp": at, "cwd": "/Users/someone/work" }).to_string() + "\n"
        };
        self.write(&place, &(std::fs::read_to_string(&path).unwrap_or_default() + &said.iter().map(line).collect::<String>()));
        set_changed(&path, (seconds() - ago).floor()).unwrap();
    }
    fn collect(&self) -> String {
        self.say(&["collect"])
    }
    fn titles(&self) -> Vec<String> {
        self.items().iter().map(|item| item["title"].as_str().unwrap().to_string()).collect()
    }
    fn change_item(&self, place: usize, change: Value) {
        let id = self.items()[place]["id"].as_str().unwrap().to_string();
        assert_eq!(self.run(&["patch"], json!({ "items": { id: change } })).0, 0);
    }
    fn sent(&self) -> Value {
        serde_json::from_str(&self.say(&["sent"])).unwrap()
    }
}
/// A home in which the app is said to show reminders itself, at any hour, so that none reaches the real screen.
fn watched_home() -> Home {
    let home = home();
    std::fs::write(format!("{}/banners.pid", home.root), std::process::id().to_string()).unwrap();
    std::fs::write(format!("{}/config.json", home.root), "{\"quiet\": [24, 0]}").unwrap();
    home.write("shell", "#!/bin/sh\necho OPENAI_API_KEY=sk-shellsecret1234567890\n");
    #[cfg(unix)]
    std::fs::set_permissions(format!("{}/shell", home.path), std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    home
}
/// One that already has an engine and has marked where things are.
fn started() -> (Home, Model) {
    let (home, model) = (watched_home(), Model::start());
    home.talk("old", &[("user", "以前的事"), ("assistant", "以前的回答，已经说完了")], 3600.0);
    assert_eq!(home.run(&["use"], json!({ "engine": "api", "address": model.address, "model": "m", "secret": "k-1" })), (0, String::new(), String::new()));
    assert!(home.collect().contains("baseline set for 2 sessions"));
    (home, model)
}
fn add(home: &Home, title: &str, more: &[&str]) {
    home.say(&[&["add", title, "--ask", "域名快到期了。去续费。", "--stop", "没续", "--next", "续费", "--why", "会丢域名"], more].concat());
}
fn report(more: &str, count: usize) -> String {
    REPORT.to_string() + &more.repeat(count)
}

#[test]
fn nothing_is_read_or_sent_before_anyone_agreed() {
    let home = watched_home();
    home.talk("old", &[("user", "以前的事"), ("assistant", "以前的回答，已经说完了")], 3600.0);
    home.collect();
    assert_eq!((std::path::Path::new(&format!("{}/conversations.db", home.root)).exists(), home.kept("cursors.json")), (false, Value::Null));
    add(&home, "续域名", &[]);
    assert_eq!(home.titles(), ["续域名"], "an agent can write without a model");
    home.change_item(0, json!({ "from": in_days(-1) }));
    home.collect();
    assert_eq!(
        (home.items()[0].get("from"), &home.items()[0]["came"], &home.kept("items.json")["banner"]["body"]),
        (None, &json!(in_days(0)), &json!("域名快到期了。去续费。"))
    );

    home.run(&["prefer"], json!({ "perDay": 0 }));
    let before = home.kept("items.json")["banner"].clone();
    home.change_item(0, json!({ "from": in_days(-1) }));
    home.collect();
    let data = home.kept("items.json");
    assert_eq!((data["items"][0].get("from"), &data["banner"], &data["notices"]), (None, &before, &json!([])), "no reminders when none are wanted");
}

#[test]
fn an_engine_is_taken_once_it_answers() {
    let (home, model) = (watched_home(), Model::start());
    let choose = |address: &str, secret: &str| home.run(&["use"], json!({ "engine": "api", "address": address, "model": "m", "secret": secret }));
    let set = home.kept("config.json");
    assert_eq!(choose("127.0.0.1:9", "k"), (1, "address".into(), String::new()));
    assert_eq!(choose("http://example.com", "k"), (1, "address".into(), String::new()), "a key is not sent in the open");
    model.set(|script| script.status = 401);
    assert_eq!(choose(&model.address, "k"), (1, "key".into(), String::new()));
    assert_eq!(home.kept("config.json"), set, "nothing is saved until it works");
    model.set(|script| script.status = 200);
    assert_eq!(choose(&model.address, "k-1"), (0, String::new(), String::new()));
    assert_eq!(home.kept("config.json")["api"], json!({ "address": format!("http://{}/v1/chat/completions", model.address), "model": "m", "judge": "" }));
    let key = format!("{}/api-key", home.root);
    assert_eq!(std::fs::read_to_string(&key).unwrap(), "k-1");
    #[cfg(unix)]
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&key).unwrap().permissions()) & 0o77, 0);
    let shown = home.say(&["settings"]);
    assert!(shown.contains("\"hasKey\": true") && !shown.contains("k-1"));
    model.forget();
    choose(&model.address, "");
    assert!(model.heard().iter().all(|heard| heard.key.as_deref() == Some("Bearer k-1")), "a saved key is used again");
    model.forget();
    choose(&model.address.replace("127.0.0.1", "localhost"), "");
    assert!(!model.heard().is_empty() && model.heard().iter().all(|heard| heard.key.is_none()), "but never at another address");
}

#[test]
fn what_finds_and_what_decides_can_differ() {
    let (home, model) = started();
    let choose = |judge: &str| home.run(&["use"], json!({ "engine": "api", "address": model.address, "model": "small", "judge": judge }));
    let asked = || model.heard().into_iter().map(|heard| heard.model).collect::<std::collections::BTreeSet<_>>();
    model.forget();
    assert_eq!(choose("large").0, 0);
    assert_eq!(asked(), ["large".to_string(), "small".to_string()].into(), "both have to answer");
    model.forget();
    let tried = || serde_json::from_str::<Value>(&home.say(&["try"])).unwrap();
    assert_eq!(tried(), json!({ "finder": null, "judge": null }));
    let by = |what: &str| model.heard().into_iter().find(|heard| heard.text.contains(what)).unwrap().model;
    assert_eq!((by("\"add\""), by("\"verdicts\"")), ("small".to_string(), "large".to_string()));
    model.set(|script| script.verdict = json!({ "keep": false }));
    assert_eq!(tried(), json!({ "finder": null, "judge": "refused" }));
    model.set(|script| script.status = 401);
    assert_eq!(tried(), json!({ "finder": "key", "judge": "key" }));
    assert_eq!(home.kept("items.json")["items"], json!([]), "a trial leaves no item behind");
    model.set(|script| script.status = 200);
    choose("");
    model.forget();
    tried();
    assert_eq!(asked(), ["small".to_string()].into(), "one model does it all when no other is named");
}

#[test]
fn a_conversation_is_looked_at_and_never_lost() {
    let (home, model) = started();
    assert!(!model.heard().iter().any(|heard| heard.text.contains("以前的")), "the first run sends no conversation");
    model.set(|script| script.is_judging = false);
    home.talk("new", &[("user", "帮我写周报，密钥是 sk-abcdefgh12345678"), ("assistant", &report("说明", 40))], 3600.0);
    assert!(home.collect().contains("failed 1 times in a row"));
    let data = home.kept("items.json");
    assert_eq!((&data["trouble"], data["items"].as_array().unwrap().len()), (&json!({ "name": "自定义 API", "why": "quota" }), 0));
    model.set(|script| script.is_judging = true);
    home.collect();
    assert_eq!((home.titles(), &home.kept("items.json")["trouble"]), (vec!["发周报".to_string()], &Value::Null));
    assert_eq!((&home.items()[0]["source"]["app"], &home.items()[0]["quote"]), (&json!("Claude Code"), &json!("周报我写好了")));
    assert!(!model.heard().iter().any(|heard| heard.text.contains("abcdefgh")), "no key leaves in a conversation");

    home.change_item(0, json!({ "done": clock(seconds() * 1000.0), "doneBy": "你划掉的" }));
    home.talk("new", &[("user", "周报写好了吗"), ("assistant", &report("再说一遍", 20))], 3000.0);
    home.collect();
    assert_eq!(home.titles(), ["发周报"], "what was said before it was finished does not bring it back");
    assert!(home.sent()["entries"][0]["came"].as_str().unwrap().contains("说完这段对话之后，你已经做完了"));
    home.change_item(0, json!({ "done": clock((seconds() - 7200.0) * 1000.0) }));
    home.talk("new", &[("user", "又要发一份"), ("assistant", &report("第二份", 20))], 2400.0);
    home.collect();
    assert_eq!(home.titles(), ["发周报", "发周报"], "what is said afterwards does");
    let id = home.items()[1]["id"].clone();
    model.set(|script| script.told = json!({ "did": "answer" }));
    home.run(&["tell"], json!({ "id": id, "text": "我发了没" }));
    assert!(model.last().contains("他自己点了“做完了”"));
}

#[test]
fn a_sentence_changes_a_card() {
    let (home, model) = started();
    home.talk("new", &[("user", "帮我写周报"), ("assistant", &report("说明", 40))], 3600.0);
    home.collect();
    let id = home.items()[0]["id"].clone();
    let tell = |text: &str, told: Value| {
        model.set(|script| script.told = told);
        let (before, said) = (home.items()[0].clone(), home.run(&["tell"], json!({ "id": id, "text": text })).1);
        let said: Value = serde_json::from_str(&said).unwrap();
        // The prompt for a changed item is written behind the user's back.
        for _ in 0..200 {
            if said["did"] != "changed" || home.items()[0]["brief"] != before["brief"] {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        (said, home.items()[0].clone(), before)
    };
    let without = |item: &Value| {
        let mut item = item.clone();
        ["told", "brief"].iter().for_each(|name| later_core::items::drop(&mut item, name));
        item
    };
    let undo = |said: &Value| home.change_item(0, said["undo"].clone());

    let (said, now, old) = tell(
        "给老板的发了，密钥 sk-abcdefgh12345678",
        json!({ "did": "changed", "title": "发周报给组里", "ask": "组里那份还没发。发吗？", "stop": "老板那份发了", "next": "发给组里" }),
    );
    assert_eq!((&now["title"], &now["ask"], &now["told"][0]["reply"]), (&json!("发周报给组里"), &json!("组里那份还没发。发吗？"), &json!("好")));
    assert!(!now.to_string().contains("abcdefgh") && !model.heard().iter().any(|heard| heard.text.contains("abcdefgh")));
    undo(&said);
    assert_eq!(without(&home.items()[0]), without(&old), "taken back");
    let (said, now, _) = tell("下周一弄", json!({ "did": "later", "when": "2099-01-05" }));
    assert_eq!(now["from"], "2099-01-05");
    undo(&said);
    let (_, now, old) = tell("稿子在哪", json!({ "did": "answer" }));
    assert_eq!(without(&now), without(&old), "a question changes nothing");
    assert!(model.last().contains("老板的发了"), "what was said before is known");
    let (_, now, old) = tell("改一下", json!({ "did": "changed", "title": null }));
    assert_eq!(now["title"], old["title"], "a change without words changes nothing");
    let (said, now, _) = tell("都发了", json!({ "did": "done" }));
    assert_eq!((now["done"].is_string(), &now["doneBy"]), (true, &json!("你说：“都发了”")));
    undo(&said);
    assert_eq!(home.items()[0].get("done"), None);
    model.set(|script| script.status = 429);
    let (said, now, _) = tell("发了一半", json!({}));
    assert_eq!((&said["did"], &said["why"], &now["told"].as_array().unwrap().last().unwrap()["text"]), (&json!("kept"), &json!("quota"), &json!("发了一半")));
    model.set(|script| script.status = 200);
    let (_, _, _) = tell("算了", json!({ "did": "answer" }));
    model.set(|script| script.told = json!({ "did": "dropped" }));
    home.run(&["tell"], json!({ "id": id, "text": "不做了" }));
    let data = home.kept("items.json");
    assert_eq!((data["items"].as_array().unwrap().len(), &data["refused"][0]["mine"], &data["rejected"]), (0, &json!(true), &json!(["发周报"])));
}

#[test]
fn a_prompt_is_ready_before_it_is_wanted() {
    let (home, model) = started();
    home.talk("new", &[("user", "帮我写周报"), ("assistant", &report("说明", 40))], 3600.0);
    home.collect();
    let id = home.items()[0]["id"].clone();
    let given = |text: &str| home.run(&["handoff"], json!({ "id": id, "text": text })).1;
    assert!(given("").starts_with("把周报发给组里。\n") && given("").contains("new.jsonl"));
    assert!(given("发").starts_with("我的决定：发\n\n把周报发给组里。"));
    let count = model.heard().len();
    home.collect();
    assert_eq!(model.heard().len(), count, "it is written once");
    home.change_item(0, json!({ "next": "发给老板" }));
    assert!(given("").starts_with("发给老板\n\n现在的情况："), "an outdated one is not handed over");
}

#[test]
fn an_item_is_over_when_what_is_said_says_so() {
    let (home, model) = started();
    let is_done = || home.items()[0]["done"].is_string();
    let asked = || model.heard().iter().filter(|heard| heard.text.contains("之后在对话里说的")).count();
    home.talk("new", &[("user", "帮我写周报"), ("assistant", &report("说明", 40))], 3600.0);
    home.collect();
    home.change_item(0, json!({ "at": clock((seconds() - 3600.0) * 1000.0), "kind": "reply" }));
    home.collect();
    assert_eq!(asked(), 0, "nothing was said since");
    home.talk("new", &[("user", "周报里写了哪些事"), ("assistant", "写了三件事")], 60.0);
    home.collect();
    assert_eq!(asked(), 0, "the conversation is still going on");
    home.talk("new", &[("user", "第三件是什么"), ("assistant", "是修好的那个问题")], 600.0);
    home.collect();
    assert!(asked() == 1 && !is_done(), "an answer that settles nothing leaves the card");
    let text = model.heard().iter().find(|heard| heard.text.contains("之后在对话里说的")).unwrap().text.clone();
    assert!(text.contains("他：第三件是什么") && text.contains("Agent：是修好的那个问题") && !text.contains("他：帮我写周报"));
    home.collect();
    assert_eq!(asked(), 1, "the same words are not asked about twice");

    model.set(|script| script.followed = json!({ "quote": "没有人说过的话", "settled": true }));
    home.talk("new", &[("user", "那就这样"), ("assistant", "好的")], 500.0);
    home.collect();
    assert!(asked() == 1 && !is_done(), "after the first look it waits for the end of the conversation");
    home.talk("new", &[], 2400.0);
    home.collect();
    assert!(asked() == 2 && !is_done(), "only what was really said is a proof");
    model.set(|script| script.followed = json!({ "quote": "周报发出去了", "settled": true }));
    home.talk("new", &[("user", "周报发出去了"), ("assistant", "收到")], 400.0);
    home.talk("new", &[], 2300.0);
    home.collect();
    assert_eq!((is_done(), &home.items()[0]["doneBy"]), (true, &json!("后来的对话里说：周报发出去了")));
}

#[test]
fn a_pasted_prompt_is_followed_to_its_conversation() {
    let (home, model) = started();
    home.talk("new", &[("user", "帮我写周报"), ("assistant", &report("说明", 40))], 3600.0);
    home.collect();
    home.change_item(0, json!({ "at": clock((seconds() - 3600.0) * 1000.0) }));
    let prompt = home.run(&["handoff"], json!({ "id": home.items()[0]["id"], "text": "" })).1;
    home.run(&["prefer"], json!({ "skip": ["/Users/someone/work"] }));
    home.talk("pasted", &[("user", &prompt), ("assistant", "发给组里了，都办完了")], 600.0);
    model.forget();
    home.collect();
    assert_eq!((&home.items()[0]["key"], model.heard().len()), (&json!("claude:new"), 0), "an excluded folder stays unread");
    home.run(&["prefer"], json!({ "skip": [] }));
    home.collect();
    let item = home.items()[0].clone();
    assert_eq!((&item["key"], item.get("done")), (&json!("claude:pasted"), None));
    model.set(|script| script.followed = json!({ "quote": "发给组里了，都办完了", "settled": true }));
    home.talk("pasted", &[("user", "好"), ("assistant", "还有别的事吗")], 400.0);
    home.talk("pasted", &[], 2400.0);
    home.collect();
    assert_eq!(home.items()[0]["doneBy"], "后来的对话里说：发给组里了，都办完了");
}

#[test]
fn everything_asked_is_on_record() {
    let (home, model) = started();
    model.set(|script| script.status = 500);
    home.talk("new", &[("user", "帮我写周报，密钥 sk-abcdefgh12345678"), ("assistant", &report("说明", 40))], 3600.0);
    home.collect();
    model.set(|script| script.status = 200);
    home.collect();
    let record = home.sent();
    let entries = record["entries"].as_array().unwrap();
    let whole = |entry: &Value| serde_json::from_str::<Value>(&home.say(&["sent", &entry["id"].to_string()])).unwrap();
    assert!(entries.iter().any(|entry| entry["came"] == "请求失败") && entries.iter().any(|entry| entry["what"] == "筛选待办"));
    let asked = entries.iter().find(|entry| entry["what"] == "提取待办" && entry["came"] != "请求失败").unwrap();
    assert_eq!(asked["came"], "发现“发周报”");
    assert!(model.heard().iter().any(|heard| heard.text.contains(whole(asked)["text"].as_str().unwrap())), "word for word");
    assert!(!entries.iter().any(|entry| whole(entry).to_string().contains("abcdefgh")));
    let items = home.kept("items.json");
    home.say(&["clear"]);
    assert_eq!((&home.sent()["entries"], &home.kept("items.json")), (&json!([]), &items), "cleared, the items stay");
    assert!(home.collect().starts_with("checked 0"), "nothing is looked at twice after that");
    let log = std::fs::read_to_string(format!("{}/log.jsonl", home.root)).unwrap()
        + &std::fs::read_to_string(format!("{}/shell.json", home.root)).unwrap_or_default();
    assert!(!log.contains("shellsecret") && !log.contains("k-1"), "no key is kept");
}

#[test]
fn what_is_switched_off_is_not_sent() {
    let (home, model) = started();
    let is_looked_at = |name: &str| {
        home.talk(name, &[("user", "帮我写周报"), ("assistant", &report("说明", 40))], 3600.0);
        model.forget();
        home.collect();
        model.heard().iter().any(|heard| heard.text.contains("\"add\""))
    };
    home.run(&["prefer"], json!({ "skip": ["/Users/someone/work"] }));
    assert!(!is_looked_at("skipped"));
    home.run(&["prefer"], json!({ "skip": [], "unread": ["claude"] }));
    assert!(!is_looked_at("hidden") && model.heard().is_empty());
    home.run(&["prefer"], json!({ "unread": [] }));
    model.forget();
    home.collect();
    assert!(!model.heard().iter().any(|heard| heard.text.contains("\"add\"")), "it starts from now when it is switched on again");
    assert!(is_looked_at("afterwards"));
    home.run(&["use"], json!({ "engine": "none" }));
    assert!(!is_looked_at("late") && model.heard().is_empty());
}

#[test]
fn a_day_on_which_something_begins_is_no_deadline() {
    let (home, model) = started();
    let dated = |title: &str, more: &[&str], verdict: Value| {
        model.set(|script| script.verdict = verdict);
        add(&home, title, more);
        let item = home.items().last().unwrap().clone();
        assert_eq!(item["title"], title);
        (item["from"].as_str().map(str::to_string), item["due"].as_str().map(str::to_string))
    };
    assert_eq!(dated("报数据", &["--due", &in_days(2)], json!({ "start": in_days(2) })), (Some(in_days(2)), None));
    assert_eq!(dated("交自评", &["--due", &in_days(2)], json!({ "start": null })), (None, Some(in_days(2))));
    assert_eq!(dated("用额度", &["--due", &in_days(60)], json!({ "start": null })), (Some(in_days(53)), Some(in_days(60))));
    assert_eq!(dated("等发版", &["--when", "发版后"], json!({ "start": in_days(3) })), (None, None));
    model.set(|script| script.told = json!({ "did": "later", "when": in_days(2) }));
    home.run(&["tell"], json!({ "id": home.items()[1]["id"], "text": "那天才能做，不是截止" }));
    assert_eq!((&home.items()[1]["from"], home.items()[1].get("due")), (&json!(in_days(2)), None));
    home.change_item(0, json!({ "quiet": true }));
    for n in [0, 3] {
        home.run(&["tell"], json!({ "id": home.items()[n]["id"], "text": "后天再说" }));
        let item = &home.items()[n];
        assert_eq!(
            (&item["from"], item.get("quiet"), item.get("trigger")),
            (&json!(in_days(2)), None, None),
            "a day takes the place of whatever it waited for"
        );
    }
    model.set(|script| script.verdict = json!({ "keep": false }));
    let said = home.say(&["add", "理一理", "--ask", "x", "--stop", "x", "--next", "x", "--why", "x"]);
    assert!(said.starts_with("没有收进面板：会晚。") && home.kept("items.json")["refused"][0]["title"] == "理一理");
}

/// Played by shell scripts, which Windows has not got.
#[cfg(unix)]
mod commands_as_engines {
    use super::*;

    fn choose(home: &Home, engine: &str) -> (i32, String) {
        let (code, said, _) = home.run(&["use"], json!({ "engine": engine }));
        (code, said)
    }

    #[test]
    fn claude_answers_in_a_form() {
        let home = watched_home();
        home.play("claude", "echo 'Please run /login' >&2; exit 1");
        assert_eq!(choose(&home, "claude"), (1, "login".into()));
        home.play("claude", "cat > \"$HOME/heard\"; echo \"$OPENAI_API_KEY\" > \"$HOME/key\"; echo '[{\"type\":\"system\"},{\"is_error\":false,\"structured_output\":{\"word\":\"好\"}}]'");
        assert_eq!(choose(&home, "claude"), (0, String::new()));
        assert_eq!(std::fs::read_to_string(format!("{}/heard", home.path)).unwrap(), "word 填“好”。");
        assert_eq!(std::fs::read_to_string(format!("{}/key", home.path)).unwrap(), "sk-shellsecret1234567890\n", "a command gets the keys of the user's shell");
    }

    #[test]
    fn a_model_is_chosen_from_those_there_are() {
        let home = watched_home();
        let model = |id: &str, name: &str, effort: &str| json!({ "id": id, "name": name, "default_effort": effort });
        let models = [model("person-deepseek-v4-1-flash-261017", "D", "high"), model("person-kimi-k3-2-flash", "K", "low"), model("new", "N", "low")];
        home.write("models", &json!({ "result": { "models": models } }).to_string());
        home.write("said", &json!({ "session_id": "1", "result": { "content": "{\"word\": \"好\"}" } }).to_string());
        home.play("doubao", "case \"$1\" in model) cat \"$HOME/models\";; delete) ;; *) case \"$4\" in gone) echo '{\"is_error\":true,\"errors\":[\"不支持此模型\"],\"error\":{\"code\":\"invalid_arguments\"}}'; exit 1;; busy) echo '{\"is_error\":true,\"error\":{\"code\":\"capacity_exceeded\"}}'; exit 1;; esac; cat \"$HOME/said\";; esac");
        assert_eq!(choose(&home, "doubao"), (0, String::new()));
        let listed = |part: &str| {
            let all: Value = serde_json::from_str(&home.say(&["models"])).unwrap();
            let line = |one: &Value| format!("{} {} {}", one["key"].as_str().unwrap(), one["isUsual"], one["isChosen"]);
            all[part].as_array().unwrap().iter().map(line).collect::<Vec<_>>()
        };
        assert_eq!(listed("judge"), ["person-deepseek-v4-1-flash-261017@high false false", "person-kimi-k3-2-flash@high true true", "new@low false false"]);
        let usual = "person-deepseek-v4-1-flash-261017@medium";
        assert_eq!(home.run(&["use"], json!({ "engine": "doubao", "finder": usual, "judge": "new@low" })).0, 0);
        assert_eq!((&home.kept("config.json")["finder"], &home.kept("config.json")["judge"]), (&Value::Null, &json!("new@low")));
        assert_eq!(listed("judge")[1..], ["person-kimi-k3-2-flash@high true false", "new@low false true"]);
        assert_eq!(home.run(&["use"], json!({ "engine": "doubao", "finder": usual, "judge": "gone@low" })).1, "model");
        assert_eq!(home.run(&["use"], json!({ "engine": "doubao", "judge": "busy@low" })).1, "busy");
        assert_eq!(home.kept("config.json")["judge"], "new@low", "one that does not answer is not kept");
        home.play("claude", "echo '[{\"is_error\":false,\"structured_output\":{\"word\":\"好\"}}]'");
        assert_eq!(choose(&home, "claude"), (0, String::new()));
        assert_eq!(home.kept("config.json")["judge"], Value::Null, "another service begins with its own");
        assert_eq!(listed("finder"), ["haiku true true", "sonnet false false", "opus false false"]);
    }

    #[test]
    fn codex_answers_in_a_file() {
        let home = watched_home();
        home.play("codex", "echo '{\"type\":\"turn.failed\",\"error\":\"usage limit\"}'");
        assert_eq!(choose(&home, "codex"), (1, "quota".into()));
        home.play("codex", "while [ $# -gt 0 ]; do [ \"$1\" = --output-last-message ] && echo '{\"word\": \"好\"}' > \"$2\"; shift; done");
        assert_eq!(choose(&home, "codex"), (0, String::new()));
        home.play("codex", "while [ $# -gt 0 ]; do [ \"$1\" = --output-last-message ] && echo '{\"other\": 1}' > \"$2\"; shift; done");
        assert_eq!(choose(&home, "codex"), (1, "format".into()));
    }

    #[test]
    fn doubao_leaves_nothing_behind() {
        let home = watched_home();
        let said = json!({ "session_id": "123", "result": json!({ "content": "{\"word\": \"好\"}" }).to_string() });
        home.write("said", &said.to_string());
        home.play("doubao", "if [ \"$1\" = delete ]; then echo \"$2\" >> \"$HOME/deleted\"; else cat > \"$HOME/heard\"; cat \"$HOME/said\"; fi");
        assert_eq!(choose(&home, "doubao"), (0, String::new()));
        assert!(std::fs::read_to_string(format!("{}/heard", home.path)).unwrap().starts_with("later-run:"));
        let is_clear = || std::fs::read_dir(format!("{}/doubao-runs", home.root)).unwrap().next().is_none();
        for _ in 0..200 {
            if is_clear() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(is_clear() && std::fs::read_to_string(format!("{}/deleted", home.path)).unwrap() == "123\n123\n");
    }

    #[test]
    fn archiving_goes_through_the_screen_and_ends() {
        let home = watched_home();
        let script = "trap '' TERM; stty raw -echo; keys() { dd bs=1 count=$1 2>/dev/null; }
            printf 'Ask Doubao to do anything'; [ \"$(keys 8)\" = /archive ] || exit 1
            printf 'Archive the current session after confirmation'; keys 1; printf \"Archive session? $2\"; keys 3 >/dev/null
            printf '❯ Archive session'; keys 1; echo \"$2\" > \"$HOME/archived\"; printf 'Ask Doubao to do anything'
            while :; do printf 'something more to show'; done";
        home.play("doubao", script);
        let begun = std::time::Instant::now();
        home.say(&["archive", "123"]);
        assert_eq!(std::fs::read_to_string(format!("{}/archived", home.path)).unwrap(), "123\n");
        assert!(begun.elapsed().as_secs() < 20, "it waits for a screen nobody closes");
        home.play("doubao", "echo 'Please log in'");
        assert!(home.run(&["archive", "123"], Value::Null).2.starts_with("later: doubao archive stopped before"));
    }

    #[test]
    fn a_slow_doubao_does_not_hold_up_a_collection() {
        let (home, _model) = started();
        let sessions: Vec<_> = (0..6).map(|n| json!({ "session_id": n.to_string(), "updated_at": format!("{}T00:00:0{n}", in_days(0)) })).collect();
        home.write("sessions", &json!({ "result": { "sessions": sessions } }).to_string());
        home.play("doubao", "if [ \"$1\" = --list ]; then cat \"$HOME/sessions\"; else echo '[{\"query\":\"问\",\"response\":\"答\"}]'; fi");
        let _ = std::fs::remove_file(format!("{}/doubao.stamp", home.root));
        let later = later_core::later::Later::new(later_core::system::Computer::at(&home.path, Default::default())).unwrap();
        home.collect();
        assert_eq!(std::fs::read_dir(format!("{}/doubao", home.root)).unwrap().count(), 6);
        *later.end.lock().unwrap() = Some(std::time::Instant::now());
        assert!(
            later.within(std::time::Duration::from_secs(300)) <= std::time::Duration::from_secs(1),
            "a call after the end of a collection takes a second at most"
        );
    }
}
