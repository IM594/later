//! The command in a home folder of its own, without a model.
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

struct Home {
    _folder: tempfile::TempDir,
    path: String,
    root: String,
}
fn home() -> Home {
    let folder = tempfile::tempdir().unwrap();
    let path = later_core::system::real(&folder.path().to_string_lossy());
    let root = later_core::system::Computer::at(&path, Default::default()).root;
    std::fs::create_dir_all(&root).unwrap();
    Home { _folder: folder, path, root }
}
impl Home {
    fn run(&self, words: &[&str], input: Value) -> (i32, String, String) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_later-command"));
        for name in ["CODEX_THREAD_ID", "CLAUDE_CODE_SESSION_ID", "XDG_DATA_HOME", "XDG_CONFIG_HOME", "CLAUDE_CONFIG_DIR", "CODEX_HOME"] {
            command.env_remove(name);
        }
        command.env("HOME", &self.path).env("USERPROFILE", &self.path).env("APPDATA", format!("{}/AppData/Roaming", self.path)).env("SHELL", "/usr/bin/true");
        let mut child = command.args(words).current_dir(&self.path).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let _ = child.stdin.take().unwrap().write_all(input.to_string().as_bytes());
        let done = child.wait_with_output().unwrap();
        (done.status.code().unwrap(), String::from_utf8(done.stdout).unwrap(), String::from_utf8(done.stderr).unwrap())
    }
    fn say(&self, words: &[&str]) -> String {
        let (code, said, error) = self.run(words, Value::Null);
        assert_eq!((code, error.as_str()), (0, ""), "{words:?}");
        said
    }
    fn add(&self, title: &str, more: &[&str]) -> Value {
        let said = self.say(&[&["add", title, "--ask", "域名 31 号到期。续费吗？", "--stop", "没续", "--next", "续费", "--why", "会丢域名"], more].concat());
        assert!(said.starts_with("已收进面板：i"), "{said}");
        self.items().last().unwrap().clone()
    }
    fn kept(&self, name: &str) -> Value {
        std::fs::read(format!("{}/{name}", self.root)).map_or(Value::Null, |text| serde_json::from_slice(&text).unwrap())
    }
    fn items(&self) -> Vec<Value> {
        self.kept("items.json")["items"].as_array().unwrap().clone()
    }
    fn write(&self, place: &str, words: &str) {
        let path = format!("{}/{place}", self.path);
        std::fs::create_dir_all(std::path::Path::new(&path).parent().unwrap()).unwrap();
        std::fs::write(path, words).unwrap();
    }
}
fn ahead(days: i64) -> String {
    later_core::dates::in_days(days)
}

#[test]
fn an_item_comes_changes_and_goes() {
    let home = home();
    let item = home.add("续域名", &["--due", &ahead(3), "--reply", "续吧", "--yes", "续"]);
    let id = item["id"].as_str().unwrap();
    assert_eq!(item["buttons"], json!([{ "label": "续", "do": "reply", "with": "续吧" }, { "label": "已经做完了", "do": "done" }]));
    assert_eq!((&item["due"], &item["kind"], &item["proj"]), (&json!(ahead(3)), &json!("reply"), &json!("个人")));
    assert!(item["ask"].as_str().unwrap().starts_with("域名{20"), "{item}");
    assert!(home.say(&["list"]).contains(&format!("{id} | 续域名 | {}", ahead(3))));
    assert_eq!(home.say(&["add", "续 域名", "--ask", "x", "--stop", "x", "--next", "x", "--why", "x"]), "面板里已经有这件事\n");

    home.run(&["patch"], json!({ "items": { id: { "from": ahead(1), "due": null } } }));
    assert_eq!((home.items()[0].get("due"), &home.items()[0]["from"]), (None, &json!(ahead(1))));
    assert_eq!(home.say(&["done", id, "--how", "交了"]), "已划掉：续域名\n");
    assert_eq!(home.items()[0]["doneBy"], "交了");
    assert_eq!(home.run(&["done", "nope"], Value::Null), (1, String::new(), "later: no item nope\n".into()));

    home.run(&["patch"], json!({ "reject": [id] }));
    assert_eq!((home.items().len(), &home.kept("items.json")["rejected"]), (0, &json!(["续域名"])));
    home.run(&["patch"], json!({ "rescue": [id] }));
    assert_eq!((home.items().len(), &home.kept("items.json")["rejected"], home.items()[0].get("mine")), (1, &json!([]), None));
}

