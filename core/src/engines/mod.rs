//! Who judges what is worth keeping: a model command the user already has, or an API of their own.
use crate::system::which;

pub struct About {
    pub key: &'static str,
    pub name: &'static str,
    pub command: &'static str,
}
pub const ALL: [About; 4] = [
    About { key: "claude", name: "Claude Code", command: "claude" },
    About { key: "codex", name: "Codex", command: "codex" },
    About { key: "doubao", name: "豆包", command: "doubao" },
    About { key: "api", name: "自定义 API", command: "" },
];
impl About {
    pub fn is_here(&self) -> bool {
        self.command.is_empty() || which(self.command).is_some()
    }
}
pub fn by_key(key: &str) -> Option<&'static About> {
    static KNOWN: [About; 4] = ALL;
    KNOWN.iter().find(|engine| engine.key == key)
}
