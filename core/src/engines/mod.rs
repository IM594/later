//! Who judges what is worth keeping: a model command the user already has, or an API of their own. One file per engine; to support another, list it in `ALL`.
mod api;
mod claude;
mod codex;
mod doubao;

use crate::later::Later;
use crate::system::which;
use crate::text::{first, json, Json};
use crate::{pattern, Result};
use serde_json::{json, Value};
use std::process::{Command, Output};
use std::time::Duration;

pub use api::{host, saved_key};

pub static ALL: [&dyn Engine; 4] = [&claude::Claude, &codex::Codex, &doubao::Doubao, &api::Api];
pub fn by_key(key: &str) -> Option<&'static dyn Engine> {
    ALL.into_iter().find(|engine| engine.about().key == key)
}

pub struct About {
    pub key: &'static str,
    pub name: &'static str,
    pub command: &'static str,
    /// One looks through conversations, one decides, and a quick one listens to what is said to a card; all can be set by hand in `config.json`.
    pub models: [&'static str; 3],
}

pub trait Engine: Sync {
    fn about(&self) -> &About;
    fn is_here(&self) -> bool {
        which(self.about().command).is_some()
    }
    /// What can be chosen from, as keys and names; empty where the user names the model.
    fn choices(&self, later: &Later) -> Result<Vec<(String, String)>>;
    fn ask(&self, later: &Later, question: &Question) -> Result<Value>;
}
fn named(choices: &[(&str, &str)]) -> Vec<(String, String)> {
    choices.iter().map(|(key, name)| (key.to_string(), name.to_string())).collect()
}
/// The model that looks through conversations, decides or listens, whether the user has set it or not.
pub fn model<'a>(engine: &dyn Engine, config: &'a Value, part: usize) -> &'a str {
    let api = &config["api"];
    let set = match (engine.about().key, part) {
        ("api", 1) => api.either(["judge", "model"]),
        ("api", _) => api.text("model"),
        _ => config.text(["finder", "judge", "listener"][part]),
    };
    if set.is_empty() {
        engine.about().models[part]
    } else {
        set
    }
}
/// What finds and what decides can be chosen from: the usual one is marked, and one set by hand is always among them.
pub fn models(later: &Later, engine: &dyn Engine) -> Result<Value> {
    let (choices, id) = (engine.choices(later)?, |key: &str| key.split('@').next().unwrap_or_default().to_string());
    let of = |part: usize| {
        let (chosen, usual) = (model(engine, &later.config.0, part), engine.about().models[part]);
        let mut all: Vec<_> = choices
            .iter()
            .map(|(key, name)| {
                (
                    if id(key) == id(chosen) {
                        chosen.to_string()
                    } else if id(key) == id(usual) {
                        usual.to_string()
                    } else {
                        key.clone()
                    },
                    name.clone(),
                )
            })
            .collect();
        if !all.is_empty() && !all.iter().any(|(key, _)| key == chosen) {
            all.push((chosen.to_string(), id(chosen)));
        }
        let entries = all.into_iter().map(|(key, name)| json!({ "isUsual": id(&key) == id(usual), "isChosen": key == chosen, "key": key, "name": name }));
        entries.collect::<Vec<_>>()
    };
    Ok(json!({ "finder": of(0), "judge": of(1) }))
}
pub struct Question<'a> {
    pub model: &'a str,
    pub system: &'a str,
    pub text: &'a str,
    pub schema: &'a Value,
    /// What is set, or about to be when an engine is tried.
    pub config: &'a Value,
}

