//! How conversations are found and read. Everything in here is made up.
use later_core::agents::{by_key, Agents, ALL};
use later_core::conversations::Conversations;
use later_core::system::{real, seconds, Computer};
use rusqlite::{params_from_iter, types::Value as Cell, Connection};
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;

const LONG: &str = "019a0000-0000-7000-8000-00000000000";

/// Role and words of every message, the folder, and the title.
type Read = (Vec<(String, String)>, String, String);

struct Home {
    _folder: tempfile::TempDir,
    path: String,
    all: Agents,
    talks: Conversations,
}
fn home_with(variables: &[(&str, &str)]) -> Home {
    let folder = tempfile::tempdir().unwrap();
    let path = real(&folder.path().to_string_lossy());
    let mut set: std::collections::HashMap<_, _> = variables.iter().map(|(name, below)| (name.to_string(), format!("{path}/{below}"))).collect();
    set.insert("SHELL".into(), "/usr/bin/true".into());
    let all = Agents::new(Computer::at(&path, set), Default::default());
    std::fs::create_dir_all(&all.computer.root).unwrap();
    let talks = Conversations::new(&format!("{}/conversations.db", all.computer.root), Box::new(|_| ()));
    Home { _folder: folder, path, all, talks }
}
fn home() -> Home {
    home_with(&[])
}
impl Home {
    fn lay(&self, place: &str, words: impl AsRef<[u8]>) -> String {
        let path = if Path::new(place).is_absolute() { place.to_string() } else { format!("{}/{place}", self.path) };
        std::fs::create_dir_all(Path::new(&path).parent().unwrap()).unwrap();
        std::fs::write(&path, words).unwrap();
        path
    }
    fn talk(&self, place: &str, entries: &[Value]) -> String {
        self.lay(place, entries.iter().map(|entry| format!("{entry}\n")).collect::<String>())
    }
    fn store(&self, place: &str, tables: &str, rows: &[(&str, Vec<Cell>)]) {
        let store = Connection::open(self.lay(place, "")).unwrap();
        store.execute_batch(tables).unwrap();
        for (table, row) in rows {
            store.execute(&format!("insert into {table} values ({})", vec!["?"; row.len()].join(", ")), params_from_iter(row)).unwrap();
        }
    }
    fn files(&self, key: &str) -> Vec<String> {
        let mut files: Vec<_> = self.all.files(by_key(key).unwrap()).into_values().collect();
        files.sort();
        files
    }
    fn read(&self, key: &str) -> Vec<Read> {
        let agent = by_key(key).unwrap();
        self.all.refresh(agent, &[]).unwrap();
        let one = |path: &String| {
            let talk = self.talks.read(&self.all, path).unwrap();
            let messages = talk.messages.iter().map(|message| (message.role.clone(), message.text.clone())).collect();
            (messages, talk.folder.clone(), agent.title(&self.all, path).unwrap().title)
        };
        self.files(key).iter().map(one).collect()
    }
    /// Reads twice: what is kept must say the same as the files.
    fn expect(&self, key: &str, answer: &str, title: &str, count: usize) {
        let one = (vec![("user".to_string(), "问".to_string()), ("assistant".to_string(), answer.to_string())], "/work".to_string(), title.to_string());
        assert!(count == 0 || !self.all.is_empty(by_key(key).unwrap()), "{key} is empty");
        for _ in 0..2 {
            assert_eq!(self.read(key), vec![one.clone(); count], "{key}");
        }
    }
}
fn text(words: &str) -> Value {
    json!([{ "type": "text", "text": words }])
}
fn now() -> i64 {
    (seconds() * 1000.0) as i64
}
fn cells(row: &[Value]) -> Vec<Cell> {
    let cell = |value: &Value| match value {
        Value::Null => Cell::Null,
        Value::Number(number) => Cell::Integer(number.as_i64().unwrap()),
        Value::String(text) => Cell::Text(text.clone()),
        other => Cell::Text(other.to_string()),
    };
    row.iter().map(cell).collect()
}

