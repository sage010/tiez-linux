#!/usr/bin/env bash
# 构建 Linux 发布包：
#   1. 校验 release 二进制（需先执行 npm run build 与 cargo build --release --features custom-protocol）
#   2. 编译 X11 兼容垫片 libtiez-x11-compat.so
#   3. 组装 tiez-linux-x64/ 目录并打包 tiez-linux-x64.tar.gz
#   4. 若系统有 dpkg-deb，同时生成 tiez_<version>_amd64.deb
set -euo pipefail

if [ -n "${BASH_SOURCE[0]:-}" ] && [ -f "${BASH_SOURCE[0]}" ]; then
    SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
else
    SCRIPT_DIR="$PWD"
fi
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
VERSION="1.0.0"
OUT_NAME="${OUT_NAME:-tiez-linux-x64}"
OUT_DIR="${OUT_DIR:-$REPO_ROOT/$OUT_NAME}"
BIN="${BIN:-$REPO_ROOT/src-tauri/target/release/tiez-app}"
ICON_DIR="$REPO_ROOT/src-tauri/icons"

if [ ! -f "$BIN" ]; then
    echo "未找到 release 二进制：$BIN" >&2
    echo "请先执行：" >&2
    echo "  npm ci && npm run build" >&2
    echo "  (cd src-tauri && cargo build --release --features custom-protocol)" >&2
    exit 1
fi

echo "==> 编译 X11 兼容垫片"
rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR/icons" "$OUT_DIR/src"
gcc -shared -fPIC -O2 -o "$OUT_DIR/libtiez-x11-compat.so" \
    "$SCRIPT_DIR/src/tiez_x11_compat.c" -lX11 -ldl

echo "==> 复制程序与脚本"
install -m 755 "$BIN" "$OUT_DIR/tiez-app"
install -m 755 "$SCRIPT_DIR/install.sh" "$OUT_DIR/install.sh"
install -m 755 "$SCRIPT_DIR/uninstall.sh" "$OUT_DIR/uninstall.sh"
install -m 644 "$SCRIPT_DIR/src/tiez_x11_compat.c" "$OUT_DIR/src/tiez_x11_compat.c"
install -m 644 "$REPO_ROOT/docs/LINUX-PORT.md" "$OUT_DIR/README.md"

echo "==> 导出图标"
install -m 644 "$ICON_DIR/32x32.png" "$OUT_DIR/icons/32x32.png"
install -m 644 "$ICON_DIR/64x64.png" "$OUT_DIR/icons/64x64.png"
install -m 644 "$ICON_DIR/128x128.png" "$OUT_DIR/icons/128x128.png"
install -m 644 "$ICON_DIR/128x128@2x.png" "$OUT_DIR/icons/256x256.png"
install -m 644 "$ICON_DIR/icon.png" "$OUT_DIR/icons/512x512.png"
install -m 644 "$ICON_DIR/icon.png" "$OUT_DIR/icons/tiez.png"

echo "==> 打包 tar.gz"
tar -czf "$REPO_ROOT/${OUT_NAME}.tar.gz" -C "$REPO_ROOT" "$OUT_NAME"

if command -v dpkg-deb >/dev/null 2>&1; then
    echo "==> 构建 .deb"
    STAGE="$(mktemp -d)"
    trap 'rm -rf "$STAGE"' EXIT
    mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/lib/tiez" "$STAGE/usr/bin" \
             "$STAGE/usr/share/applications" "$STAGE/usr/share/doc/tiez"
    for size in 32 64 128 256 512; do
        d="$STAGE/usr/share/icons/hicolor/${size}x${size}/apps"
        mkdir -p "$d"
        install -m 644 "$OUT_DIR/icons/${size}x${size}.png" "$d/tiez.png"
    done
    install -m 755 "$OUT_DIR/tiez-app" "$STAGE/usr/lib/tiez/tiez-app"
    install -m 755 "$OUT_DIR/libtiez-x11-compat.so" "$STAGE/usr/lib/tiez/libtiez-x11-compat.so"
    install -m 644 "$OUT_DIR/src/tiez_x11_compat.c" "$STAGE/usr/lib/tiez/tiez_x11_compat.c"
    ln -s ../lib/tiez/tiez-app "$STAGE/usr/bin/tiez"
    install -m 644 "$OUT_DIR/README.md" "$STAGE/usr/share/doc/tiez/README.md"
    sed 's|@APP_EXEC@|/usr/lib/tiez/tiez-app|' "$SCRIPT_DIR/tiez.desktop.in" \
        > "$STAGE/usr/share/applications/tiez.desktop"
    cat > "$STAGE/DEBIAN/control" <<EOF
Package: tiez
Version: ${VERSION}-1
Section: utils
Priority: optional
Architecture: amd64
Maintainer: TieZ Linux port <noreply@localhost>
Depends: libgtk-3-0, libwebkit2gtk-4.0-37, libayatana-appindicator3-1, xdotool
Recommends: fonts-noto-color-emoji
Installed-Size: 14500
Description: TieZ clipboard manager (Kylin / WebKitGTK 4.0 port)
 Cross-platform clipboard history manager with search, tags, pinned items,
 rich text / image / file capture and quick paste (Alt+C). This package is
 built for GTK3 + WebKitGTK 4.0 systems such as Kylin V10 SP1.
EOF
    cat > "$STAGE/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database -q /usr/share/applications || true; fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true; fi
exit 0
EOF
    cat > "$STAGE/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database -q /usr/share/applications || true; fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true; fi
exit 0
EOF
    chmod 755 "$STAGE/DEBIAN/postinst" "$STAGE/DEBIAN/postrm"
    dpkg-deb --root-owner-group -b "$STAGE" "$REPO_ROOT/tiez_${VERSION}_amd64.deb" >/dev/null
    echo "    -> $REPO_ROOT/tiez_${VERSION}_amd64.deb"
fi

echo
echo "构建完成："
echo "  目录   : $OUT_DIR"
echo "  压缩包 : $REPO_ROOT/${OUT_NAME}.tar.gz"