/// `why` is one of login, quota, busy, model, key, address, missing, format or other, so that the user is told what to do about it.
#[derive(Debug)]
pub struct Trouble {
    pub why: &'static str,
    detail: String,
}
impl Trouble {
    pub fn new(why: &'static str, detail: &str) -> Trouble {
        Trouble { why, detail: detail.to_string() }
    }
    /// Told by what a command says when it fails.
    pub fn told_by(words: &str) -> Trouble {
        const SIGNS: [(&str, &[&str]); 4] = [
            ("busy", &["capacity_exceeded", "overloaded"]),
            ("quota", &["usage limit", "rate limit", "rate_limit", "quota", "insufficient", "credit balance", "too many requests", "429", "额度", "余额"]),
            ("login", &["/login", "not logged in", "log in", "login", "unauthorized", "401", "authentication", "oauth", "invalid api key", "未登录", "登录"]),
            ("model", &["model_not_found", "not supported", "does not exist", "model not found", "no access to model", "不支持此模型"]),
        ];
        let low = words.to_lowercase();
        let why = SIGNS.iter().find(|(_, signs)| signs.iter().any(|sign| low.contains(sign))).map_or("other", |(why, _)| why);
        Trouble::new(why, words)
    }
}
impl std::fmt::Display for Trouble {
    fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(out, "later: model call failed ({}): {}", self.why, first(&self.detail, 300))
    }
}
impl std::error::Error for Trouble {}
pub fn why(error: &(dyn std::error::Error + Send + Sync + 'static)) -> &'static str {
    error.downcast_ref::<Trouble>().map_or("other", |trouble| trouble.why)
}

fn check(value: &Value, schema: &Value, place: &str) -> std::result::Result<(), String> {
    let fits = |kind: &Value| match kind.as_str().unwrap_or_default() {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "integer" => value.is_i64() || value.is_u64(),
        "boolean" => value.is_boolean(),
        _ => value.is_null(),
    };
    let kinds = &schema["type"];
    if !kinds.as_array().map_or_else(|| fits(kinds), |kinds| kinds.iter().any(fits)) {
        return Err(format!("{place} is not {kinds}"));
    }
    if schema["enum"].as_array().is_some_and(|allowed| !allowed.contains(value)) {
        return Err(format!("{place} is not one of {}", schema["enum"]));
    }
    if value.is_object() {
        if let Some(missing) = schema["required"].as_array().into_iter().flatten().find(|name| value.get(name.as_str().unwrap_or_default()).is_none()) {
            return Err(format!("{place}.{missing} is missing"));
        }
        for (name, inner) in schema["properties"].as_object().into_iter().flatten() {
            if let Some(value) = value.get(name) {
                check(value, inner, &format!("{place}.{name}"))?;
            }
        }
    }
    value.as_array().into_iter().flatten().enumerate().try_for_each(|(n, entry)| check(entry, &schema["items"], &format!("{place}[{n}]")))
}
fn checked(value: Value, schema: &Value) -> Result<Value> {
    check(&value, schema, "answer").map_err(|error| Trouble::new("format", &error))?;
    Ok(value)
}
/// The JSON object somewhere in an answer.
fn parsed(content: &str, schema: &Value) -> Result<Value> {
    let words = pattern!("(?s)<think>.*?</think>").replace_all(content, "");
    let found = pattern!(r"(?s)\{.*\}").find(&words).map_or("", |found| found.as_str());
    checked(serde_json::from_str(found).map_err(|error| Trouble::new("format", &error.to_string()))?, schema)
}

const RULES: &str = "不要使用任何工具，不要读写文件，只根据下面的文字回答。只输出一个 JSON 对象，不加解释，不加代码块。它必须符合这个 JSON Schema：\n";
/// The question for a model that has to be told in words which form its answer takes.
fn with_form(question: &Question) -> String {
    format!("{RULES}{}\n\n{}", json(question.schema), question.text)
}

/// Runs a model command where there is nothing to read, with only what it needs to reach its model.
fn run(later: &Later, command: &mut Command, input: &str, seconds: u64) -> Result<Output> {
    let folder = later.path("empty");
    std::fs::create_dir_all(&folder)?;
    crate::system::run(command.current_dir(folder).envs(later.agents.surroundings()), input, later.within(Duration::from_secs(seconds)))
}
fn output(done: &Output) -> (String, String) {
    (String::from_utf8_lossy(&done.stdout).into_owned(), String::from_utf8_lossy(&done.stderr).into_owned())
}

/// One short question to each of the two models; only an engine that answers is taken. Gives back what is to be saved.
pub fn attempt(later: &Later, engine: &dyn Engine, config: &Value) -> Result<Value> {
    let schema = json!({ "type": "object", "required": ["word"], "properties": { "word": { "type": "string" } } });
    if !engine.is_here() {
        return Err(Trouble::new("missing", "").into());
    }
    let is_api = engine.about().key == "api";
    let places = if is_api { api::addresses(config["api"].text("address")) } else { vec![String::new()] };
    let mut last = Trouble::new("address", "");
    for place in places {
        let mut config = config.clone();
        if is_api {
            config["api"]["address"] = place.into();
        }
        let (finder, judge) = (model(engine, &config, 0), model(engine, &config, 1));
        let ask = |model: &str| engine.ask(later, &Question { model, system: "照要求回答。", text: "word 填“好”。", schema: &schema, config: &config });
        match ask(finder).and_then(|answer| if judge == finder { Ok(answer) } else { ask(judge) }) {
            Ok(_) => return Ok(config),
            Err(error) if why(&*error) == "address" => last = Trouble::new("address", &error.to_string()),
            Err(error) => return Err(if error.is::<Trouble>() { error } else { Trouble::new("other", &error.to_string()).into() }),
        }
    }
    Err(last.into())
}