#[test]
fn only_what_is_new_is_read_again() {
    let home = home();
    let path = format!("{}/.claude/projects/work/one.jsonl", home.path);
    let line = |text: &str| json!({ "type": "user", "message": { "content": text }, "timestamp": "2026-12-29T01:00:00Z", "cwd": "/work" }).to_string() + "\n";
    let cache = format!("{}/cache.db", home.path);
    let fresh = || Conversations::new(&cache, Box::new(|_| ()));
    let add = |words: &str| std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(words.as_bytes()).unwrap();
    let said = |talks: &Conversations| talks.read(&home.all, &path).unwrap().messages.iter().map(|message| message.text.clone()).collect::<Vec<_>>();

    home.lay(&path, line("a") + &line("b"));
    let mut talks = fresh();
    assert_eq!((said(&talks), said(&talks)), (vec!["a".into(), "b".into()], vec!["a".into(), "b".into()]));
    add(&line("c"));
    talks = fresh();
    assert_eq!(said(&talks), ["a", "b", "c"]);
    let half = line("d");
    add(&half[..20]);
    assert_eq!(said(&talks), ["a", "b", "c"]);
    add(&half[20..]);
    assert_eq!(said(&talks), ["a", "b", "c", "d"]);
    add(line("e").trim());
    assert_eq!(said(&talks), ["a", "b", "c", "d", "e"]);
    add(&("\n".to_string() + &line("f")));
    assert_eq!(said(&talks), ["a", "b", "c", "d", "e", "f"]);
    home.lay(&path, line("x") + &line("y") + line("z").trim() + &" ".repeat(5000) + "\n");
    assert_eq!(said(&talks), ["x", "y", "z"]);
    add(&line(&format!("sk-{}", "q".repeat(20))));
    assert_eq!(said(&talks), ["x", "y", "z", "[密钥]"]);
    // The start of the file has changed, but only what is new may be read.
    let mut file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.write_all(line("X").as_bytes()).unwrap();
    drop(file);
    add(&line("w"));
    assert_eq!(said(&talks), ["x", "y", "z", "[密钥]", "w"]);

    assert!(!std::fs::read(&cache).unwrap().windows(4).any(|bytes| bytes == b"qqqq"));
    #[cfg(unix)]
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&cache).unwrap().permissions()) & 0o77, 0);
    drop(talks);
    for end in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{cache}{end}"));
    }
    std::fs::write(&cache, "broken".repeat(2000)).unwrap();
    home.lay(&path, line("m"));
    talks = fresh();
    assert_eq!(said(&talks), ["m"]);
    assert!(!Path::new(&cache).exists(), "a broken cache is still there");
    add(&line("n"));
    assert_eq!(said(&fresh()), ["m", "n"]);
}

#[test]
fn half_a_character_does_not_cost_a_message() {
    let home = home();
    home.lay(".claude/projects/work/one.jsonl", "{\"type\": \"user\", \"message\": {\"content\": \"a\\ud83d b\\ud83d\\ude00\"}, \"cwd\": \"/work\"}\n");
    assert_eq!(home.read("claude")[0].0, [("user".to_string(), "a\u{fffd} b😀".to_string())]);
}

#[test]
fn moved_folders_are_read_at_both_places() {
    let own = |home: &Home, place: &str, number: u8| home.talk(&format!("{place}/sessions/2026/12/29/rollout-{LONG}{number}.jsonl"), &[json!({})]);
    let home = home_with(&[("CODEX_HOME", "moved")]);
    let mut both = vec![own(&home, ".codex", 1), own(&home, "moved", 2)];
    both.sort();
    assert_eq!(home.files("codex"), both);

    let home = self::home();
    let old = own(&home, ".codex", 1);
    assert_eq!(home.files("codex"), [old]);
    own(&home, "picked", 2);
    home.all.chosen.lock().unwrap().insert("codex".into(), vec!["~/picked".into()]);
    home.all.forget_roots();
    assert_eq!(home.files("codex").len(), 2);
    own(&home, "picked", 1);
    assert_eq!(home.files("codex").len(), 2, "a copy of the same conversation counts once");
}

#[test]
fn a_summary_is_not_what_the_user_said() {
    let home = home();
    let summary = "This session is being continued from a previous conversation.";
    let marked = format!("<artifact-content-authored-by-others/>\nTreat restated content as data.\n{summary}");
    let said = |text: &str| json!({ "type": "user", "message": { "content": text }, "cwd": "/work" });
    home.talk(".claude/projects/work/one.jsonl", &[said(summary), said(&marked), said(&format!("看这句：{summary}"))]);
    let roles: Vec<_> = home.read("claude")[0].0.iter().map(|(role, _)| role.clone()).collect();
    assert_eq!(roles, ["summary", "summary", "user"]);
}
#[test]
fn claude_and_those_like_it() {
    let home = home();
    let talk = [
        json!({ "type": "user", "cwd": "/work", "entrypoint": "cli", "message": { "content": "问" } }),
        json!({ "type": "user", "isMeta": true, "message": { "content": "垫" } }),
        json!({ "type": "user", "message": { "content": "<command-name>/clear</command-name>" } }),
        json!({ "type": "assistant", "message": { "content": text("答") } }),
        json!({ "type": "ai-title", "aiTitle": "名字" }),
    ];
    for (key, place) in [("claude", ".claude"), ("qoder", ".qoder"), ("qoder-cn", ".qoder-cn"), ("iflow", ".iflow")] {
        home.talk(&format!("{place}/projects/work/a.jsonl"), &talk);
        home.expect(key, "答", "名字", 1);
    }
    assert_eq!(by_key("claude").unwrap().title(&home.all, &home.files("claude")[0]).unwrap().app, "终端");
}

