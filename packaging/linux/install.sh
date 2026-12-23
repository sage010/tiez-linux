#!/usr/bin/env bash
# TieZ installer for Linux desktops (Kylin V10 SP1 / UKUI and other X11 desktops).
# Installs per-user by default (no root required); set PREFIX=/usr/local when
# running as root to install system-wide.
set -euo pipefail

if [ -n "${BASH_SOURCE[0]:-}" ] && [ -f "${BASH_SOURCE[0]}" ]; then
    SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
else
    # Started as `bash -s < install.sh` (needed on systems with kysec script control).
    SCRIPT_DIR="$PWD"
fi

if [ -z "${PREFIX:-}" ]; then
    if [ "$(id -u)" = "0" ]; then
        PREFIX="/usr/local"
    else
        PREFIX="$HOME/.local"
    fi
fi

APP_DIR="$PREFIX/share/tiez"
BIN_DIR="$PREFIX/bin"
APP_DESKTOP_DIR="$PREFIX/share/applications"
ICON_BASE="$PREFIX/share/icons/hicolor"

echo "==> 安装 TieZ 到 $APP_DIR"
mkdir -p "$APP_DIR" "$BIN_DIR" "$APP_DESKTOP_DIR"
install -m 755 "$SCRIPT_DIR/tiez-app" "$APP_DIR/tiez-app"
install -m 755 "$SCRIPT_DIR/libtiez-x11-compat.so" "$APP_DIR/libtiez-x11-compat.so"
install -m 644 "$SCRIPT_DIR/src/tiez_x11_compat.c" "$APP_DIR/tiez_x11_compat.c"
install -m 644 "$SCRIPT_DIR/icons/tiez.png" "$APP_DIR/tiez.png"

echo "==> 创建命令行入口 $BIN_DIR/tiez"
ln -sfn "$APP_DIR/tiez-app" "$BIN_DIR/tiez"

echo "==> 安装图标"
for size in 32 64 128 256 512; do
    dir="$ICON_BASE/${size}x${size}/apps"
    mkdir -p "$dir"
    install -m 644 "$SCRIPT_DIR/icons/${size}x${size}.png" "$dir/tiez.png"
done

echo "==> 写入桌面菜单项"
DESKTOP_FILE="$APP_DESKTOP_DIR/tiez.desktop"
cat > "$DESKTOP_FILE" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=TieZ
Name[zh_CN]=TieZ 剪贴板
Comment=Clipboard manager with history, search and quick paste
Comment[zh_CN]=剪贴板历史管理、搜索与快捷粘贴
Exec="$APP_DIR/tiez-app"
Icon=tiez
Terminal=false
Categories=Utility;GTK;
Keywords=clipboard;paste;history;剪贴板;粘贴;
StartupNotify=false
StartupWMClass=Tiez-app
EOF
chmod 644 "$DESKTOP_FILE"

# 之前通过应用内开关启用过开机自启时，把 Exec 指向新安装位置。
AUTOSTART_FILE="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/TieZ.desktop"
if [ -f "$AUTOSTART_FILE" ]; then
    echo "==> 更新开机自启动路径"
    python3 - "$AUTOSTART_FILE" "$APP_DIR/tiez-app" <<'PY'
import sys
path, exe = sys.argv[1], sys.argv[2]
lines = open(path, encoding="utf-8").read().splitlines()
out = []
for line in lines:
    if line.startswith("Exec="):
        out.append(f'Exec="{exe}" --minimized')
    else:
        out.append(line)
open(path, "w", encoding="utf-8").write("\n".join(out) + "\n")
PY
fi

# 刷新桌面缓存（工具不存在时忽略）。
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APP_DESKTOP_DIR" >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f "$ICON_BASE" >/dev/null 2>&1 || true

echo
echo "TieZ 安装完成。"
echo "  程序位置 : $APP_DIR/tiez-app"
echo "  命令行   : $BIN_DIR/tiez"
echo "  桌面菜单 : $DESKTOP_FILE"
echo "  启动方式 : 桌面菜单搜索 “TieZ”，或终端执行 tiez；按 Alt+C 呼出剪贴板面板。"
