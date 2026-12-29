use super::{by_file, named, said, text_of, About, Agent, Agents, Place, Said, Title};
use crate::text::{lines, Json, Lines};
use crate::Result;

/// Claude Code, and those that write what it writes into a folder of their own.
pub struct Claude(About);

pub static CLAUDE: Claude = Claude(About {
    key: "claude",
    name: "Claude Code",
    places: &[Place::Set("CLAUDE_CONFIG_DIR", ""), Place::Home(".claude"), Place::Home(".config/claude")],
    variables: &[],
    patterns: &["projects/*/*.jsonl"],
    identifier: named(by_file),
    resume: Some("claude --resume {}"),
});
pub static QODER: Claude = Claude(About {
    key: "qoder",
    name: "Qoder",
    places: &[Place::Set("QODER_CONFIG_DIR", ""), Place::Home(".qoder")],
    variables: &[],
    patterns: &["projects/*/*.jsonl"],
    identifier: named(by_file),
    resume: Some("qodercli --resume {}"),
});
pub static QODER_CN: Claude = Claude(About {
    key: "qoder-cn",
    name: "Qoder CN",
    places: &[Place::Set("QODERCN_CONFIG_DIR", ""), Place::Home(".qoder-cn")],
    variables: &[],
    patterns: &["projects/*/*.jsonl"],
    identifier: named(by_file),
    resume: Some("qoderclicn --resume {}"),
});
pub static IFLOW: Claude = Claude(About {
    key: "iflow",
    name: "iFlow",
    places: &[Place::Home(".iflow")],
    variables: &[],
    patterns: &["projects/*/*.jsonl"],
    identifier: named(by_file),
    resume: None,
});

impl Agent for Claude {
    fn about(&self) -> &About {
        &self.0
    }

    fn said(&self, _all: &Agents, _path: &str, entries: Lines) -> Result<Vec<Said>> {
        let mut found = vec![];
        for e in entries {
            let (kind, queued) = (e.text("type"), &e["attachment"]);
            let words = if kind == "attachment" && queued.text("type") == "queued_command" && queued.text("commandMode") == "prompt" {
                said("user", text_of(&queued["prompt"]), e.text("timestamp"))
            } else if matches!(kind, "user" | "assistant") && !e["isSidechain"].is_set() && !e["isMeta"].is_set() {
                said(kind, text_of(&e["message"]["content"]), e.text("timestamp"))
            } else {
                continue;
            };
            found.push(Said { folder: e.text("cwd").to_string(), ..words });
        }
        Ok(found)
    }

    fn title(&self, _all: &Agents, path: &str) -> Result<Title> {
        let mut found = Title::default();
        for e in lines(path)? {
            if found.app.is_empty() {
                found.app = match e.text("entrypoint") {
                    "claude-desktop" => "Claude 桌面版".into(),
                    "cli" => "终端".into(),
                    _ => String::new(),
                };
            }
            let title = e.either(["customTitle", "aiTitle"]);
            if !title.is_empty() {
                found.title = title.to_string();
            }
        }
        Ok(found)
    }
}