#[test]
fn days_and_conditions() {
    let home = home();
    let from = |item: &Value| (item["from"].as_str().map(str::to_string), item["due"].as_str().map(str::to_string));
    assert_eq!(from(&home.add("交自评", &["--due", &ahead(2)])), (None, Some(ahead(2))));
    assert_eq!(from(&home.add("用额度", &["--due", &ahead(60)])), (Some(ahead(53)), Some(ahead(60))), "a far deadline waits until a week before");
    assert_eq!(from(&home.add("报数据", &["--when", &ahead(2)])), (Some(ahead(2)), None));
    let item = home.add("写说明", &["--when", "发版后"]);
    let id = item["trigger"].as_str().unwrap();
    assert_eq!(home.say(&["fire", id]), "条件已满足：发版后\n");
    let data = home.kept("items.json");
    assert_eq!((&data["notices"][0]["title"], data["triggers"][0]["fired"].is_string()), (&json!("发版后"), true));
    assert_eq!(home.run(&["fire", "nope"], Value::Null).0, 1);
}

#[test]
fn what_cannot_be_taken_is_refused() {
    let home = home();
    let with = |more: &[&str]| home.run(&[&["add", "看", "--ask", "x", "--stop", "x"], more].concat(), Value::Null);
    assert_eq!(with(&["--why", "x"]).0, 2);
    assert_eq!(with(&["--why", " ", "--next", "x"]).2, "later: --why and --next must not be empty\n");
    assert!(with(&["--why", "x", "--next", "x", "--open", "file:///etc/passwd"]).2.starts_with("later: --open takes"));
    assert_eq!(with(&["--why", "x", "--next", "x", "--proj", "别的"]).0, 2);
    assert_eq!(home.run(&["open"], json!({ "id": "x", "target": "https://example.com" })), (1, String::new(), "later: this cannot be opened\n".into()));
    assert_eq!(home.kept("items.json"), Value::Null);
}

#[test]
fn asked_for_in_the_users_own_words() {
    let home = home();
    home.write(
        ".claude/projects/work/a.jsonl",
        "{\"type\": \"user\", \"message\": {\"content\": \"下周提醒我续域名\"}, \"timestamp\": \"2026-12-29T01:00:00Z\", \"cwd\": \"/work\"}\n",
    );
    let item = home.add("续域名", &["--asked", "提醒我续域名", "--session", "claude:a", "--open", "https://example.com"]);
    assert_eq!((&item["quote"], &item["source"]["app"], &item["source"]["title"]), (&json!("提醒我续域名"), &json!("Claude Code"), &json!("下周提醒我续域名")));
    assert_eq!(item["buttons"][0], json!({ "label": "打开", "do": "open", "with": "https://example.com" }));
    let (code, _, error) =
        home.run(&["add", "别的", "--ask", "x", "--stop", "x", "--next", "x", "--why", "x", "--asked", "从没说过的话", "--session", "claude:a"], Value::Null);
    assert_eq!((code, error.starts_with("later: --asked must quote")), (1, true));

    let given = home.run(&["handoff"], json!({ "id": item["id"], "text": "续一年" })).1;
    assert!(given.starts_with("我的决定：续一年\n\n续费\n\n现在的情况：没续\n"), "{given}");
    assert!(given.contains("之前的对话：Claude Code“下周提醒我续域名”，Session ID a\n") && given.contains("项目文件夹：/work\n"), "{given}");
    assert!(given.ends_with(&format!("全部做完后运行 `later done {}`。", item["id"].as_str().unwrap())), "{given}");
}

