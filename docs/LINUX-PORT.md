# TieZ for Linux（麒麟 V10 SP1 / UKUI 适配说明）

本目录是开源项目 [TieZ 剪贴板管理器](https://github.com/jimuzhe/tiez-clipboard)（Tauri 2 + React + Rust）
面向 **银河麒麟 V10 SP1（x86_64，GTK3 / WebKitGTK 4.0 / X11）** 的移植版本，功能与上游保持一比一。

## 安装

```bash
cd tiez-linux-x64
bash install.sh       # 安装到当前用户 ~/.local，无需 root
```

> 若系统开启 kysec 脚本执行管控，直接运行脚本可能提示 `KYSEC: 权限不够`，此时改用
> `bash -s < install.sh`（脚本会从当前目录读取同目录下的文件），效果相同。

安装后：

- 程序目录：`~/.local/share/tiez/`（`tiez-app` + `libtiez-x11-compat.so`）
- 命令行入口：`~/.local/bin/tiez`
- 桌面菜单：`~/.local/share/applications/tiez.desktop`（应用列表里搜索 “TieZ”）
- 图标：`~/.local/share/icons/hicolor/{32..512}/apps/tiez.png`

卸载：`./uninstall.sh`（保留剪贴板历史），`./uninstall.sh --purge` 连同 `~/.local/share/com.tiez` 一起删除。

## 使用

- 启动后默认静默驻留（与 Windows 版一致），按 `Alt+C` 呼出剪贴板面板；再次按下隐藏。
- 点击历史条目即复制并粘贴到之前的窗口；支持搜索、标签、置顶、图片 / 富文本 / 文件记录、设置面板、开机自启等全部原有功能。
- 数据目录：`~/.local/share/com.tiez/`（`clipboard.db`、附件、日志）。
- 可在设置中开启“开机自启”，会写入 `~/.config/autostart/TieZ.desktop`。

## 为麒麟 V10 SP1 做的移植说明

上游只发布了 Windows / macOS 版本，源码在非 Win/mac 平台基本是空桩。本移植补齐了 Linux 实现并绕开了旧系统库限制：

1. **WebKitGTK 4.0 / libsoup2.4 兼容**：上游 Tauri 2 依赖 `webkit2gtk-4.1`、`soup3` 和 glib ≥ 2.70，
   而麒麟 V10 SP1 自带 WebKitGTK 2.38.6（4.0）、libsoup 2.4、glib 2.64。
   通过 `src-tauri/vendor/` 下的本地补丁 crate（`webkit2gtk-sys`、`webkit2gtk`、`javascriptcore-rs-sys`、
   `soup3(-sys)` 兼容层、`wry`、`tauri`）让整条 Tauri 依赖栈在本机库上编译运行。
2. **IPC 通道**：WebKitGTK 2.38 没有 `webkit_uri_scheme_request_get_http_body()`（2.40 新增），
   Tauri 的 `ipc://` POST 请求体无法读取；补丁让 Linux 改走 `window.ipc.postMessage` 通道。
3. **X11 剪贴板**：新增 `src-tauri/src/infrastructure/linux_api/`：
   - XFixes 监听 CLIPBOARD 选区变化，捕获文本 / 富文本（`text/html`）/ 图片（`image/png`）/ 文件（`text/uri-list`）；
   - 读取当前前台窗口（`_NET_ACTIVE_WINDOW` / `_NET_WM_PID`）作为来源应用；
   - 写入剪贴板时由常驻线程持有选区所有权（arboard 句柄释放即丢失选区，无剪贴板管理器的桌面会丢内容）；
   - 粘贴时隐藏面板、把焦点还给上一个窗口并发送 Ctrl+V。
4. **窗口行为**：Linux 下实现 `toggle_window`、失焦自动隐藏、窗口位置记忆（避免 KWin/UKUI 每次显示重新层叠摆放导致漂移）、
   系统托盘（libayatana-appindicator）、全局快捷键（Alt+C）。
5. **系统集成**：自启动（`~/.config/autostart`）、打开数据目录 / 文件位置、应用扫描与图标读取、主题与设置等均提供 Linux 实现。
6. **`libtiez-x11-compat.so` 兼容垫片**（随程序自动加载，无需手动设置 `LD_PRELOAD`）：
   - 麒麟 kysec 会让 Xorg 拒绝未签名客户端的 MIT-SHM `ShmAttach`（BadAccess），导致 cairo 的 XCB 后端直接中止进程；
     垫片让 cairo 的 SysV SHM 探测失败，自动退回普通 PutImage 渲染；
   - GTK/GDK 默认把任何 X 错误升级为致命错误，窗口管理器在映射瞬间的焦点 / 边框竞争（BadMatch / BadImplementation 等）会误杀进程；
     垫片将这些良性错误记录后忽略；
   - 在进程启动早期调用 `XInitThreads()`，避免 GTK/WebKit/托盘多线程访问 Xlib 时触发
     “Unknown sequence number while processing queue” 中止。
   - 源码见 `packaging/linux/src/tiez_x11_compat.c`（安装后也位于 `~/.local/share/tiez/`）。

## 从源码构建

系统依赖（以麒麟 V10 SP1 / Ubuntu 20.04 系为例）：

```bash
sudo apt-get install -y build-essential curl pkg-config \
  libgtk-3-dev libwebkit2gtk-4.0-dev libayatana-appindicator3-dev \
  libssl-dev librsvg2-dev libxdo-dev xdotool
# Node.js 18+ 与 Rust stable（rustup）
```

构建：

```bash
npm ci
npm run build
(cd src-tauri && cargo build --release --features custom-protocol)
bash packaging/linux/build-bundle.sh
```

> `--features custom-protocol` 必须带上，否则 release 二进制仍会去加载 `http://localhost:1420` 而不会内嵌 `dist/web`。

`build-bundle.sh` 会编译垫片、组装 `tiez-linux-x64/`，并生成 `tiez-linux-x64.tar.gz` 与 `tiez_1.0.0_amd64.deb`。

## 常见问题

- **emoji 显示为方块**：系统未安装彩色 emoji 字体时会出现。可将 `fonts-noto-color-emoji` 中的
  `NotoColorEmoji.ttf` 复制到 `~/.local/share/fonts/` 后执行 `fc-cache -f`，重启 TieZ 即可。
- **启动后没有窗口**：与 Windows 版一致，默认静默驻留托盘，按 `Alt+C` 呼出；托盘图标在任务栏右下角。
- **文件 / 富文本记录**：默认关闭（与上游一致），在“设置 → 剪贴板”中打开“记录文件”“保留格式”即可。
- **直接执行脚本提示 KYSEC 权限不够**：麒麟安全策略限制脚本直接执行，使用 `bash -s < install.sh` / `bash -s < uninstall.sh`。

## 已知平台差异

- 仅支持 X11 会话（麒麟 V10 SP1 默认 UKUI/X11）。
- 上游的 Windows 专属功能（Windows 剪贴板历史、UAC 提权自启、注册表 Win+V 优化等）与 macOS 专属功能（灵动毛玻璃、辅助功能权限等）
  在 Linux 上不适用，相关入口保持原样但不会生效，其余功能与上游一致。
- 未签名程序无法使用 MIT-SHM 属于系统安全策略，垫片仅做降级处理，不影响功能。