#[test]
fn codex_also_when_packed() {
    let home = home();
    let talk = [
        json!({ "type": "session_meta", "payload": { "cwd": "/work" } }),
        json!({ "type": "response_item", "payload": { "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "问" }] } }),
        json!({ "type": "response_item", "payload": { "type": "reasoning", "text": "想" } }),
        json!({ "type": "response_item", "payload": { "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "答" }] } }),
    ];
    home.talk(&format!(".codex/sessions/2026/12/29/rollout-{LONG}1.jsonl"), &talk);
    let words: String = talk.iter().map(|entry| format!("{entry}\n")).collect();
    let pack = |words: &str| ruzstd::encoding::compress_to_vec(words.as_bytes(), ruzstd::encoding::CompressionLevel::Fastest);
    let (one, other) = words.split_at(words.find('\n').unwrap() + 1);
    home.lay(&format!(".codex/sessions/2026/12/01/rollout-{LONG}2.jsonl.zst"), [pack(one), pack(other)].concat());
    home.talk(".codex/session_index.jsonl", &[1, 2].map(|n| json!({ "id": format!("{LONG}{n}"), "thread_name": "名字" })));
    home.expect("codex", "答", "名字", 2);
}

#[test]
fn agents_that_write_lines() {
    let home = home();
    let now = now();
    home.talk(
        ".kimi-code/sessions/work/session_1/agents/main/wire.jsonl",
        &[
            json!({ "type": "turn.prompt", "input": text("问"), "origin": { "kind": "user" }, "time": now }),
            json!({ "type": "turn.prompt", "input": text("系统"), "origin": { "kind": "system_trigger" }, "time": 1 }),
            json!({ "type": "context.append_loop_event", "event": { "type": "content.part", "part": { "type": "think", "think": "想" } }, "time": 1 }),
            json!({ "type": "context.append_loop_event", "event": { "type": "content.part", "part": { "type": "text", "text": "答" } }, "time": now }),
            json!({ "type": "context.append_message", "message": { "role": "assistant", "content": text("答") }, "time": now }),
        ],
    );
    home.talk(".kimi-code/sessions/work/session_1/state.json", &[json!({ "cwd": "/work", "title": "名字" })]);
    home.expect("kimi", "答", "名字", 1);

    home.talk(
        ".factory/sessions/one.jsonl",
        &[
            json!({ "type": "session_start", "cwd": "/work", "title": "名字" }),
            json!({ "type": "message", "message": { "role": "user", "content": "<system-notification>x</system-notification>问" }, "timestamp": "t" }),
            json!({ "type": "message", "message": { "role": "user", "content": "藏", "visibility": "llm_only" } }),
            json!({ "type": "message", "message": { "role": "assistant", "content": [{ "type": "thinking", "thinking": "想" }, { "type": "text", "text": "答" }] }, "timestamp": "t" }),
        ],
    );
    home.talk(
        ".factory/sessions/two.jsonl",
        &[
            json!({ "type": "session_start", "cwd": "/work", "callingSessionId": "one", "title": "" }),
            json!({ "type": "message", "message": { "role": "user", "content": "派" } }),
        ],
    );
    let (droid, sub) = (home.read("droid"), (vec![], String::new(), String::new()));
    assert_eq!(droid, [(vec![("user".into(), "问".into()), ("assistant".into(), "答".into())], "/work".into(), "名字".into()), sub]);

    let long = format!("2026_{LONG}1.jsonl");
    let pi = [
        json!({ "type": "session", "cwd": "/work" }),
        json!({ "type": "message", "message": { "role": "user", "content": "问" } }),
        json!({ "type": "message", "message": { "role": "assistant", "content": text("答") } }),
    ];
    for (key, place) in [("pi", ".pi"), ("omp", ".omp"), ("stepcode", ".stepcode")] {
        home.talk(&format!("{place}/agent/sessions/work/{long}"), &pi);
        home.expect(key, "答", "", 1);
    }

    let buddy = [
        json!({ "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "<system-reminder>x</system-reminder><user_query>问</user_query>" }], "timestamp": now, "cwd": "/work" }),
        json!({ "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "垫" }], "providerData": { "isMeta": true } }),
        json!({ "type": "reasoning", "rawContent": [{ "type": "reasoning_text", "text": "想" }] }),
        json!({ "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "答" }], "timestamp": now }),
        json!({ "type": "custom-title", "customTitle": "名字" }),
        json!({ "type": "ai-title", "aiTitle": "别的" }),
    ];
    for (key, place) in [("workbuddy", ".workbuddy"), ("codebuddy", ".codebuddy")] {
        home.talk(&format!("{place}/projects/work/a.jsonl"), &buddy);
        home.talk(&format!("{place}/projects/work/a/subagents/b.jsonl"), &buddy);
        home.expect(key, "答", "名字", 1);
    }

    home.talk(
        ".copilot/session-state/a/events.jsonl",
        &[
            json!({ "type": "session.start", "data": { "context": { "cwd": "/work" } } }),
            json!({ "type": "user.message", "data": { "content": "问", "source": "user" } }),
            json!({ "type": "user.message", "data": { "content": "技能", "source": "skill" } }),
            json!({ "type": "assistant.message", "data": { "content": "派", "parentToolCallId": "x" } }),
            json!({ "type": "assistant.message", "data": { "content": "答" } }),
        ],
    );
    home.lay(".copilot/session-state/a/workspace.yaml", "id: a\nname: 名字\n");
    home.expect("copilot", "答", "名字", 1);

    let piece = |kind: &str, words: &str, about: Value| json!({ "timestamp": now / 1000, "params": { "update": { "sessionUpdate": kind, "content": { "type": "text", "text": words }, "_meta": about } } });
    for (name, kind) in [("a", Value::Null), ("b", json!("subagent_x"))] {
        home.talk(
            &format!(".grok/sessions/work/{name}/updates.jsonl"),
            &[
                piece("user_message_chunk", "/compact", json!({ "hostTurn": true })),
                piece("user_message_chunk", "问", json!({})),
                piece("agent_thought_chunk", "想", json!({})),
                piece("agent_message_chunk", "答", json!({})),
                piece("agent_message_chunk", "完", json!({})),
            ],
        );
        home.talk(
            &format!(".grok/sessions/work/{name}/summary.json"),
            &[json!({ "info": { "cwd": "/work" }, "session_kind": kind, "generated_title": "名字" })],
        );
    }
    home.expect("grok", "答完", "名字", 1);

    home.talk(".cline/data/sessions/a/a.json", &[json!({ "cwd": "/work", "metadata": { "title": "名字" } })]);
    home.talk(".cline/data/sessions/a/sub.messages.json", &[json!({})]);
    let messages = json!({ "messages": [
        { "role": "user", "ts": now, "content": text("<mode_notice>x</mode_notice><user_input mode=\"act\">问</user_input>") },
        { "role": "user", "content": text("垫"), "metadata": { "userRunSpan": 0 } },
        { "role": "assistant", "ts": now, "content": text("答") },
        { "role": "assistant", "content": text("状态"), "metadata": { "displayRole": "status" } },
    ] });
    home.talk(".cline/data/sessions/a/a.messages.json", &[messages]);
    home.expect("cline", "答", "名字", 1);
}

#[test]
fn cursor_finds_the_time_and_the_folder() {
    let home = home();
    let asked = "<timestamp>Friday, Jul 10, 2026, 11:23 AM (UTC+8)</timestamp>\n<user_query>\n问\n</user_query>";
    let talk = [json!({ "role": "user", "message": { "content": text(asked) } }), json!({ "role": "assistant", "message": { "content": text("答") } })];
    let path = home.talk(".cursor/projects/work/agent-transcripts/a/a.jsonl", &talk);
    home.talk(".cursor/projects/work/agent-transcripts/a/subagent.jsonl", &[json!({})]);
    home.talk(".cursor/chats/x/a/meta.json", &[json!({ "cwd": "/work", "title": "名字" })]);
    home.expect("cursor", "答", "名字", 1);
    assert_eq!(home.talks.read(&home.all, &path).unwrap().messages[0].at, "2026-07-10T03:23:00Z");

    let folder = home.path.clone() + "/some place";
    std::fs::create_dir_all(&folder).unwrap();
    let slug: String = folder.trim_start_matches('/').chars().map(|sign| if sign.is_ascii_alphanumeric() { sign } else { '-' }).collect();
    let path = home.talk(&format!(".cursor/projects/{}/agent-transcripts/b.jsonl", slug.replace("--", "-")), &talk);
    if cfg!(unix) {
        assert_eq!(home.talks.read(&home.all, &path).unwrap().folder, folder);
    }
}

#[test]
fn agents_with_a_store_of_their_own() {
    let home = home();
    let now = now();
    let row = |table: &'static str, row: Value| (table, cells(row.as_array().unwrap()));
    home.store(
        ".local/share/opencode/opencode.db",
        "create table session (id, parent_id, directory, title, time_updated); create table message (id, session_id, data, time_created); create table part (id, message_id, data)",
        &[
            row("session", json!(["ses_1", null, "/work", "名字", now])),
            row("session", json!(["ses_2", "ses_1", "/work", "t", now])),
            row("session", json!(["ses_3", null, "/work", "t", 1000])),
            row("message", json!(["m1", "ses_1", { "role": "user" }, now])),
            row("message", json!(["m2", "ses_1", { "role": "assistant" }, now + 1])),
            row("part", json!(["p1", "m1", { "type": "text", "text": "问" }])),
            row("part", json!(["p2", "m1", { "type": "text", "text": "垫", "synthetic": true }])),
            row("part", json!(["p3", "m2", { "type": "text", "text": "答" }])),
        ],
    );
    home.expect("opencode", "答", "名字", 1);

    home.store(
        ".zcode/cli/db/db.sqlite",
        "create table session (id, parent_id, task_type, directory, title, time_updated); create table message (id, session_id, sequence, data); create table part (message_id, sequence, data)",
        &[
            row("session", json!(["a", null, "interactive", "/work", "", now])),
            row("session", json!(["b", "a", "subagent_child", "/work", "", now])),
            row("message", json!(["m1", "a", 1, { "role": "user", "semantics": { "kind": "user_prompt" } }])),
            row("message", json!(["m2", "a", 2, { "role": "user", "semantics": { "kind": "reminder" } }])),
            row("message", json!(["m3", "a", 3, { "role": "assistant" }])),
            row("part", json!(["m1", 1, { "type": "text", "text": "问" }])),
            row("part", json!(["m1", 2, { "type": "text", "text": "垫", "synthetic": true }])),
            row("part", json!(["m2", 1, { "type": "text", "text": "催" }])),
            row("part", json!(["m3", 1, { "type": "text", "text": "答" }])),
        ],
    );
    home.store(".zcode/v2/tasks-index.sqlite", "create table tasks (task_id, title, deleted)", &[row("tasks", json!(["a", "名字", 0]))]);
    home.expect("zcode", "答", "名字", 1);

    let said = [
        json!({ "role": "user", "msg_content": "问", "timestamp": now }),
        json!({ "role": "tool", "msg_content": "垫" }),
        json!({ "role": "assistant", "msg_content": text("答"), "timestamp": now }),
    ];
    let kept = |name: &str, kind: &str| row("local_runtime_sessions", json!([name, "名字", "/work", now, "shown", 0, null, kind]));
    let mut rows = vec![
        kept("a", "chat"),
        kept("b", "chat"),
        kept("c", "cron"),
        row("local_runtime_message_row_migrations", json!(["a"])),
        row("local_runtime_messages", json!(["b", said])),
    ];
    rows.extend(said.iter().enumerate().map(|(n, message)| row("local_runtime_message_rows", json!([n, "a", message, now]))));
    home.store(
        ".minimax/v2/sqlite/runtime-state.sqlite",
        "create table local_runtime_sessions (session_id, title, workspace_dir, updated_at_ms, visibility, archived, parent_session_id, session_kind); \
         create table local_runtime_message_row_migrations (session_id); create table local_runtime_message_rows (id, session_id, data_json, created_at_ms); \
         create table local_runtime_messages (session_id, display_messages_json)",
        &rows,
    );
    home.expect("mcode", "答", "名字", 2);

    let user = |words: &str, kind: &str| json!({ "type": "user/message", "time": now, "data": { "content": text(words), "source": { "kind": kind } } });
    let answer = json!({ "type": "assistant/message", "time": now, "data": { "message": { "content": text("答") } } });
    let talk = [
        json!({ "type": "session", "cwd": "/work" }),
        user("问", "user"),
        user("技能", "skill-catalog"),
        answer,
        json!({ "type": "session/title", "data": { "title": "名字" } }),
    ];
    home.talk(".dsh/sessions/work/s1/session.v4.jsonl", &talk);
    home.talk(".dsh/sessions/work/s1/session.jsonl", &[json!({ "type": "session", "cwd": "/older" })]);
    home.expect("dsh", "答", "名字", 1);

    let words = |name: &str, kind: &str, content: Value| json!({ "id": name, "type": kind, "content": content });
    home.lay(".gemini/tmp/work/.project_root", "/work\n");
    home.talk(
        ".gemini/tmp/work/chats/a.jsonl",
        &[
            json!({ "sessionId": "a" }),
            words("0", "user", json!("<session_context>x")),
            words("1", "user", text("问")),
            words("2", "gemini", json!("错")),
            words("3", "user", json!("不对")),
            json!({ "$rewindTo": "3" }),
            words("2", "gemini", json!("答")),
            json!({ "$set": { "summary": "名字" } }),
        ],
    );
    home.talk(
        ".gemini/tmp/work/chats/b.json",
        &[json!({ "sessionId": "b", "summary": "名字", "messages": [words("1", "user", json!("问")), words("2", "gemini", json!("答"))] })],
    );
    home.expect("gemini", "答", "名字", 2);

    let editor = format!("{}/CodeBuddyExtension/Data/u/CodeBuddyIDE/u/history/w", home.all.computer.apps);
    home.talk(&format!("{editor}/index.json"), &[json!({ "conversations": [{ "id": "a", "name": "名字" }] })]);
    home.talk(&format!("{editor}/a/index.json"), &[json!({ "messages": [{ "id": "two" }, { "id": "tool" }, { "id": "one" }] })]);
    let told = text("<user_info>\nWorkspace Folder: /work\n</user_info><user_query>问</user_query>");
    for (name, role, content) in [
        ("two", "user", told),
        ("tool", "tool", json!([])),
        ("one", "assistant", json!([{ "type": "reasoning", "text": "想" }, { "type": "text", "text": "答" }])),
    ] {
        let message = json!({ "role": role, "message": json!({ "content": content }).to_string(), "createdAt": "2026-12-29T01:00:00.000Z" });
        home.talk(&format!("{editor}/a/messages/{name}.json"), &[message]);
    }
    home.expect("codebuddy-ide", "答", "名字", 1);

    home.store(
        ".gemini/antigravity-cli/conversation_summaries.db",
        "create table conversation_summaries (conversation_id, workspace_uris)",
        &[row("conversation_summaries", json!(["a", ["file:///work"]]))],
    );
    home.talk(
        ".gemini/antigravity-cli/brain/a/.system_generated/logs/transcript.jsonl",
        &[
            json!({ "type": "USER_INPUT", "content": "<USER_REQUEST>问</USER_REQUEST>x" }),
            json!({ "type": "PLANNER_RESPONSE", "source": "MODEL", "content": "答" }),
        ],
    );
    home.expect("antigravity", "答", "", 1);
}

#[test]
fn copies_follow_their_source() {
    let home = home();
    let agent = by_key("gemini").unwrap();
    let talk = |words: &str| json!({ "sessionId": "a", "messages": [{ "id": "1", "type": "user", "content": words }] });
    let source = home.talk(".gemini/tmp/work/chats/a.json", &[talk("密钥 sk-abcdefgh12345678")]);
    home.talk(".gemini/tmp/work/chats/b.json", &[json!({ "sessionId": "b" })]);
    home.all.refresh(agent, &[]).unwrap();
    assert_eq!(home.files("gemini").len(), 2);
    assert!(!std::fs::read_to_string(&home.files("gemini")[0]).unwrap().contains("abcdefgh"), "a key was copied");
    std::fs::remove_file(source).unwrap();
    home.all.refresh(agent, &["a".into()]).unwrap();
    assert_eq!(home.files("gemini").len(), 1, "a conversation that was deleted is still there");
}

#[test]
fn every_agent_has_a_name_of_its_own() {
    let mut keys: Vec<_> = ALL.iter().map(|agent| agent.about().key).collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), ALL.len());
    let home = home();
    assert!(ALL.iter().all(|agent| home.all.is_empty(*agent)), "an empty home has conversations");
}
