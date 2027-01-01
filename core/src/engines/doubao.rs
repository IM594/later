use super::{parsed, with_form, About, Engine, Question};
use crate::later::Later;
use crate::{doubao, Result};
use serde_json::Value;

pub struct Doubao;

impl Engine for Doubao {
    fn about(&self) -> &About {
        &About {
            key: "doubao",
            name: "豆包",
            command: "doubao",
            models: ["person-deepseek-v4-1-flash-261017@medium", "person-kimi-k3-2-flash@high", "person-deepseek-v4-1-flash-261017@low"],
        }
    }
    fn choices(&self, later: &Later) -> Result<Vec<(String, String)>> {
        doubao::models(later)
    }
    fn ask(&self, later: &Later, question: &Question) -> Result<Value> {
        parsed(&doubao::ask(later, question.model, &format!("{}\n\n{}", question.system, with_form(question)))?, question.schema)
    }
}
