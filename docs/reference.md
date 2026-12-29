# 命令和配置文件

## 命令

在设置中开启“允许 Agent 写入待办”后可用。

| 命令 | 作用 |
|---|---|
| `later list` | 列出未完成的事项和等待中的条件 |
| `later add` | 写入事项，参数见 [`skill/SKILL.md`](../skill/SKILL.md) |
| `later done <id>` | 标记为完成 |
| `later fire <条件 id>` | 将条件标记为已满足 |
| `later collect` | 执行一次收集，并检查日期和条件 |
| `later agents` | 列出已识别的 Agent 及其对话文件夹 |
| `later folder <agent> <文件夹>` | 为 Agent 增加读取的文件夹 |
| `later sent [编号]` | 查看最近 7 天发送给模型的内容 |
| `later link on`、`later link off` | 安装或移除命令和 skill |
| `later archive <会话 id>` | 归档豆包会话，支持 macOS 和 Linux |

应用运行时每 15 分钟自动收集一次。如需使用 cron 等工具统一调度，可设置为每 10 分钟运行 `~/.local/bin/later collect`，应用检测到近期已收集时不会重复执行。

## 数据

存储位置：

| 系统 | 文件夹 |
|---|---|
| macOS | `~/Library/Application Support/later/` |
| Linux | `~/.local/share/later/` |
| Windows | `%APPDATA%\Later\` |

文件说明：

| 文件 | 内容 |
|---|---|
| `items.json` | 全部事项 |
| `conversations.db` | 已读取的对话文本，识别到的密钥已遮盖。超过 15 天的内容自动删除，未完成事项所需的除外 |
| `sent.db` | 最近 7 天的发送记录 |
| `api-key` | 自定义 API 的密钥，仅发送至填写时指定的地址 |
| `config.json` | 设置 |
| `app.json` | 应用状态，例如快捷键是否启用 |

## `config.json`

常用设置可在设置窗口中修改。以下选项仅支持在文件中配置，均为可选：

| 字段 | 含义 |
|---|---|
| `finder`、`judge` | 分别指定识别和审核使用的模型。Claude Code 填写模型名称，Codex 填写思考强度，豆包填写 `模型ID@推理强度` |
| `skip_openings` | 跳过以指定文字开头的对话 |
| `projects`、`other_project` | 按文件夹名称划分项目，以及其余事项所属的项目 |
| `folders` | 对话不在默认位置时，为各 Agent 指定额外的文件夹 |
| `also_notify` | 额外的通知命令，`{title}` 和 `{body}` 会被替换 |
| `archive_doubao` | 自动归档豆包定时任务的会话 |

通过 `CODEX_HOME`、`CLAUDE_CONFIG_DIR` 等环境变量更改的位置会自动识别。

## Agent 验证情况

| 验证方式 | Agent |
|---|---|
| 真实对话 | Claude Code、Codex、Cursor、OpenCode、GitHub Copilot、Antigravity、Kimi Code、DeepSeek Harness、iFlow、Droid、Cline、Pi、豆包 |
| 样本数据 | Gemini CLI、WorkBuddy、CodeBuddy、ZCode、Qoder、MiniMax Code、Step Code、Grok Build、Oh My Pi |