#[test]
fn settings_are_kept() {
    let home = home();
    home.write(".claude/projects/work/a.jsonl", "{}\n");
    let shown = || serde_json::from_str::<Value>(&home.say(&["settings"])).unwrap();
    assert_eq!(
        (&shown()["engine"], &shown()["quiet"], &shown()["agents"][0]["isRead"], &shown()["linked"]),
        (&Value::Null, &json!([22, 9]), &json!(true), &json!(false))
    );
    home.run(&["prefer"], json!({ "quiet": [23, 7], "skip": ["/a"], "unread": ["claude"] }));
    assert_eq!(
        (&shown()["quiet"], &shown()["skip"], &shown()["agents"]),
        (&json!([23, 7]), &json!(["/a"]), &json!([{ "key": "claude", "name": "Claude Code", "isRead": false }]))
    );
    home.write("moved/projects/work/b.jsonl", "{}\n");
    assert_eq!(home.run(&["folder", "claude", "/nowhere"], Value::Null).0, 1);
    assert_eq!(home.say(&["folder", "claude", &format!("{}/moved/projects", home.path)]), format!("Claude Code：{}/moved\n", home.path));
    assert!(home.say(&["agents"]).starts_with("Claude Code：2 段对话"));
    let sent: Value = serde_json::from_str(&home.say(&["sent"])).unwrap();
    assert_eq!((&sent["entries"], &sent["looked"]), (&json!([]), &Value::Null));
    home.say(&["clear"]);
}

#[test]
fn agents_find_the_command_and_the_skill() {
    let home = home();
    std::fs::create_dir_all(format!("{}/.claude", home.path)).unwrap();
    std::fs::create_dir_all(format!("{}/.codex", home.path)).unwrap();
    let is_linked = || serde_json::from_str::<Value>(&home.say(&["settings"])).unwrap()["linked"] == true;
    let command = format!("{}/.local/bin/later{}", home.path, if cfg!(windows) { ".cmd" } else { "" });
    let skill = format!("{}/.claude/skills/later", home.path);
    home.say(&["link", "keep"]);
    assert!(!is_linked(), "nobody asked for it");
    home.say(&["link", "on"]);
    home.say(&["link", "on"]);
    assert!(is_linked() && std::fs::read_to_string(format!("{skill}/SKILL.md")).unwrap().contains("later add"));
    let said = Command::new(&command).arg("--help").output().unwrap();
    assert!(String::from_utf8_lossy(&said.stdout).contains("Usage: later"));

    // What an earlier version has written is brought up to date.
    std::fs::write(&command, "#!/bin/sh\n# Written by Later.\nexec python3 later\n").unwrap();
    assert!(!is_linked());
    home.say(&["link", "keep"]);
    assert!(is_linked());
    home.say(&["link", "off"]);
    assert!(!std::path::Path::new(&command).exists() && !std::path::Path::new(&skill).exists());

    std::fs::create_dir_all(&skill).unwrap();
    let (code, why, _) = home.run(&["link", "on"], Value::Null);
    assert_eq!((code, why.starts_with("taken "), std::path::Path::new(&command).exists()), (1, true, false));
}

#[cfg(unix)]
#[test]
fn what_the_computer_can_see_is_crossed_off() {
    let home = home();
    home.add("传文件", &["--gone", "test -f \"$HOME/there\""]);
    home.add("别的", &["--gone", "false"]);
    home.say(&["settle"]);
    assert!(home.items().iter().all(|item| item["done"].is_null()));
    home.write("there", "");
    home.say(&["settle"]);
    assert_eq!((&home.items()[0]["doneBy"], home.items()[1].get("done")), (&json!("查到已经好了"), None));
}
