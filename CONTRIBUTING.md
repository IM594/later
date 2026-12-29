# 参与开发

欢迎修 bug，也欢迎让它多认识一种 Agent。较大的改动请先开一个 issue 说说想法。

**请不要贴真实对话**，issue、代码和测试里都一样。用编的内容代替，并留意路径、名字和密钥。

## 在本机跑起来

需要 [Rust](https://rustup.rs) 和 Node.js 22 以上，再按系统装一点东西：macOS 要 Xcode 或命令行工具；Ubuntu 要 `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev`；Windows 要 Visual Studio 的 C++ 生成工具，并在 Git Bash 里运行下面的命令。

```sh
./check.sh      # 全部测试，不碰你自己的数据，也不会真的调用模型
./build.sh      # 编译，安装包在 app/target/release/bundle
./install.sh    # 编译并装到这台电脑上，用于 macOS 和 Debian、Ubuntu
```

每个 PR 都会在 macOS、Linux、Windows 上各编译一遍、启动一次并截图。

## 代码在哪

| | |
|---|---|
| `later` | 命令和自动收集，只用 Python 3.9 自带的东西 |
| `system.py` | 三种系统不一样的地方都在这里 |
| `agents.py` | 每种 Agent 的对话放在哪、怎么读，一种一个类 |
| `engines.py` | 怎么问各个模型，一种一个类 |
| `app/page/board.js` | 每件事怎么处理、卡片怎么排，不含界面 |
| `app/page/desk.js`、`main.js`、`settings.js` | 界面，没有用框架，也不用打包 |
| `app/page/style.css` | 颜色、尺寸和样子只在这里定 |
| `app/src/` | 窗口、图标、提醒和定时（Tauri） |

## 加一种 Agent

1. 在 `agents.py` 里照着相近的写一个类：对话在哪、怎么读出谁说了什么和什么时候说的，再放进 `AGENTS`。
2. 在 `check.py` 里加一小段编的对话，格式和真的一样。
3. 用你自己的真实对话试一遍，在 PR 里写明 Agent 的版本和试了多少段。
4. 在 README 的表里加上它。

## 提交

- 代码和注释用英文，界面用中文。默认不写注释。
- 一个 PR 只做一件事，标题用 [Conventional Commits](https://www.conventionalcommits.org/)，如 `fix: read Codex conversations of 1.2`。
- 会联网、运行命令，或扩大读取范围的改动，请在说明里写清楚。Later 能读到用户的全部对话，这些地方会看得特别仔细。

## 发布

1. 改 `app/Cargo.toml` 里的版本号（只加最后一位），运行一次 `./build.sh` 让 `Cargo.lock` 跟上。
2. 在 `CHANGELOG.md` 最上面加一节 `## 版本号`，最多 5 行，只写用户现在能做什么、什么变好了。
3. 合并进 `main`。三种系统的检查通过后，GitHub 等维护者批准，再签名、送 Apple 检查，连同 tag 一起发布。

发布后的安装包和 tag 不能再改，有问题就发下一个版本。想确认安装包出自这个仓库：`gh attestation verify <安装包> --repo IM594/later`。

## 安全问题

请用仓库 Security 页面里的 “Report a vulnerability” 私下告诉我，不要开公开的 issue。
