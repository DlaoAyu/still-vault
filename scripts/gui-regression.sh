#!/usr/bin/env bash
# GUI 回归：B-01 账号右键菜单、B-03 Ctrl+C 复制密码、B-06 --smoke 隔离与清理。
#
# 依赖：Xvfb、xdotool、xclip（Debian: apt install xvfb xdotool xclip）
# 用法：./scripts/gui-regression.sh [二进制路径]
#
# 断言基于真实 X 事件与剪贴板内容，不使用 OCR；B-04/B-05 见 docs/05-build-report.md 的人工核对记录。
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${1:-$ROOT/target/debug/stillvault}"
[ -x "$BIN" ] || { echo "找不到可执行文件：$BIN"; exit 2; }

D=":${STILLVAULT_TEST_DISPLAY_NUM:-91}"
HOME_DIR="$(mktemp -d)"
CFG_DIR="$(mktemp -d)"
export XDG_CONFIG_HOME="$CFG_DIR"
FAIL=0
PASSWORD='Smoke#Prod-2026'
# 记录运行前的冒烟临时目录数量，只断言本次运行没有新增残留。
BASE_SMOKE_DIRS=$(ls -d /tmp/stillvault-smoke-* 2>/dev/null | wc -l)

cleanup() {
  [ -n "${APP_PID:-}" ] && kill "$APP_PID" 2>/dev/null
  [ -n "${XVFB_PID:-}" ] && kill "$XVFB_PID" 2>/dev/null
  rm -rf "$HOME_DIR" "$CFG_DIR"
}
trap cleanup EXIT

Xvfb "$D" -screen 0 1280x800x24 -nolisten tcp >"$HOME_DIR/xvfb.log" 2>&1 &
XVFB_PID=$!
sleep 1.2

DISPLAY="$D" HOME="$HOME_DIR" "$BIN" --smoke --hold-secs 12 >"$HOME_DIR/app.log" 2>&1 &
APP_PID=$!
sleep 3
WID=$(DISPLAY="$D" xdotool search --class stillvault | tail -1)
[ -n "$WID" ] || { echo "FAIL 无法找到应用窗口"; exit 1; }
DISPLAY="$D" xdotool windowfocus "$WID"; sleep 0.4

clip() { DISPLAY="$D" timeout 3 xclip -o -selection clipboard 2>/dev/null; }
setclip() { printf '%s' "$1" | DISPLAY="$D" timeout 3 xclip -selection clipboard 2>/dev/null; }

# --- B-01：账号行右键菜单应出现，点击“复制密码”应把密码写入剪贴板 ---
setclip "SENTINEL"
DISPLAY="$D" xdotool mousemove 250 244 click 3; sleep 0.8
# 菜单第一项“复制密码”的位置（窗口 1280×800、默认行高）
DISPLAY="$D" xdotool mousemove 300 274 click 1; sleep 0.5
GOT=$(clip)
if [ "$GOT" = "$PASSWORD" ]; then
  echo "PASS B-01 账号行右键菜单可打开且“复制密码”生效"
else
  echo "FAIL B-01 右键菜单/菜单项未生效（剪贴板='$GOT'）"
  FAIL=1
fi

# --- B-03：点击账号行后 Ctrl+C 应复制密码，而不是表格占位符 ---
DISPLAY="$D" xdotool key Escape; sleep 0.3
setclip "SENTINEL"
DISPLAY="$D" xdotool mousemove 250 244 click 1; sleep 0.5
DISPLAY="$D" xdotool key ctrl+c; sleep 0.5
GOT=$(clip)
if [ "$GOT" = "$PASSWORD" ]; then
  echo "PASS B-03 Ctrl+C 复制密码"
else
  echo "FAIL B-03 Ctrl+C 未复制密码（剪贴板='$GOT'）"
  FAIL=1
fi

# --- B-06：冒烟模式不得写真实配置，退出后不得留下临时库 ---
# 等待 --hold-secs 到期后的正常退出，确保 on_exit 清理逻辑被执行。
wait "$APP_PID" 2>/dev/null
APP_PID=""
sleep 0.5
LEFTOVER=$(ls -d /tmp/stillvault-smoke-* 2>/dev/null | wc -l)
CONFIG=$(find "$CFG_DIR" -name config.json 2>/dev/null | wc -l)
if [ "$LEFTOVER" -le "$BASE_SMOKE_DIRS" ] && [ "$CONFIG" -eq 0 ]; then
  echo "PASS B-06 冒烟不写配置且清理临时库"
else
  echo "FAIL B-06 残留临时库=$LEFTOVER（基线 $BASE_SMOKE_DIRS） 配置=$CONFIG"
  FAIL=1
fi

[ "$FAIL" -eq 0 ] && echo "GUI 回归全部通过" || echo "GUI 回归存在失败项"
exit "$FAIL"
