# Later

[English](README.en.md)

Later 是一款桌面应用，从你与 AI Agent 的对话中找出尚未完成的重要事项，逐条显示，并生成可供 Agent 继续处理的 prompt。

应用常驻 macOS 菜单栏或 Windows、Linux 托盘，支持 Claude Code、Codex、Cursor 等 20 余种 Agent。

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/card-dark.png"><img src="docs/card.png" width="360" alt="Later 的待办卡片，包含事项说明、截止日期、查看 prompt、明天再说、做完了、不用管了"></picture></p>

## 功能

- **自动整理**：读取对话，找出需要由你推动、遗漏会造成损失的事项。
- **逐条显示**：每次显示一件事项，可选择“明天再说”“做完了”或“不用管了”，支持撤销。
- **生成 prompt**：包含目标、当前进度、已作出的决定和完成标准，可复制给任意 Agent 继续处理。
- **文字操作**：输入文字即可修改日期、更新内容、标记完成或查询详情。
- **查看来源**：点击卡片可查看当前进度、下一步、日期依据和来源对话。
- **按时显示**：指定日期的事项到期当天显示；截止日期较远的事项提前一周显示。
- **自动完成**：后续对话表明事项已经了结时，自动标记完成并记录依据。
- **通知**：仅提醒已到日期、临近截止或紧急的事项。默认每天最多 3 次，22:00 至次日 9:00 不提醒。

## 安装

从 [Releases](https://github.com/IM594/later/releases/latest) 下载安装包。更新时安装新版本即可，待办事项和设置会保留。

| 系统 | 安装包 | 安装方法 |
|---|---|---|
| macOS 14 及以上 | `.dmg` | 将 Later 拖入“应用程序”文件夹。缺少 Apple 命令行工具时，应用会引导安装 |
| Ubuntu 22.04、Debian 12 及以上 | `.deb` | `sudo apt install ./Later_*.deb` |
| Fedora | `.rpm` | `sudo dnf install ./Later-*.rpm` |
| Windows 10、11 | `.exe` | 安装包尚未签名。系统提示“未知发布者”时，依次选择“更多信息”“仍要运行” |

macOS 版本已在日常使用中验证。Linux 和 Windows 版本已通过安装、查看待办和复制 prompt 的自动化测试，通知和托盘图标尚未在实体设备上验证。

从源码编译的方法见[贡献指南](CONTRIBUTING.md)。

## 选择 AI 服务

首次打开时需要选择 AI 服务。选择之前，Later 不读取对话，也不发送任何内容。

| AI 服务 | 费用与要求 |
|---|---|
| Claude Code、Codex | 使用你的账号额度 |
| 豆包 | 使用你的账号额度，需要安装 `doubao` 命令。已使用个人账号验证 |
| 自定义 API | 由服务商按用量收费，需要兼容 OpenAI 对话接口。使用 Ollama 等本机模型时，对话不会离开这台电脑 |
| 暂不使用 | 不读取对话，仅接收 Agent 写入的待办事项 |

## 隐私与数据

- 对话停止超过 30 分钟后，新增内容会发送给你选择的 AI 服务，用于识别待办事项。Later 没有自己的服务器。
- 疑似密钥的内容在发送前会被遮盖。
- 设置中的“发送记录”保留最近 7 天的发送内容、模型回答和处理结果。
- 可在设置中排除指定的 Agent 或文件夹。将 AI 服务设为“关闭”后，Later 停止读取和发送。
- 数据保存在本机，可随时清除。存储位置见[命令和配置文件](docs/reference.md#数据)。

## 支持的 Agent

| 验证方式 | Agent |
|---|---|
| 真实对话 | Claude Code、Codex、Cursor、OpenCode、Copilot、Antigravity、Kimi Code、DeepSeek Harness、iFlow、Droid、Cline、Pi、豆包 |
| 样本数据 | Gemini CLI、WorkBuddy、CodeBuddy、ZCode、Qoder、MiniMax Code、Step Code、Grok Build、Oh My Pi |

Later 自动识别本机已安装的 Agent。Agent 更新存储格式后可能无法读取，应用会显示提示，请[提交 issue](https://github.com/IM594/later/issues/new/choose)。

Agent 也可以直接写入待办事项。在设置中开启“允许 Agent 写入待办”后，Later 会安装 `later` 命令，以及适用于 Claude Code 和 Codex 的 skill。

## 文档

- [命令和配置文件](docs/reference.md)
- [贡献指南](CONTRIBUTING.md)
- [更新记录](CHANGELOG.md)

## 致谢

各 Agent 的对话存储位置和格式参考了 [CC Switch](https://github.com/farion1231/cc-switch) 和 [Magpie](https://github.com/yetone/magpie)。

## 许可证

[MIT](LICENSE)
