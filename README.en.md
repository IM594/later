# Later

[简体中文](README.md)

When you run several AI agents at once, no one can keep track of every conversation. Finished work often leaves something for you to decide, handle yourself or return to on a certain date, and anything overlooked delays progress or misses a deadline.

Later finds these items in your conversations and brings them up one at a time, when they matter. For work that an agent can continue, it also writes a ready-to-use prompt.

It supports more than 20 agents, including Claude Code, Codex and Cursor, and runs on macOS, Windows and Linux. The interface is in Chinese.

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/overview-dark.png"><img src="docs/overview.png" width="100%" alt="Three of five agent conversations left something for the user to handle, and Later brings the items up one at a time"></picture></p>

## Features

- **Automatic detection**: analyses agent conversations and identifies important items for you to decide, handle yourself or return to on a certain date.
- **Prompts**: for items an agent can continue, combines the goal, current progress, decisions made and completion criteria into a prompt that any agent can carry out.
- **One item at a time**: postpone, complete, dismiss or undo.
- **Natural language editing**: type to change dates, update content, mark items as done or ask for details.
- **Traceable sources**: every item shows its progress, next step, the basis for its date and the original conversation.
- **Scheduling**: pick a day on the calendar to be reminded again, and the item appears on that day. Items with a distant deadline appear one week ahead.
- **Status tracking**: completes items that later conversations show to be settled, and records the evidence.
- **Notifications**: sent when an item is due, close to its deadline or urgent. The daily limit and quiet hours are configurable.

## Installation

Download a package from [Releases](https://github.com/IM594/later/releases/latest). Install the new version to update. Existing data and settings are kept.

| System | Package | How to install |
|---|---|---|
| macOS 14 or later | `.dmg` | Drag Later into the Applications folder |
| Ubuntu 22.04, Debian 12 or later | `.deb` | `sudo apt install ./Later_*.deb` |
| Fedora | `.rpm` | `sudo dnf install ./Later-*.rpm` |
| Windows 10, 11 | `.exe` | Run the installer. If Windows reports an unknown publisher, choose "More info", then "Run anyway" |

To build from source, see [Contributing](CONTRIBUTING.en.md).

## AI services

On first launch, choose the AI service that analyses your conversations. Later starts reading conversations only after you have chosen one.

| AI service | Description |
|---|---|
| Claude Code, Codex | Uses your existing account and its quota |
| Doubao | Uses your existing account and its quota. Requires the `doubao` command |
| Custom API | Any service with an OpenAI-compatible chat API, including local models such as Ollama. Cloud services are billed by their provider |
| None | Does not read conversations. Only receives items added by agents |

Two models can be chosen separately in the settings: one finds items in conversations, the other screens them, writes prompts and recognizes what is done. For Codex, the reasoning effort is chosen instead. The model test checks both on a sample conversation.

## Privacy and data

- **Local storage**: all data is stored on your computer. Cached conversations and the sending history can be cleared at any time. See [Commands and configuration](docs/reference.md#数据) (in Chinese) for its location.
- **Direct connection**: conversation content is sent only to the AI service you choose. Later has no relay server. With a local model, it never leaves your computer.
- **Key masking**: detected keys and tokens are masked before anything is sent.
- **Sending history**: shows the content sent, the answers of the model and the results for the last 7 days.
- **Reading scope**: exclude individual agents and folders, or stop reading at any time.

## Supported agents

Claude Code, Codex, Cursor, GitHub Copilot, Gemini CLI, OpenCode, Antigravity, Kimi Code, DeepSeek Harness, Droid, Cline, Qoder, iFlow, Pi, Oh My Pi, WorkBuddy, CodeBuddy, ZCode, MiniMax Code, Step Code, Grok Build and Doubao.

Later detects the agents installed on your computer. To add support for another agent, see [Contributing](CONTRIBUTING.en.md#adding-an-agent).

Agents can also add items directly. Turning on "允许 Agent 写入待办" (allow agents to add items) in Settings installs the `later` command and a skill for Claude Code and Codex.

## Documentation

- [Commands and configuration](docs/reference.md) (in Chinese)
- [Contributing](CONTRIBUTING.en.md)
- [Changelog](CHANGELOG.md) (in Chinese)

## Acknowledgements

The storage locations and formats of agent conversations are based on [CC Switch](https://github.com/farion1231/cc-switch) and [Magpie](https://github.com/yetone/magpie).

## Links

- [LINUX DO](https://linux.do)

## License

[MIT](LICENSE)
