#!/usr/bin/env bash
# 交叉编译 Windows x64 产物：便携 ZIP + NSIS 安装包。
# 依赖：rustup target add x86_64-pc-windows-gnu；mingw-w64；nsis；zip。
# 完全离线构建：请在联网环境先 `cargo fetch`，之后可用 `--offline`。
set -euo pipefail

cd "$(dirname "$0")/.."
VERSION="$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"(.*)".*/\1/')"
TARGET="x86_64-pc-windows-gnu"
DIST="dist"
EXE="target/${TARGET}/release/stillvault.exe"

mkdir -p "$DIST"

echo "==> 构建 ${TARGET} release（版本 ${VERSION}）"
cargo build --release --locked --target "$TARGET" -p stillvault-app ${CARGO_OFFLINE:+--offline}

test -f "$EXE" || { echo "未找到 $EXE"; exit 1; }

echo "==> 生成便携包"
STAGE="$(mktemp -d)"
cp "$EXE" "$STAGE/stillvault.exe"
printf '静匣 StillVault %s（Windows x64 便携版）\r\n完全离线：不联网、无遥测、无自动更新。\r\n主密码无法找回，请备份库文件与主密码。\r\nLicense: MIT (Copyright (c) 2026 DlaoAyu)\r\n' "$VERSION" > "$STAGE/离线说明.txt"
( cd "$STAGE" && zip -9 -q -r "$OLDPWD/$DIST/StillVault-${VERSION}-x64-portable.zip" . )
rm -rf "$STAGE"

echo "==> 生成 NSIS 安装包"
if command -v makensis >/dev/null 2>&1; then
  # makensis 以 .nsi 所在目录为相对基准，这里传绝对路径。
  makensis -V2 -DVERSION="$VERSION" -DSRCEXE="$PWD/$EXE" -DICON="$PWD/assets/stillvault.ico" \
    -DOUTFILE="$PWD/$DIST/StillVault-Setup-${VERSION}-x64.exe" installer/stillvault.nsi
else
  echo "警告：未安装 makensis，跳过安装包。安装 NSIS 后重跑本脚本。" >&2
fi

echo "==> 产物"
ls -lh "$DIST"
