<div align="center">
  <img src="docs/images/logo.png" alt="TieZ Logo" width="200" />

  # TieZ for Linux

  **让碎片化信息轻松流转的剪贴板工具 —— 银河麒麟 / Linux 移植版**

  [上游项目](https://github.com/jimuzhe/tiez-clipboard) · [GPL-3.0 License](LICENSE) · [移植说明](docs/LINUX-PORT.md)
</div>

---

> 本仓库是开源项目 [**jimuzhe/tiez-clipboard**](https://github.com/jimuzhe/tiez-clipboard)（TieZ）的 Linux 移植分支。
> 上游仅提供 Windows / macOS 版本；本分支面向 **银河麒麟 V10 SP1（x86_64 / UKUI / X11 / WebKitGTK 4.0）** 做了完整移植，
> 同时可用于其他使用 GTK3 + WebKitGTK 4.0 的 X11 桌面。

## ✨ 功能特性

与上游保持一致，除 Windows / macOS 专属功能外均已支持：

- **智能采集**：自动记录文本、富文本（HTML）、图片、文件和目录。
- **高效管理**：全文搜索、多色标签、置顶、备注、Emoji 面板、清理规则、隐私脱敏。
- **快捷粘贴**：全局快捷键呼出（默认 `Alt+C`）、点击条目即复制并粘贴到上一个窗口、顺序粘贴、快速粘贴。
- **桌面集成**：系统托盘驻留、开机自启、窗口置顶、内置主题（云母 / 暗黑 / 纸张 / 便签等）。
- **本地安全**：数据本地加密存储，不依赖云端即可使用。
- **扩展能力**：WebDAV / MQTT 同步、局域网文件传输、外部编辑器、AI 协作等原有能力均保留。

## 📦 安装

### 方式一：预编译包

见本仓库 [`release/`](release) 目录（点开文件后点击右上角 **Download raw file** 即可下载）：

| 文件 | 说明 |
| :--- | :--- |
| [`release/tiez-linux-x64.tar.gz`](release/tiez-linux-x64.tar.gz) | 免 root 的用户级安装包（含安装 / 卸载脚本） |
| [`release/tiez_1.0.0_amd64.deb`](release/tiez_1.0.0_amd64.deb) | 系统级安装包（`sudo dpkg -i tiez_1.0.0_amd64.deb`） |

用户级安装：

```bash
tar -xzf tiez-linux-x64.tar.gz
cd tiez-linux-x64
bash install.sh          # 安装到 ~/.local，无需 root
# 麒麟系统若提示 KYSEC: 权限不够，请改用：
# bash -s < install.sh
```

### 方式二：从源码构建

系统依赖（麒麟 V10 SP1 / Ubuntu 20.04 系，需 WebKitGTK 4.0 开发包）：

```bash
sudo apt-get install -y build-essential curl pkg-config \
  libgtk-3-dev libwebkit2gtk-4.0-dev libayatana-appindicator3-dev \
  libssl-dev librsvg2-dev libxdo-dev xdotool
# 另需 Node.js 18+ 与 Rust stable（rustup）
```

```bash
npm ci
npm run build
(cd src-tauri && cargo build --release --features custom-protocol)
bash packaging/linux/build-bundle.sh
```

> `--features custom-protocol` 必须带上，它会把前端 `dist/web` 内嵌进二进制；仓库自带的
> `src-tauri/vendor/` 是对 Tauri 2 / wry / webkit2gtk-sys 等 crate 的 WebKitGTK 4.0 兼容补丁，
> 由 `src-tauri/Cargo.toml` 的 `[patch.crates-io]` 引入，无需手动处理。

### 使用

- 启动后默认静默驻留托盘，按 **`Alt+C`** 呼出 / 隐藏剪贴板面板（可在设置中修改）。
- 点击历史条目即可复制并粘贴到之前的窗口。
- 数据目录：`~/.local/share/com.tiez/`。
- 卸载：`bash uninstall.sh`（保留历史数据），`bash uninstall.sh --purge` 一并删除。

## 🐧 Linux 移植要点

- **旧系统库兼容**：在 WebKitGTK 2.38（4.0）、libsoup 2.4、glib 2.64 上构建运行 Tauri 2，无需升级系统库。
- **IPC 修复**：WebKitGTK 2.38 无请求体 API，Linux 改走 `window.ipc.postMessage`，带参数命令调用正常。
- **X11 原生实现**：XFixes 监听剪贴板、捕获文本 / HTML / 图片 / 文件、记录来源应用、持久选区所有者、xdotool 粘贴、
  失焦隐藏、窗口位置记忆、托盘与全局快捷键。
- **麒麟安全策略兼容**：`libtiez-x11-compat.so` 自动加载，规避 kysec 下 MIT-SHM 被拒导致的崩溃、屏蔽良性 X 错误并以
  `XInitThreads()` 保证多线程安全。

详细原理、构建步骤与常见问题见 [docs/LINUX-PORT.md](docs/LINUX-PORT.md)。

## 📁 仓库结构

```
src-tauri/vendor/             WebKitGTK 4.0 / libsoup2.4 兼容补丁 crate
src-tauri/src/infrastructure/linux_api/   Linux/X11 平台实现
src-tauri/src/                应用后端（Rust）
src/                          前端界面（React + TypeScript）
packaging/linux/              安装 / 卸载 / 打包脚本与兼容垫片源码
docs/LINUX-PORT.md            麒麟 Linux 移植说明
docs/UPSTREAM-README*.md      上游原始 README（英文 / 中文）
```

## 📄 License

本项目遵循上游的 **GNU General Public License v3.0**，见 [LICENSE](LICENSE)。

- 原项目 Copyright (C) 2026 LongDz（[jimuzhe/tiez-clipboard](https://github.com/jimuzhe/tiez-clipboard)）
- Linux 移植修改部分同样以 GPL-3.0 许可发布。

---

## English Summary

This is a community Linux port (fork) of [TieZ](https://github.com/jimuzhe/tiez-clipboard), a Tauri 2 clipboard
manager. It builds and runs on older GTK3 + **WebKitGTK 4.0** (libsoup 2.4 / glib 2.64) systems such as
**Kylin V10 SP1 (UKUI / X11)**, with a native X11 clipboard backend (XFixes watcher, text/HTML/image/file
capture, source-app tracking, persistent selection owner), window management, tray and global hotkeys, plus a
small X11 compatibility shim for Kylin's kysec policy. Prebuilt packages: `tiez-linux-x64.tar.gz` and
`tiez_1.0.0_amd64.deb`. See [docs/LINUX-PORT.md](docs/LINUX-PORT.md) for details (Chinese).
