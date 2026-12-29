# 命令和配置文件

## 命令

在设置里打开“允许 Agent 写入待办”后可用。

| 命令 | 作用 |
|---|---|
| `later list` | 列出没做完的事和还在等的条件 |
| `later add` | 写入一件事，参数见 [`skill/SKILL.md`](../skill/SKILL.md) |
| `later done <id>` | 划掉 |
| `later fire <条件 id>` | 标记等待的条件已经满足 |
| `later collect` | 收集一次，并检查日期和条件 |
| `later agents` | 读到了哪些 Agent，对话在哪个文件夹 |
| `later folder <agent> <文件夹>` | 再读一个文件夹 |
| `later sent [编号]` | 最近 7 天发给模型的内容 |
| `later link on`、`later link off` | 安装或移除命令和 skill |
| `later archive <会话 id>` | 归档豆包的会话 |

App 开着时每 15 分钟收集一次。想用 cron 之类的工具统一管理，就让它每 10 分钟运行 `~/.local/bin/later collect`，App 看到刚收集过就不再重复。

## 数据

放在哪里：

| 系统 | 文件夹 |
|---|---|
| macOS | `~/Library/Application Support/later/` |
| Linux | `~/.local/share/later/` |
| Windows | `%APPDATA%\Later\` |

里面有什么：

| 文件 | 内容 |
|---|---|
| `items.json` | 所有待办 |
| `conversations.db` | 读过的对话文字，像密钥的内容已经遮掉。超过 15 天的自动删除，还没做完的事用得到的除外 |
| `sent.db` | 最近 7 天的发送记录 |
| `api-key` | 自定义 API 的密钥，只发给填它时的那个地址 |
| `config.json` | 设置 |
| `app.json` | App 自己记住的事，如快捷键开没开 |

## `config.json`

常用的都在设置窗口里，下面这些只能在文件里改，都可以不写：

| 字段 | 含义 |
|---|---|
| `finder`、`judge` | 找事和审核各用哪个模型。Claude Code 写模型名，Codex 写思考强度，豆包写 `模型ID@推理强度` |
| `skip_openings` | 不看哪些开头的对话 |
| `projects`、`other_project` | 按文件夹名归到哪个项目，其余归到哪里 |
| `folders` | 对话不在默认位置时，每个 Agent 另外读哪些文件夹 |
| `also_notify` | 额外的通知命令，`{title}` 和 `{body}` 会被替换 |
| `archive_doubao` | 自动归档豆包定时任务的会话 |

用 `CODEX_HOME`、`CLAUDE_CONFIG_DIR` 这类变量改过的位置会自己找到。

## 只有你自己用的 Agent

在数据文件夹里放一个 `own.py`，不用改 Later 本身。写法和 `agents.py` 里的类一样，写完把它加进列表：

```python
class Mine(Agent):
    key, name = 'mine', '我的 Agent'
    patterns, identifier = ('talks/*.jsonl',), r'/([^/]+)\.jsonl$'
    def homes(self): return [HOME + '/.mine']
    def said(self, path, entries):
        for entry in entries: yield entry['role'], entry['text'], entry['at'], entry['folder']

AGENTS.append(Mine()); BY_KEY['mine'] = AGENTS[-1]; NAMES['mine'] = AGENTS[-1].name
```

这个文件会被当作程序运行，只放你自己写的内容。
