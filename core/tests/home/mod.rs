//! A home folder of its own for the command, so that nothing real is touched.
use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};

pub struct Home {
    _folder: tempfile::TempDir,
    pub path: String,
    pub root: String,
}
pub fn home() -> Home {
    let folder = tempfile::tempdir().unwrap();
    let path = later_core::system::real(&folder.path().to_string_lossy());
    let root = later_core::system::Computer::at(&path, Default::default()).root;
    std::fs::create_dir_all(&root).unwrap();
    let home = Home { _folder: folder, path, root };
    // What is installed on this computer must not be started with a home that is not its own.
    #[cfg(unix)]
    for (name, script) in [("doubao", "[ \"$1\" = --list ] && echo '{\"result\":{\"sessions\":[]}}'"), ("claude", "exit 1"), ("codex", "exit 1")] {
        home.play(name, script);
    }
    home
}
impl Home {
    /// Puts a script in the place of a command.
    #[cfg(unix)]
    pub fn play(&self, name: &str, script: &str) {
        self.write(&format!(".local/bin/{name}"), &format!("#!/bin/sh\n{script}\n"));
        std::fs::set_permissions(format!("{}/.local/bin/{name}", self.path), std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    }
    pub fn run(&self, words: &[&str], input: Value) -> (i32, String, String) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_later-command"));
        for name in ["CODEX_THREAD_ID", "CLAUDE_CODE_SESSION_ID", "XDG_DATA_HOME", "XDG_CONFIG_HOME", "CLAUDE_CONFIG_DIR", "CODEX_HOME"] {
            command.env_remove(name);
        }
        command
            .env("HOME", &self.path)
            .env("USERPROFILE", &self.path)
            .env("APPDATA", format!("{}/AppData/Roaming", self.path))
            .env("SHELL", format!("{}/shell", self.path));
        let mut child = command.args(words).current_dir(&self.path).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let _ = child.stdin.take().unwrap().write_all(input.to_string().as_bytes());
        let done = child.wait_with_output().unwrap();
        (done.status.code().unwrap(), String::from_utf8(done.stdout).unwrap(), String::from_utf8(done.stderr).unwrap())
    }
    pub fn say(&self, words: &[&str]) -> String {
        let (code, said, error) = self.run(words, Value::Null);
        assert_eq!((code, error.as_str()), (0, ""), "{words:?}");
        said
    }
    pub fn kept(&self, name: &str) -> Value {
        std::fs::read(format!("{}/{name}", self.root)).map_or(Value::Null, |text| serde_json::from_slice(&text).unwrap())
    }
    pub fn items(&self) -> Vec<Value> {
        self.kept("items.json")["items"].as_array().unwrap().clone()
    }
    pub fn write(&self, place: &str, words: &str) {
        let path = format!("{}/{place}", self.path);
        std::fs::create_dir_all(std::path::Path::new(&path).parent().unwrap()).unwrap();
        std::fs::write(path, words).unwrap();
    }
}
