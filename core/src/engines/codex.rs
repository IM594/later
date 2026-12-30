use super::{named, output, parsed, run, About, Engine, Question, Trouble};
use crate::later::Later;
use crate::system::{is_dir, make_private_folder, program};
use crate::text::{json, last};
use crate::{agents, pattern, Result};
use serde_json::Value;

pub struct Codex;

/// A folder that is gone once it is no longer needed.
struct Folder(String);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The shape Codex insists on: every field named as required and none besides.
fn strict(schema: &Value) -> Value {
    let mut schema = schema.clone();
    if let Some(fields) = schema["properties"].as_object().cloned() {
        schema["required"] = fields.keys().cloned().collect();
        schema["properties"] = fields.into_iter().map(|(name, inner)| (name, strict(&inner))).collect();
        schema["additionalProperties"] = false.into();
    }
    if schema.get("items").is_some() {
        schema["items"] = strict(&schema["items"]);
    }
    schema
}

impl Engine for Codex {
    /// The model setting is how hard it thinks; which model is left to Codex, as not every plan has the same ones.
    fn about(&self) -> &About {
        &About { key: "codex", name: "Codex", command: "codex", models: ["low", "medium", "low"] }
    }

    fn choices(&self, _later: &Later) -> Result<Vec<(String, String)>> {
        Ok(named(&[("low", "低"), ("medium", "中"), ("high", "高")]))
    }
    fn ask(&self, later: &Later, question: &Question) -> Result<Value> {
        let home = later.agents.homes(agents::by_key("codex").unwrap()).iter().find(|home| is_dir(home)).cloned().unwrap_or_default();
        let settings = std::fs::read_to_string(format!("{home}/config.toml")).unwrap_or_default();
        let folder = Folder(std::env::temp_dir().join(format!("later-{}", uuid::Uuid::new_v4().simple())).to_string_lossy().into_owned());
        make_private_folder(&folder.0)?;
        let (form, words) = (format!("{}/form.json", folder.0), format!("{}/said.txt", folder.0));
        std::fs::write(&form, json(&strict(question.schema)))?;
        let mut command = program("codex");
        command.args(["exec", "--ephemeral", "--skip-git-repo-check", "--sandbox", "read-only"]);
        // The user's own settings start servers and hooks; they are only needed where they name another provider.
        if !pattern!(r"(?m)^\s*(model_provider|openai_base_url)\s*=").is_match(&settings) {
            command.arg("--ignore-user-config");
        }
        command.args([
            "--ignore-rules",
            "--disable",
            "apps",
            "--disable",
            "plugins",
            "--disable",
            "shell_tool",
            "-c",
            &format!("model_reasoning_effort={}", question.model),
        ]);
        command.args(["-c", "project_doc_max_bytes=0", "--output-schema", &form, "--output-last-message", &words, "--json", "-"]);
        let input = format!("{}\n\n不要使用任何工具，只根据下面的文字回答。\n\n{}", question.system, question.text);
        let (said, error) = output(&run(later, &mut command, &input, 300)?);
        let answer = std::fs::read_to_string(&words).unwrap_or_default();
        if answer.is_empty() {
            let failed = said.lines().rfind(|line| line.contains("\"turn.failed\"") || line.contains("\"type\":\"error\""));
            return Err(Trouble::told_by(failed.unwrap_or(last(&error, 300))).into());
        }
        parsed(&answer, question.schema)
    }
}

#[test]
fn every_field_is_required() {
    use serde_json::json;
    let schema = json!({ "type": "object", "required": [], "properties": { "a": { "type": "array", "items": { "type": "object", "properties": { "b": { "type": "string" } } } } } });
    let strict = strict(&schema);
    assert_eq!((&strict["required"], &strict["additionalProperties"]), (&json!(["a"]), &json!(false)));
    assert_eq!(strict["properties"]["a"]["items"]["required"], json!(["b"]));
}
