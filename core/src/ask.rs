//! The only way a question about the user's things reaches a model; every one is put on record.
use crate::engines::{by_key, why, Engine, Question, Trouble};
use crate::later::Later;
use crate::text::{json_indented, Json};
use crate::{sent, Result};
use serde_json::{json, Value};

#[derive(Clone, Copy)]
pub enum Part {
    /// Looks through conversations.
    Finder,
    /// Decides what is worth keeping.
    Judge,
    /// Listens to what is said to a card.
    Listener,
}

/// What is asked, told in a few words for the record.
pub struct Purpose<'a> {
    pub part: Part,
    pub what: &'static str,
    pub about: &'a str,
}

/// `came` puts the answer into a few words.
pub fn ask(later: &Later, purpose: Purpose, system: &str, text: &str, schema: &Value, came: impl Fn(&Value) -> String) -> Result<Value> {
    let engine = later.engine().ok_or("later: no engine")?;
    let (about, config, part) = (engine.about(), &later.config.0, purpose.part as usize);
    let set = if about.key == "api" { config["api"].text("model") } else { config.text(["finder", "judge", "listener"][part]) };
    let model = if set.is_empty() { about.models[part] } else { set };
    let record = |came: &str, answer: &str| sent::remember(later, about.name, model, &purpose, came, system, text, answer);
    let question = Question { model, system, text, schema, config };
    let answer = if engine.is_here() { engine.ask(later, &question) } else { Err(Trouble::new("missing", "").into()) };
    match answer {
        Ok(answer) => {
            *later.trouble.lock().unwrap() = Some("");
            record(&came(&answer), &json_indented(&answer, 2));
            later.log(json!({ "kind": "asked", "engine": about.key, "model": model }));
            Ok(answer)
        }
        Err(error) => {
            if error.is::<Trouble>() {
                *later.trouble.lock().unwrap() = Some(why(&*error));
                record("请求失败", &error.to_string());
            }
            Err(error)
        }
    }
}

impl Later {
    /// Who judges; without anybody nothing is read and nothing is sent.
    pub fn engine(&self) -> Option<&'static dyn Engine> {
        by_key(self.config.engine())
    }
}
