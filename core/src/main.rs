//! The `later` command, for the app, for agents and for any scheduler.
use clap::{Args, Parser, Subcommand};
use later_core::agents::{by_key, ALL};
use later_core::dates::shown;
use later_core::items::{self, by_id, entries, finish, insert, is_open, list, patch, refresh, refuse, replaceable};
use later_core::later::Later;
use later_core::link::{is_linked, link, Package, State};
use later_core::system::{changed, folder_of, is_dir, is_met, open, openable, real, seconds, Computer};
use later_core::text::{clock, hide, json, plain, Json};
use later_core::{engines, handoff, sent, Result};
use serde_json::{json, Value};
use std::process::ExitCode;

/// Personal to-do panel. Every new item is reviewed; most are refused on purpose.
#[derive(Parser)]
#[command(name = "later", infer_long_args = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// offer one item that only the user can move forward
    Add(Box<Add>),
    /// cross off an item
    Done {
        id: String,
        #[arg(long)]
        how: Option<String>,
    },
    /// mark a condition as met
    Fire { id: String },
    /// open items and conditions
    List,
    /// which agents are read, and where
    Agents,
    /// read an agent from another folder as well
    Folder {
        #[arg(value_parser = ALL.map(|agent| agent.about().key))]
        agent: String,
        folder: String,
    },
    /// put this command and the skill where agents find them, or take them away
    Link { state: State },
    /// print the settings the app shows
    Settings,
    /// print what models were asked in the last week, or one question in full
    Sent { id: Option<i64> },
    /// forget what was read and sent; the items stay
    Clear,
    /// save quiet hours and skipped folders, JSON on stdin
    Prefer,
    /// cross off what the computer can see is done
    Settle,
    /// print everything a new agent needs for an item, JSON on stdin
    Handoff,
    /// open what an item points to, JSON on stdin
    Open,
    /// apply a change from the app, JSON on stdin
    Patch,
}

#[derive(Args)]
struct Add {
    /// starts with a verb, at most 16 characters
    title: String,
    /// the only sentence the user sees: clear to someone who remembers nothing, at most 45 characters
    #[arg(long)]
    ask: String,
    /// button text for --reply, such as 合并
    #[arg(long)]
    yes: Option<String>,
    /// button text for finished, such as 交了
    #[arg(long)]
    did: Option<String>,
    /// https page, settings link, app or document the user needs
    #[arg(long)]
    open: Option<String>,
    /// button text for --open, such as 打开稿子
    #[arg(long)]
    open_label: Option<String>,
    /// read-only shell command that exits 0 once the matter is settled; the item then disappears by itself
    #[arg(long)]
    gone: Option<String>,
    /// where it stands
    #[arg(long)]
    stop: String,
    /// the one concrete next step for the user
    #[arg(long)]
    next: String,
    /// what is lost if it is forgotten
    #[arg(long)]
    why: String,
    /// YYYY-MM-DD
    #[arg(long)]
    due: Option<String>,
    /// wait for this: YYYY-MM-DD, "YYYY-MM-DD HH:MM", an id from list, or a short phrase
    #[arg(long)]
    when: Option<String>,
    /// with a new --when phrase: shell command that exits 0 once it is met; run every 10 minutes
    #[arg(long)]
    check: Option<String>,
    /// the user's own words asking for this reminder; skips the review
    #[arg(long)]
    asked: Option<String>,
    /// one-line answer that lets this session continue
    #[arg(long)]
    reply: Option<String>,
    /// handoff text for a new session
    #[arg(long)]
    prompt: Option<String>,
    #[arg(long)]
    proj: Option<String>,
    #[arg(long)]
    session: Option<String>,
}

