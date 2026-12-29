# Contributing

[简体中文](CONTRIBUTING.md)

Bug fixes, support for more agents and documentation improvements are welcome.

## Before you start

- Bug fixes and documentation improvements can go straight to a pull request.
- For new features, architectural changes, new dependencies and changes to data formats, [open a proposal](https://github.com/IM594/later/issues/new/choose) first and write code once it has been agreed on. Large pull requests without prior discussion may be closed.
- Issues, code, tests and screenshots **must not contain real conversations, names, local paths or keys**. Use made-up content.
- Report vulnerabilities privately through "Report a vulnerability" on the repository's Security page.

## Development setup

You need [Rust](https://rustup.rs), Node.js 22 or later, and the build tools for your system:

| System | Requirements |
|---|---|
| macOS | Xcode or the command line tools |
| Ubuntu | `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev` |
| Windows | The C++ build tools of Visual Studio. Run the commands below in Git Bash |

```sh
./check.sh      # Runs all tests. Does not read personal data or call a model
./build.sh      # Builds the app. Packages are in target/release/bundle
./install.sh    # Builds and installs on this computer (macOS, Debian and Ubuntu)
```

## Workflow

All changes reach `main` through a pull request, including the maintainers' own. Direct pushes are blocked.

1. Create a branch from the latest `main`, named `type/short-description`, such as `fix/codex-dates`. External contributors work in a fork.
2. Make the change and run `./check.sh`.
3. Open a pull request and fill in the template. One pull request covers one topic.
4. Checks on external pull requests run after a maintainer approves them, every time. They cover the title format, and testing, building, starting and taking screenshots on macOS, Linux and Windows.
5. After the checks pass, one maintainer approves and all review comments are resolved, the pull request is squashed. Its title becomes the commit title on `main`.

## Commit titles

Commits and pull requests use [Conventional Commits](https://www.conventionalcommits.org/) with a required scope, in English, in at most 72 characters:

```
type(scope): summary
```

| type | Purpose |
|---|---|
| `feat` | New feature |
| `fix` | Bug fix |
| `perf` | Performance improvement |
| `refactor` | Code change without a change in behaviour |
| `test` | Tests |
| `docs` | Documentation |
| `build` | Building and packaging |
| `ci` | Automated checks |
| `chore` | Other maintenance |
| `revert` | Reverts an earlier change |

| scope | Covers |
|---|---|
| `app` | Interface, windows, notifications and tray icon: `app/` |
| `core` | Collection, decisions and item data: `core/` |
| `agents` | Reading the conversations of each agent: `core/src/agents/` |
| `engines` | Calling AI services: `core/src/engines/` |
| `system` | Differences between systems: `core/src/system.rs` |
| `skill` | The skill used by agents |
| `release` | Signing, versions and publishing |
| `docs` | Documentation |
| `repo` | Repository settings, templates and automated checks |
| `deps` | Third-party dependencies |

Examples: `fix(core): keep the year of a date`, `feat(agents): read Gemini CLI`.

Mark a breaking change with `!` before the colon and describe its effect in the pull request, for example `refactor(core)!: rename the data folder`.

## Architecture

```
app/page  →  app/src  →  core
interface    app shell    the later command
```

| Location | Responsibility |
|---|---|
| `app/page/` | Interface. `board.js` handles item actions and order, `style.css` defines colours and sizes |
| `app/src/` | Windows, tray icon, notifications and scheduling, built with Tauri |
| `core/src/main.rs` | The `later` command. The app, agents and schedulers read and write data through it |
| `core/src/agents/` | Where each agent keeps its conversations and in which format, one file per format |
| `core/src/engines/` | How each AI service is called, one file per service |
| `core/src/collect/` | Automatic collection: finding items, checking unanswered conversations, recognizing what is done, writing prompts, sending notifications |
| `core/src/items.rs` | What items consist of, how they change and their order |
| `core/src/dates.rs` | Recognizing and showing dates |
| `core/src/ask.rs` | The only way a question reaches a model. Writes the sending history |
| `core/src/system.rs` | Differences between macOS, Linux and Windows |

The core is packaged with the app as a program of its own, `later-command`, and works while the app is not running.

Changes must follow these rules:

1. **The interface does not access the network or modify item data directly.** Every change goes through the `later` command.
2. **A new agent or AI service only adds its own file** and an entry in `ALL`. Do not add product-specific code elsewhere. Doubao keeps its conversations in the cloud; the code that fetches and clears them is in `core/src/doubao.rs`.
3. **Every model request about items goes through `ask()` in `core/src/ask.rs`**, so that it appears in the sending history. The connection test when choosing an AI service is the exception. It only sends fixed text.
4. **Text that looks like a key or token must be masked before it is stored or sent.**
5. **Conversations of other apps are not modified or deleted.** Only content created by Later itself, and archiving the user has explicitly turned on, are allowed.
6. **New versions must be able to read data from older versions.** Fields may be added. The meaning of existing fields must not change.
7. **No new third-party dependencies.** Open a proposal first if one is necessary. The interface uses no framework.

## Adding an agent

1. In `core/src/agents/`, write a file modelled on one with a similar format. It states where conversations are kept and how to read roles, content and times. Add it to `ALL` in `mod.rs`.
2. Add a made-up conversation in the real format to `core/tests/conversations.rs`.
3. Verify it with your own conversations on your computer. State the agent's version and the number of conversations in the pull request.
4. Update the list of agents in both READMEs, and how it was verified in `docs/reference.md`.

## Code and documentation

- Code, comments and commit titles are in English. The interface is in Chinese. Write no comments by default, and a single line only where the code cannot express the reason.
- Match the naming and style of the surrounding code.
- Write documentation in a formal, concise style that states features and usage directly.
- Keep the Chinese and English versions of the README and this guide in sync.

## Releasing

For maintainers:

1. Update the version in `app/Cargo.toml`, increasing only the last number, and run `./build.sh` to update `Cargo.lock`.
2. Add the version to the top of `CHANGELOG.md`, in at most 5 lines, listing only new features and improvements for users.
3. Merge into `main`. After the checks pass, a maintainer approves the release on GitHub. Signing, notarization by Apple, tagging and publishing then run automatically.

Published packages and tags cannot be changed. If there is a problem, publish a new version. To verify where a package comes from:

```sh
gh attestation verify <package> --repo IM594/later
```
