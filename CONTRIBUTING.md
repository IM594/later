# 贡献指南

[English](CONTRIBUTING.en.md)

欢迎提交问题修复、新的 Agent 支持和文档改进。

## 开始之前

- 问题修复和文档改进可直接提交 PR。
- 新功能、架构调整、新增依赖和数据格式变更，请先[提交功能建议](https://github.com/IM594/later/issues/new/choose)，方案确认后再编写代码。未经讨论的大型 PR 可能会被直接关闭。
- issue、代码、测试和截图中**不得包含真实对话、姓名、本机路径或密钥**，请使用虚构内容。
- 安全漏洞请通过仓库 Security 页面的“Report a vulnerability”私下报告。

## 开发环境

需要 [Rust](https://rustup.rs) 和 Node.js 22 及以上版本，以及各系统的编译工具：

| 系统      | 依赖                                                                              |
| ------- | ------------------------------------------------------------------------------- |
| macOS   | Xcode 或命令行工具                                                                    |
| Ubuntu  | `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev` |
| Windows | Visual Studio 的 C++ 生成工具，并在 Git Bash 中运行以下命令                                    |

```sh
./check.sh      # 运行全部测试，不读取个人数据，也不调用模型
./build.sh      # 编译，安装包位于 target/release/bundle
./install.sh    # 编译并安装到本机，适用于 macOS、Debian 和 Ubuntu
```

## 提交流程

所有改动都通过 PR 进入 `main`，包括维护者的改动，不能直接推送。

1. 从最新的 `main` 创建分支，命名为 `type/简短说明`，例如 `fix/codex-dates`。外部贡献者请先 fork 仓库。
2. 完成改动并运行 `./check.sh`。
3. 提交 PR 并填写模板。一个 PR 只处理一个主题。
4. 首次及后续的外部 PR 均需维护者批准后运行检查。检查内容包括标题格式，以及在 macOS、Linux 和 Windows 上测试、编译、启动并截图。
5. 检查通过、获得一位维护者批准并解决全部审查意见后，以 squash 方式合并，PR 标题即为 `main` 上的提交标题。

## 提交标题

提交和 PR 标题使用 [Conventional Commits](https://www.conventionalcommits.org/)，必须包含 scope，使用英文，不超过 72 个字符：

```
type(scope): summary
```

| type       | 用途         |
| ---------- | ---------- |
| `feat`     | 新功能        |
| `fix`      | 问题修复       |
| `perf`     | 性能改进       |
| `refactor` | 不改变行为的代码调整 |
| `test`     | 测试         |
| `docs`     | 文档         |
| `build`    | 编译和打包      |
| `ci`       | 自动检查       |
| `chore`    | 其他维护工作     |
| `revert`   | 撤销之前的改动    |

| scope     | 范围                          |
| --------- | --------------------------- |
| `app`     | 界面、窗口、通知和托盘，即 `app/`        |
| `core`    | 收集、判断和待办数据，即 `core/`        |
| `agents`  | 读取各 Agent 的对话，即 `core/src/agents/` |
| `engines` | 调用 AI 服务，即 `core/src/engines/`     |
| `system`  | 系统差异，即 `core/src/system.rs`          |
| `skill`   | 供 Agent 使用的 skill           |
| `release` | 签名、版本和发布                    |
| `docs`    | 文档                          |
| `repo`    | 仓库设置、模板和自动检查                |
| `deps`    | 第三方依赖                       |

示例：`fix(core): keep the year of a date`、`feat(agents): read Gemini CLI`。

不兼容的改动在冒号前加 `!`，并在 PR 中说明影响，例如 `refactor(core)!: rename the data folder`。

## 架构

```
app/page  →  app/src  →  core
  界面        应用外壳     核心，即 later 命令
```

| 位置                   | 职责                                                          |
| -------------------- | ----------------------------------------------------------- |
| `app/page/`          | 界面。`board.js` 处理事项操作和排序，`style.css` 定义颜色和尺寸                 |
| `app/src/`           | 窗口、托盘、通知和定时任务，基于 Tauri                                      |
| `core/src/main.rs`   | `later` 命令。应用、Agent 和定时工具均通过它读写数据                            |
| `core/src/agents/`   | 各 Agent 的对话位置和格式，每种格式一个文件                                   |
| `core/src/engines/`  | 各 AI 服务的调用方式，每种服务一个文件                                       |
| `core/src/collect/`  | 自动收集：识别待办、检查未回复的对话、核对完成情况、撰写 prompt、发送通知                    |
| `core/src/items.rs`  | 待办数据的内容、变更和排序                                               |
| `core/src/dates.rs`  | 日期的识别和显示                                                    |
| `core/src/ask.rs`    | 向模型提问的唯一入口，写入发送记录                                           |
| `core/src/system.rs` | macOS、Linux 和 Windows 的差异                                    |

核心以独立程序 `later-command` 随应用打包，应用未启动时同样可用。

改动需遵守以下规则：

1. **界面不访问网络，也不直接修改待办数据。** 所有修改通过 `later` 命令完成。
2. **新增 Agent 或 AI 服务时，只增加对应的文件**，并加入 `ALL`，不在其他位置加入针对特定产品的代码。豆包的对话保存在云端，读取和清理的代码位于 `core/src/doubao.rs`。
3. **待办相关的模型请求统一经过 `core/src/ask.rs` 中的 `ask()`**，确保写入发送记录。选择 AI 服务时的连接测试除外，它只发送固定文字。
4. **疑似密钥的内容必须在保存和发送前遮盖。**
5. **不修改或删除其他应用的对话。** 仅可清理 Later 自身产生的内容，以及用户明确开启的归档。
6. **新版本必须能读取旧版本的数据。** 可以增加字段，不得改变已有字段的含义。
7. **不新增第三方依赖**，确有必要时先提交功能建议。界面不使用框架。

## 新增 Agent

1. 在 `core/src/agents/` 中参照格式相近的文件编写，说明对话位置，以及角色、内容和时间的读取方式，并加入 `mod.rs` 的 `ALL`。
2. 在 `core/tests/conversations.rs` 中添加一段虚构对话，格式与实际一致。
3. 使用自己的真实对话在本机验证，并在 PR 中注明 Agent 版本和验证的对话数量。
4. 更新中英文 README 中的 Agent 列表，以及 `docs/reference.md` 中的验证情况。

## 代码与文档

- 代码、注释和提交标题使用英文，界面使用中文。默认不写注释，仅在代码无法表达原因时添加一行。
- 命名和写法与周围代码保持一致。
- 文档使用正式、简洁的书面语，直接说明功能和用法。
- README 和贡献指南的中英文版本需同步更新。

## 发布

由维护者执行：

1. 更新 `app/Cargo.toml` 中的版本号，每次仅增加最后一位，并运行 `./build.sh` 更新 `Cargo.lock`。
2. 在 `CHANGELOG.md` 顶部添加该版本的说明，不超过 5 行，仅列出用户可用的新功能和改进。
3. 合并至 `main`。检查通过后，由维护者在 GitHub 上批准，随后自动完成签名、Apple 公证、创建 tag 和发布。

已发布的安装包和 tag 不可更改，如有问题应发布新版本。验证安装包来源：

```sh
gh attestation verify <安装包> --repo IM594/later
```
