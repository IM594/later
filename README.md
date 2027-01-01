# Later

[English](README.en.md)

同时运行多个 AI Agent 时，人的注意力难以兼顾每一段对话。Agent 完成工作后，往往留下需要你决定、亲自处理或到期再办的事项；一旦遗漏，就会延误进度或错过期限。

Later 从对话中识别这些事项，在合适的时间逐件提醒。需要 Agent 继续执行的，还会生成可直接使用的 prompt。

支持 Claude Code、Codex、Cursor 等 20 余种 Agent，适用于 macOS、Windows 和 Linux。

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/overview-dark.png"><img src="docs/overview.png" width="100%" alt="五个 Agent 的对话中有三个留下了需要用户处理的事项，Later 逐件提醒"></picture></p>

## 功能

- **自动识别**：分析 Agent 对话，识别需要你决定、亲自处理或到期再办的重要事项。
- **生成 prompt**：对可由 Agent 继续执行的事项，汇总目标、当前进度、已作出的决定和完成标准，可直接交由任意 Agent 执行。
- **逐项处理**：每次显示一件事项，支持延后、完成、忽略和撤销。
- **自然语言编辑**：输入文字即可调整日期、更新内容、标记完成或查询详情。
- **来源追溯**：每件事项均可查看当前进度、下一步、日期依据和来源对话。
- **时间管理**：可在日历中选择再次提醒的日期，事项在当天显示；截止日期较远的事项提前一周显示。
- **状态同步**：根据后续对话自动完成已了结的事项，并记录依据。
- **通知**：在事项到期、临近截止或需要尽快处理时发送通知。每日上限和免打扰时段均可设置。

## 安装

从 [Releases](https://github.com/IM594/later/releases/latest) 下载安装包。安装新版本即可完成更新，已有数据和设置会保留。

| 系统 | 安装包 | 安装方法 |
|---|---|---|
| macOS 14 及以上 | `.dmg` | 将 Later 拖入“应用程序”文件夹 |
| Ubuntu 22.04、Debian 12 及以上 | `.deb` | `sudo apt install ./Later_*.deb` |
| Fedora | `.rpm` | `sudo dnf install ./Later-*.rpm` |
| Windows 10、11 | `.exe` | 运行安装程序。系统显示“未知发布者”时，依次选择“更多信息”“仍要运行” |

从源码编译的方法见[贡献指南](CONTRIBUTING.md)。

## AI 服务

首次启动时选择用于分析对话的 AI 服务。完成选择后，Later 才会读取对话。

| AI 服务 | 说明 |
|---|---|
| Claude Code、Codex | 使用现有账号及其额度 |
| 豆包 | 使用现有账号及其额度，需要安装 `doubao` 命令 |
| 自定义 API | 支持兼容 OpenAI 对话接口的服务，包括 Ollama 等本机模型。云端服务的费用由服务商收取 |
| 暂不使用 | 不读取对话，仅接收 Agent 写入的事项 |

可在设置中分别选择识别模型和审核模型。识别模型用于查找待办，审核模型用于筛选待办、撰写 prompt 和核对完成情况。Codex 可选择思考强度。“模型测试”使用示例对话检查两个模型是否可用。

## 隐私与数据

- **本机存储**：所有数据保存在本机，对话缓存和发送记录可随时清除。存储位置见[命令和配置文件](docs/reference.md#数据)。
- **直接连接**：对话内容仅发送至你选择的 AI 服务，Later 不设中转服务器。使用本机模型时，对话不会离开你的电脑。
- **密钥遮盖**：发送前自动遮盖识别到的密钥。
- **发送记录**：可查看最近 7 天的发送内容、模型回答和处理结果。
- **读取范围**：可排除指定的 Agent 和文件夹，或随时停止读取。

## 支持的 Agent

Claude Code、Codex、Cursor、GitHub Copilot、Gemini CLI、OpenCode、Antigravity、Kimi Code、DeepSeek Harness、Droid、Cline、Qoder、iFlow、Pi、Oh My Pi、WorkBuddy、CodeBuddy、ZCode、MiniMax Code、Step Code、Grok Build、豆包。

Later 自动识别本机已安装的 Agent。如需支持其他 Agent，请参阅[贡献指南](CONTRIBUTING.md#新增-agent)。

Agent 也可以直接写入事项。在设置中开启“允许 Agent 写入待办”后，Later 会安装 `later` 命令，以及适用于 Claude Code 和 Codex 的 skill。

## 文档

- [命令和配置文件](docs/reference.md)
- [贡献指南](CONTRIBUTING.md)
- [更新记录](CHANGELOG.md)

## 致谢

各 Agent 的对话存储位置和格式参考了 [CC Switch](https://github.com/farion1231/cc-switch) 和 [Magpie](https://github.com/yetone/magpie)。

## 友情链接

- [LINUX DO](https://linux.do)

## 许可证

[MIT](LICENSE)
