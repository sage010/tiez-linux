#!/usr/bin/env bash
# Removes the TieZ installation created by install.sh.
# User data (~/.local/share/com.tiez) is kept unless --purge is given.
set -euo pipefail

if [ -z "${PREFIX:-}" ]; then
    if [ "$(id -u)" = "0" ]; then
        PREFIX="/usr/local"
    else
        PREFIX="$HOME/.local"
    fi
fi

APP_DIR="$PREFIX/share/tiez"
BIN_DIR="$PREFIX/bin"
DESKTOP_FILE="$PREFIX/share/applications/tiez.desktop"
ICON_BASE="$PREFIX/share/icons/hicolor"

# Stop a running instance (best effort).
pkill -x tiez-app >/dev/null 2>&1 || true

rm -f "$BIN_DIR/tiez"
rm -f "$DESKTOP_FILE"
for size in 32 64 128 256 512; do
    rm -f "$ICON_BASE/${size}x${size}/apps/tiez.png"
done
rm -rf "$APP_DIR"
rm -f "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/TieZ.desktop"

command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$PREFIX/share/applications" >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f "$ICON_BASE" >/dev/null 2>&1 || true

if [ "${1:-}" = "--purge" ]; then
    rm -rf "${XDG_DATA_HOME:-$HOME/.local/share}/com.tiez"
    echo "已卸载 TieZ 并删除用户数据。"
else
    echo "已卸载 TieZ（剪贴板历史仍保留在 ~/.local/share/com.tiez，加 --purge 可一并删除）。"
fi