fn main() -> ExitCode {
    let command = Cli::parse().command;
    match Later::new(Computer::this()).and_then(|later| run(&later, command)) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(later: &Later, command: Command) -> Result<ExitCode> {
    std::env::set_var("PATH", later.search_path());
    match command {
        Command::Add(words) => add(later, *words)?,
        Command::Done { id, how } => {
            let title = later.change(|data| {
                let item = items::by_id_mut(data, "items", &id).ok_or(format!("later: no item {id}"))?;
                finish(item, how.as_deref().filter(|how| !how.is_empty()).unwrap_or("Agent 做完了"));
                Ok(item.text("title").to_string())
            })?;
            later.log(json!({ "kind": "done", "title": title }));
            println!("已划掉：{title}");
        }
        Command::Fire { id } => {
            let name = later.change(|data| {
                let name = by_id(data, "triggers", &id).ok_or(format!("later: no condition {id}"))?.text("name").to_string();
                if let Some((title, body)) = items::fire(data, &id) {
                    list(data, "notices").push(json!({ "title": title, "body": body, "since": seconds() }));
                }
                Ok(name)
            })?;
            println!("条件已满足：{name}");
        }
        Command::List => {
            let data = later.items()?;
            let waits: Vec<_> = entries(&data, "triggers").filter(|trigger| !trigger["fired"].is_set()).collect();
            for item in entries(&data, "items").filter(|item| is_open(item)) {
                let waited = waits.iter().find(|trigger| trigger.text("id") == item.text("trigger")).map_or("", |trigger| trigger.text("name"));
                let when = [waited, item.text("from"), item.text("due"), "现在能做"].into_iter().find(|text| !text.is_empty()).unwrap();
                println!("{} | {} | {when}", item.text("id"), item.text("title"));
            }
            println!("\n条件： {}", waits.iter().map(|trigger| format!("{}={}", trigger.text("id"), trigger.text("name"))).collect::<Vec<_>>().join("；"));
        }
        Command::Agents => {
            for agent in ALL {
                later.agents.refresh(agent, &[])?;
                let files = later.agents.files(agent);
                let Some(latest) = files.values().filter_map(|path| changed(path).ok()).reduce(f64::max) else { continue };
                let places: Vec<_> = later.agents.places_of(agent).iter().filter(|place| is_dir(place)).cloned().collect();
                println!("{}：{} 段对话，最近 {}，在 {}", agent.about().name, files.len(), shown(&clock(latest * 1000.0)), places.join("、"));
            }
        }
        Command::Folder { agent, folder } => choose_folder(later, &agent, &folder)?,
        Command::Link { state } => {
            if let Some(why) = link(later, &Package::this()?, state)? {
                println!("{why}");
                return Ok(ExitCode::FAILURE);
            }
        }
        Command::Settings => println!("{}", json(&settings(later)?)),
        Command::Sent { id } => println!("{}", json(&id.filter(|id| *id != 0).map_or_else(|| sent::all(later), |id| sent::one(later, id))?)),
        Command::Clear => {
            sent::clear(later)?;
            let lock = std::fs::File::create(later.path("cursors.json.lock"))?;
            lock.lock()?;
            later.talks.keep(|_| false);
            later.talks.shrink();
        }
        Command::Prefer => prefer(later, &asked()?)?,
        Command::Settle => settle(later)?,
        Command::Handoff => {
            let request = asked()?;
            print!("{}", handoff::handoff(later, request.text("id"), request.text("text"))?);
        }
        Command::Open => {
            let (request, data) = (asked()?, later.items()?);
            let item = by_id(&data, "items", request.text("id")).unwrap_or(&Value::Null);
            let is_offered = entries(item, "buttons").any(|button| button.text("do") == "open" && button["with"] == request["target"]);
            let target = openable(request.text("target"), &later.agents.computer).filter(|_| is_offered);
            open(&target.ok_or("later: this cannot be opened")?)?;
        }
        Command::Patch => {
            let change = asked()?;
            later.change(|data| {
                patch(data, &change);
                Ok(())
            })?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// What the app has to say, as JSON on stdin.
fn asked() -> Result<Value> {
    Ok(serde_json::from_reader(std::io::stdin().lock())?)
}

fn current_session() -> Option<String> {
    let named = |(variable, source)| std::env::var(variable).ok().filter(|id| !id.is_empty()).map(|id| format!("{source}:{id}"));
    [("CODEX_THREAD_ID", "codex"), ("CLAUDE_CODE_SESSION_ID", "claude")].into_iter().find_map(named)
}

fn add(later: &Later, words: Add) -> Result<()> {
    let projects: Vec<_> = later.config.projects().into_iter().map(|(_, name)| name).chain([later.config.project("")]).collect();
    if let Some(unknown) = words.proj.as_ref().filter(|project| !projects.contains(project)) {
        eprintln!("later: --proj must be one of {}, not {unknown}", projects.join(", "));
        std::process::exit(2);
    }
    if words.why.trim().is_empty() || words.next.trim().is_empty() {
        return Err("later: --why and --next must not be empty".into());
    }
    if words.open.as_ref().is_some_and(|target| !target.is_empty() && openable(target, &later.agents.computer).is_none()) {
        return Err("later: --open takes an https page, a settings link, an app or a document that exists".into());
    }
    let kind = if words.reply.as_ref().is_some_and(|reply| !reply.is_empty()) { "reply" } else { "do" };
    let mut candidate = json!({
        "title": words.title, "ask": words.ask, "yes": words.yes, "did": words.did, "open": words.open, "open_label": words.open_label, "gone": words.gone, "stop": words.stop,
        "next": words.next, "why": words.why, "due": words.due, "when": words.when, "reply": words.reply, "prompt": words.prompt, "kind": kind,
    });
    for value in candidate.as_object_mut().unwrap().values_mut() {
        if let Some(text) = value.as_str() {
            *value = hide(text).into();
        }
    }
    candidate["check"] = words.check.into();
    let key = words.session.filter(|key| !key.is_empty()).or_else(current_session);
    let project = words.proj.unwrap_or_else(|| later.config.project(&std::env::current_dir().unwrap_or_default().to_string_lossy()));
    let verdict = json!({ "keep": true, "loss": words.why, "urgent": false });
    if let Some(quote) = words.asked.filter(|quote| !quote.is_empty()) {
        let files = later.files(&ALL);
        let talk = key.as_ref().and_then(|key| files.get(key)).map(|path| later.read(path)).transpose()?;
        let is_said = talk.is_some_and(|talk| talk.messages.iter().any(|message| message.role == "user" && plain(&message.text).contains(&plain(&quote))));
        if plain(&quote).chars().count() < 4 || !is_said {
            return Err("later: --asked must quote the user's own words from this session".into());
        }
        candidate["quote"] = quote.into();
    }
    if !verdict["keep"].is_set() {
        later.change(|data| {
            refuse(data, &candidate, &verdict, key.as_deref(), &project, "Agent 写的");
            Ok(())
        })?;
        later.log(json!({ "kind": "refused", "title": words.title, "loss": verdict["loss"], "session": key }));
        println!("没有收进面板：{}。不用重试，也不用改写后再写。", verdict.text("loss"));
        return Ok(());
    }
    let (old, new) = later.change(|data| {
        let old = replaceable(data, verdict.text("same"));
        let new = match &old {
            Some(id) => {
                refresh(data, id, &candidate, &verdict, key.as_deref());
                None
            }
            None => insert(data, &candidate, &verdict, key.as_deref(), &project, "Agent 写的").map(|item| item.text("id").to_string()),
        };
        if let Some(item) = old.as_ref().or(new.as_ref()).and_then(|id| items::by_id_mut(data, "items", id)) {
            handoff::trace(later, item, &later.files(&ALL));
        }
        Ok((old, new))
    })?;
    let kind = if old.is_some() {
        "refreshed"
    } else if new.is_some() {
        "kept"
    } else {
        "duplicate"
    };
    later.log(json!({ "kind": kind, "title": words.title, "session": key }));
    match (old, new) {
        (Some(id), _) => println!("面板里已有这件事，换成了最新情况：{id}"),
        (_, Some(id)) => println!("已收进面板：{id}"),
        _ => println!("面板里已经有这件事"),
    }
    Ok(())
}

/// Any folder in or above the right one will do.
fn choose_folder(later: &Later, key: &str, folder: &str) -> Result<()> {
    let (agent, folder) = (by_key(key).unwrap(), real(&later.agents.computer.expanded(folder)));
    let before = later.agents.chosen.lock().unwrap().get(key).cloned().unwrap_or_default();
    let holds = |candidate: &&str| {
        later.agents.chosen.lock().unwrap().insert(key.to_string(), vec![candidate.to_string()]);
        later.agents.forget_roots();
        later.agents.is_kept_in(agent, candidate)
    };
    let found = [folder.as_str(), folder_of(&folder), folder_of(folder_of(&folder))].into_iter().filter(|candidate| candidate.contains('/')).find(holds);
    let found = found.ok_or_else(|| format!("later: no {} conversations in {folder}", agent.about().name))?;
    let mut folders = later.config.0["folders"].as_object().cloned().unwrap_or_default();
    folders.insert(key.to_string(), [found.to_string()].into_iter().chain(before.into_iter().filter(|other| other != found)).collect());
    later.save_settings(json!({ "folders": folders }))?;
    later.change(|data| {
        list(data, "unread").retain(|unread| unread.text("key") != key);
        Ok(())
    })?;
    println!("{}：{found}", agent.about().name);
    Ok(())
}

fn settings(later: &Later) -> Result<Value> {
    let (config, read) = (&later.config.0, later.read_agents());
    let agents = ALL.into_iter().filter_map(|agent| {
        let about = agent.about();
        if !read.iter().any(|other| other.about().key == about.key) {
            return Some(json!({ "key": about.key, "name": about.name, "isRead": false }));
        }
        let (files, places) = (later.agents.files(agent), later.agents.places_of(agent));
        let latest = files.values().filter_map(|path| changed(path).ok()).reduce(f64::max);
        let place = places.iter().find(|place| is_dir(place));
        (!later.agents.is_empty(agent)).then(|| json!({ "key": about.key, "name": about.name, "isRead": true, "place": place, "latest": latest }))
    });
    let engines = engines::ALL.iter().filter(|engine| engine.key != "api" && engine.is_here()).map(|engine| json!({ "key": engine.key, "name": engine.name }));
    let has_key = std::fs::read_to_string(later.path("api-key")).is_ok_and(|key| !key.trim().is_empty());
    Ok(json!({
        "engine": config["engine"], "here": engines.collect::<Vec<_>>(), "linked": is_linked(later, &Package::this()?), "address": config["api"].text("address"), "model": config["api"].text("model"),
        "hasKey": has_key, "quiet": config["quiet"], "perDay": config["notices_per_day"], "skip": config["skip_folders"], "agents": agents.collect::<Vec<_>>(),
    }))
}

fn prefer(later: &Later, request: &Value) -> Result<()> {
    let names = [("quiet", "quiet"), ("perDay", "notices_per_day"), ("skip", "skip_folders"), ("unread", "skip_agents")];
    let change = names.into_iter().filter_map(|(key, name)| Some((name.to_string(), request.get(key)?.clone())));
    later.save_settings(Value::Object(change.collect()))?;
    // Of an agent that is no longer read nothing stays behind but what an open item still points to.
    let data = later.items()?;
    for agent in entries(request, "unread").filter_map(|key| by_key(key.as_str()?)) {
        for (key, path) in later.files(&[agent]) {
            let is_waited = entries(&data, "items").any(|item| is_open(item) && item.text("key") == key);
            if path.starts_with(&format!("{}/", later.agents.computer.root)) && !is_waited {
                std::fs::remove_file(path)?;
            }
        }
    }
    Ok(())
}

/// Run when the window comes up, so that nobody has to report what the computer can see for itself.
fn settle(later: &Later) -> Result<()> {
    let data = later.items()?;
    let waiting: Vec<_> = entries(&data, "items").filter(|item| is_open(item) && item["gone"].is_set()).collect();
    let mut over = vec![];
    for some in waiting.chunks(4) {
        std::thread::scope(|scope| {
            let looks: Vec<_> = some.iter().map(|item| scope.spawn(|| is_met(item.text("gone")).unwrap_or(false))).collect();
            over.extend(some.iter().zip(looks).filter_map(|(item, look)| look.join().unwrap_or(false).then(|| item.text("id"))));
        });
    }
    if over.is_empty() {
        return Ok(());
    }
    later.change(|data| {
        for item in list(data, "items").iter_mut().filter(|item| is_open(item) && over.contains(&item.text("id"))) {
            finish(item, "查到已经好了");
            later.log(json!({ "kind": "gone", "title": item["title"] }));
        }
        Ok(())
    })
}
