# Later

**同时开着很多 AI Agent，总有几件事在等你，但你记不住是哪几件。**

Later 住在菜单栏（Windows 和 Linux 上是托盘）里，从你和 Agent 的对话里找出忘了会有损失的事，一次只给你看一件：是什么、要做什么。不记得前因后果也能直接动手。

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/card-dark.png"><img src="docs/card.png" width="360" alt="Later 的小窗：一张卡片写着一件事，下面是查看 prompt、明天再说、做完了、不用管了"></picture></p>

## 安装

从 [Releases](https://github.com/IM594/later/releases/latest) 下载。更新时下载新的再装一遍，待办和设置都会留着。

| 系统 | 下载哪个 | 说明 |
|---|---|---|
| macOS 14 以上 | `.dmg` | 把 Later 拖进“应用程序”。电脑上没有 Apple 的命令行工具时，它会带你装好 |
| Ubuntu 22.04、Debian 12 以上 | `.deb` | `sudo apt install ./Later_*.deb` |
| Fedora | `.rpm` | `sudo dnf install ./Later-*.rpm` |
| Windows 10、11 | `.exe` | 还没有签名，系统会提示“未知发布者”，点“更多信息”再点“仍要运行” |

macOS 版每天在用。Linux 和 Windows 版是新的：安装、看待办、复制 prompt 都自动测过，通知和托盘图标还没在真实的电脑上试过，遇到问题欢迎[告诉我](https://github.com/IM594/later/issues/new/choose)。

**自己编译**：要先装好 [Rust](https://rustup.rs) 和 Node.js，步骤见[参与开发](CONTRIBUTING.md)。

打开后先选用哪个 AI 服务。选好之前，它不读对话，也不发送任何内容。

| AI 服务 | 花什么 |
|---|---|
| Claude Code、Codex | 你自己账号的额度 |
| 豆包 | 同上，电脑上装了 `doubao` 命令才会列出。按个人账号测试过 |
| 自定义 API | 按用量付费，要兼容 OpenAI 的对话接口。填 Ollama 这类本机模型的地址，对话就不出这台电脑 |
| 暂不使用 | 不去对话里找，Agent 写进来的照样收、照样提醒 |

## 怎么用

- **一次一件**。看完点“明天再说”“做完了”或“不用管了”，下一件就上来。点错了按“撤销”或 ⌘Z（Ctrl+Z）。想先看别的，用两端的箭头或两指滑动。
- **交给 Agent**。点“查看 prompt”，会看到一段用你的口吻写好的话：要做什么、做到哪了、你定过什么、做到什么样算完。没问题再按一次复制，贴给任何一个 Agent 都能接着做。
- **说一句就改**。直接打字：“已经发了”“下周一再弄”“草稿放哪了”。卡片会划掉、改期、改成剩下的事，或者回答你。
- **想知道依据，点一下卡片**。背面写着现在到哪了、下一步、日期是谁说的、来自哪次对话。
- **到时候才出现**。到某天才能做的事那天才来；有期限的马上能看到，期限还远的提前一周。
- **自己会划掉**。之后的对话里已经了结的，它会自己划掉，并写上依据。
- **少打扰**。只提醒到日子的、快截止的和拖不得的，默认一天最多 3 次，晚上不响。

所有事都在主窗口里，做完的和不用管的也能拿回来。

## 你的对话去了哪里

- 停下来超过半小时的对话里新增的部分，会发给**你选的那个 AI 服务**，用来找出待办。除此之外不发往任何地方，Later 没有自己的服务器。
- 像密钥的内容会先遮掉再发。
- 设置里的“发送记录”能看到最近 7 天每一次发了什么、模型怎么回答、哪件事没收以及为什么。
- 哪个 Agent、哪个文件夹不想让它看，在设置里关掉。把 AI 服务设为“关闭”，就不再读取，也不再发送。
- 数据都在你自己的电脑上，[具体位置](docs/reference.md#数据)，可以随时清除。

## 能读哪些 Agent

| | |
|---|---|
| 用真实对话测过 | Claude Code、Codex、Cursor、OpenCode、Copilot、Antigravity、Kimi Code、DeepSeek Harness、iFlow、Droid、Cline、Pi、豆包 |
| 只用样本测过 | Gemini CLI、WorkBuddy、CodeBuddy、ZCode、Qoder、MiniMax Code、Step Code、Grok Build、Oh My Pi |

电脑上有哪个就读哪个。Agent 更新后换了存储格式，可能会读不出来，窗口上会写明；遇到了欢迎[告诉我](https://github.com/IM594/later/issues/new/choose)。

也可以让 Agent 自己写进来：在设置里打开“允许 Agent 写入待办”，会装好 `later` 命令和给 Claude Code、Codex 的 skill。

## 更多

- [命令和配置文件](docs/reference.md)
- [参与开发](CONTRIBUTING.md)

这是一个人空闲时维护的项目，回复可能会慢。

各个 Agent 把对话放在哪、是什么格式，参考了 [CC Switch](https://github.com/farion1231/cc-switch) 和 [Magpie](https://github.com/yetone/magpie)，感谢它们。

[MIT 许可证](LICENSE)
