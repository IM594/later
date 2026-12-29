use super::{by_file, is_spoken, named, said, text_of, titled, within, About, Agent, Agents, Place, Said, Title};
use crate::text::{lines, read_text, Json, Lines};
use crate::{pattern, Result};

pub struct Droid;
static ABOUT: About = About {
    key: "droid",
    name: "Droid",
    places: &[Place::Set("FACTORY_HOME_OVERRIDE", "/.factory"), Place::Home(".factory")],
    variables: &[],
    patterns: &["sessions/*.jsonl", "sessions/*/*.jsonl"],
    identifier: named(by_file),
    resume: Some("droid --resume {}"),
};

fn spoken(text: &str) -> String {
    let added = pattern!(concat!(
        "(?s)<system-notification>.*?</system-notification>|<remote-delegation-instructions>.*?</remote-delegation-instructions>",
        "|<user-delegation-instructions>.*?</user-delegation-instructions>|<slack-thread>.*?</slack-thread>|<slack-image-manifest>.*?</slack-image-manifest>"
    ));
    added.replace_all(text, "").into_owned()
}
/// Older files name the folder only in what the first message says about the computer.
fn place(path: &str) -> Result<String> {
    Ok(pattern!(r#"% pwd\\n(/[^\\"]+)"#).captures(&read_text(path, 200_000)?).map(|found| found[1].to_string()).unwrap_or_default())
}

impl Agent for Droid {
    fn about(&self) -> &About {
        &ABOUT
    }

    fn said(&self, _all: &Agents, path: &str, entries: Lines) -> Result<Vec<Said>> {
        let mut found = vec![];
        for e in entries {
            let message = &e["message"];
            match e.text("type") {
                // A subagent's conversation belongs to the one that called it.
                "session_start" if e["callingSessionId"].is_set() => break,
                "session_start" => match e.either(["lastCwd", "cwd"]) {
                    "" => found.push(within(place(path)?)),
                    folder => found.push(within(folder)),
                },
                "compaction_state" => found.push(said("summary", e.text("summaryText"), e.text("timestamp"))),
                "message" if is_spoken(message.text("role")) => {
                    let is_hidden = message["hiddenFromUserViews"].is_set() || message["hookEventName"].is_set() || message["isUserVisible"] == false;
                    if is_hidden || message.text("visibility") == "llm_only" {
                        continue;
                    }
                    let is_typed = matches!(message.text("userMessageSource"), "" | "web" | "desktop" | "cli_tui" | "cli_acp" | "sdk")
                        && !message["sender"]["kind"].is_set();
                    let role = if message.text("role") == "user" && !is_typed { "agent" } else { message.text("role") };
                    found.push(said(role, spoken(&text_of(&message["content"])), e.text("timestamp")));
                }
                _ => {}
            }
        }
        Ok(found)
    }

    fn title(&self, _all: &Agents, path: &str) -> Result<Title> {
        titled(lines(path)?.next().unwrap_or_default().text("title"))
    }
}
