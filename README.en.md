# Later

[简体中文](README.md)

Later is a desktop app that finds important unfinished items in your conversations with AI agents, shows them one at a time, and writes a prompt that any agent can use to continue the work.

It runs in the macOS menu bar or the Windows and Linux system tray, and supports more than 20 agents, including Claude Code, Codex and Cursor. The interface is currently available in Chinese only.

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/card-dark.png"><img src="docs/card.png" width="360" alt="A Later card with a description, a due date, and buttons to view the prompt, postpone, complete or dismiss the item"></picture></p>

## Features

- **Automatic collection**: reads your conversations and finds items that need your action and would cost you something if missed.
- **One item at a time**: postpone an item until tomorrow, mark it as done or dismiss it. Every action can be undone.
- **Prompts**: each prompt covers the goal, current progress, decisions already made and completion criteria, ready to paste into any agent.
- **Text input**: type a sentence to change a date, update an item, mark it as done or ask about it.
- **Sources**: click a card to see its progress, next step, the basis for its date and the original conversation.
- **Scheduling**: items for a specific day appear on that day. Items with a distant deadline appear one week ahead.
- **Automatic completion**: when a later conversation shows that an item is settled, it is marked as done and the evidence is recorded.
- **Notifications**: only for items that are due, close to their deadline or urgent. By default, up to 3 per day and none between 22:00 and 9:00.

## Installation

Download a package from [Releases](https://github.com/IM594/later/releases/latest). To update, install the new version. Your items and settings are kept.

| System | Package | How to install |
|---|---|---|
| macOS 14 or later | `.dmg` | Drag Later into the Applications folder. If Apple's command line tools are missing, the app guides you through installing them |
| Ubuntu 22.04, Debian 12 or later | `.deb` | `sudo apt install ./Later_*.deb` |
| Fedora | `.rpm` | `sudo dnf install ./Later-*.rpm` |
| Windows 10, 11 | `.exe` | The package is not signed yet. When Windows reports an unknown publisher, choose "More info", then "Run anyway" |

The macOS version is verified in daily use. On Linux and Windows, installing, viewing items and copying prompts are covered by automated tests. Notifications and the tray icon have not been verified on physical devices.

To build from source, see [Contributing](CONTRIBUTING.en.md).

## Choosing an AI service

Later asks you to choose an AI service when it first opens. Until you do, it does not read conversations or send anything.

| AI service | Cost and requirements |
|---|---|
| Claude Code, Codex | Uses the quota of your own account |
| Doubao | Uses the quota of your own account and requires the `doubao` command. Verified with a personal account |
| Custom API | Billed by your provider. Requires an OpenAI-compatible chat API. With a local model such as Ollama, conversations never leave your computer |
| None | Does not read conversations. Only receives items written by agents |

## Privacy and data

- Once a conversation has been idle for 30 minutes, its new content is sent to the AI service you chose in order to find items. Later has no server of its own.
- Text that looks like a key or token is masked before it is sent.
- The sending history in Settings keeps what was sent, how the model answered and what was done with it for 7 days.
- Individual agents and folders can be excluded in Settings. Turning the AI service off stops all reading and sending.
- Data is stored on your computer and can be cleared at any time. See [Commands and configuration](docs/reference.md#数据) (in Chinese) for its location.

## Supported agents

| Verified with | Agents |
|---|---|
| Real conversations | Claude Code, Codex, Cursor, OpenCode, Copilot, Antigravity, Kimi Code, DeepSeek Harness, iFlow, Droid, Cline, Pi, Doubao |
| Sample data | Gemini CLI, WorkBuddy, CodeBuddy, ZCode, Qoder, MiniMax Code, Step Code, Grok Build, Oh My Pi |

Later detects the agents installed on your computer. If an agent changes its storage format and can no longer be read, the app shows a message. Please [open an issue](https://github.com/IM594/later/issues/new/choose).

Agents can also add items directly. Turning on "允许 Agent 写入待办" (allow agents to add items) in Settings installs the `later` command and a skill for Claude Code and Codex.

## Documentation

- [Commands and configuration](docs/reference.md) (in Chinese)
- [Contributing](CONTRIBUTING.en.md)
- [Changelog](CHANGELOG.md) (in Chinese)

## Acknowledgements

The storage locations and formats of agent conversations are based on [CC Switch](https://github.com/farion1231/cc-switch) and [Magpie](https://github.com/yetone/magpie).

## License

[MIT](LICENSE)
