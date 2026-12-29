//! The command, and what tells agents about it.
use crate::agents::by_key;
use crate::later::Later;
use crate::system::{exists, folder_of, is_dir, is_link, is_shown_at, real, show_at, take_away, this_program, IS_WINDOWS};
use crate::Result;
use std::io::Write;

/// This program, and the folder with the skill that came with it.
pub struct Package {
    pub command: String,
    pub skill: String,
}
impl Package {
    pub fn this() -> Result<Package> {
        let command = this_program()?;
        let beside = folder_of(&command).to_string();
        let mut places = vec![format!("{beside}/../Resources/skill"), format!("{beside}/../lib/Later/skill"), format!("{beside}/skill")];
        // Run from where it was built.
        places.push(format!("{}/../skill", env!("CARGO_MANIFEST_DIR")));
        let skill = places.into_iter().find(|place| exists(&format!("{place}/SKILL.md"))).ok_or("later: the skill is missing")?;
        Ok(Package { command, skill: real(&skill) })
    }
    /// The app this belongs to, to be opened from a notification.
    pub fn app(&self) -> &str {
        self.command.split("/Contents/").next().unwrap_or_default()
    }
    fn words(&self) -> String {
        if IS_WINDOWS {
            return format!("@echo off\nrem # Written by Later.\n\"{}\" %*\n", self.command);
        }
        format!("#!/bin/sh\n# Written by Later.\nexec '{}' \"$@\"\n", self.command.replace('\'', "'\"'\"'"))
    }
}

#[derive(Clone, Copy, PartialEq, clap::ValueEnum)]
pub enum State {
    On,
    Off,
    /// Brings up to date what an earlier version has put there, and nothing else.
    Keep,
}

fn command_place(later: &Later) -> String {
    format!("{}/.local/bin/later{}", later.agents.computer.home, if IS_WINDOWS { ".cmd" } else { "" })
}
fn skill_places(later: &Later) -> Vec<String> {
    let homes = ["claude", "codex"].into_iter().flat_map(|key| later.agents.homes(by_key(key).unwrap()).to_vec());
    homes.filter(|home| is_dir(home)).map(|home| format!("{home}/skills/later")).collect()
}
pub fn is_linked(later: &Later, package: &Package) -> bool {
    std::fs::read_to_string(command_place(later)).is_ok_and(|words| words == package.words())
        && skill_places(later).iter().all(|at| is_shown_at(&package.skill, at))
}

/// Only what was made for Later is ever replaced or removed.
fn is_ours(at: &str, package: &Package) -> bool {
    if is_link(at) {
        let there =
            real(&std::fs::read_link(at).map(|there| std::path::Path::new(folder_of(at)).join(there).to_string_lossy().into_owned()).unwrap_or_default());
        return there == package.skill
            || there.contains("/Later.app/")
            || there.contains("/lib/Later/")
            || exists(&format!("{}/app/tauri.conf.json", folder_of(&there)));
    }
    if is_dir(at) {
        return exists(&format!("{at}/.later"));
    }
    std::fs::read_to_string(at).is_ok_and(|words| words.contains("# Written by Later."))
}

/// What stands in the way, if anything does.
pub fn link(later: &Later, package: &Package, state: State) -> Result<Option<String>> {
    let (command, skills) = (command_place(later), skill_places(later));
    let places: Vec<_> = [command.clone()].into_iter().chain(skills.iter().cloned()).collect();
    if state == State::Keep && (!is_ours(&command, package) || is_linked(later, package)) {
        return Ok(None);
    }
    if state != State::Off {
        if package.command.contains("/AppTranslocation/") || package.command.starts_with("/Volumes/") {
            return Ok(Some("moved".into()));
        }
        if let Some(taken) = places.iter().find(|at| (exists(at) || is_link(at)) && !is_ours(at, package)) {
            return Ok(Some(format!("taken {taken}")));
        }
    }
    for at in places.iter().filter(|at| is_ours(at, package)) {
        take_away(at)?;
    }
    if state == State::Off {
        return Ok(None);
    }
    for at in &places {
        std::fs::create_dir_all(folder_of(at))?;
    }
    let mut options = std::fs::OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o755);
    options.write(true).create_new(true).open(&command)?.write_all(package.words().as_bytes())?;
    for at in &skills {
        show_at(&package.skill, at)?;
    }
    Ok(None)
}
