use super::{checked, named, output, run, About, Engine, Question, Trouble};
use crate::later::Later;
use crate::system::program;
use crate::text::{json, Json};
use crate::Result;
use serde_json::Value;

pub struct Claude;

impl Engine for Claude {
    fn about(&self) -> &About {
        &About { key: "claude", name: "Claude Code", command: "claude", models: ["haiku", "sonnet", "haiku"] }
    }

    fn choices(&self, _later: &Later) -> Result<Vec<(String, String)>> {
        Ok(named(&[("haiku", "Haiku"), ("sonnet", "Sonnet"), ("opus", "Opus")]))
    }
    fn ask(&self, later: &Later, question: &Question) -> Result<Value> {
        let mut command = program("claude");
        command.args([
            "-p",
            "--model",
            question.model,
            "--safe-mode",
            "--tools",
            "",
            "--no-session-persistence",
            "--strict-mcp-config",
            "--output-format",
            "json",
        ]);
        command.args(["--system-prompt", question.system, "--json-schema", &json(question.schema)]);
        let (said, error) = output(&run(later, &mut command, question.text, 240)?);
        let Ok(answer) = serde_json::from_str::<Value>(&said) else { return Err(Trouble::told_by(if error.is_empty() { &said } else { &error }).into()) };
        let answer = answer.as_array().and_then(|all| all.last()).unwrap_or(&answer);
        if answer["is_error"].is_set() || !answer["structured_output"].is_object() {
            return Err(Trouble::told_by(&answer["result"].as_str().map_or_else(|| answer["result"].to_string(), str::to_string)).into());
        }
        checked(answer["structured_output"].clone(), question.schema)
    }
}
