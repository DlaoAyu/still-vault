#!/usr/bin/env bash
# 1.0.5 托盘唤起缺陷的 GUI/等效回归（Linux 侧可自动化的部分）：
#   S-01 隐藏/关闭到托盘相关的窗口命令映射由单元测试覆盖（cargo test），本脚本只做进程级验证
#   S-02 二次启动：不产生第二个实例，第二个进程快速退出，已有窗口保持唯一
#   S-03 二次启动后主窗口仍可见、标题不变（图标/窗口资源未被破坏）
#   S-04 关闭窗口（默认退出策略）→ 进程退出、实例锁释放，可再次启动
#
# 真实托盘点击（左键/双击/菜单）与隐藏后唤出只能在本机 Windows 或 Wine 下验证：
# 见 scripts/win-tray-smoke.sh 与此脚本在无 Wine 时的明确标注。
#
# 依赖：Xvfb、xdotool
# 用法：./scripts/gui-regression-1.0.5.sh [二进制路径]
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${1:-$ROOT/target/debug/stillvault}"
[ -x "$BIN" ] || { echo "找不到可执行文件：$BIN"; exit 2; }
EVID="$ROOT/test-evidence/retest-1.0.5"
REG="$EVID/regression"
LOGS="$EVID/logs"
mkdir -p "$REG" "$LOGS"
LOG="$LOGS/gui-regression-1.0.5.log"
: >"$LOG"
exec > >(tee -a "$LOG") 2>&1

D=":97"
export DISPLAY="$D"
export WINIT_X11_SCALE_FACTOR=1
# R-05：剪贴板自动清除用 2 秒 TTL 验证到期即清（正式默认 20 秒）。
export STILLVAULT_CLIPBOARD_TTL_SECS=2
CFG="$(mktemp -d)"; HOME_DIR="$(mktemp -d)"
PASS=0; FAIL=0
ok() { PASS=$((PASS + 1)); echo "PASS $1"; }
bad() { FAIL=$((FAIL + 1)); echo "FAIL $1"; }
check() { if [ "$2" = "0" ]; then ok "$1"; else bad "$1"; fi; }  # 0=通过

Xvfb "$D" -screen 0 1920x1200x24 -nolisten tcp >"$LOGS/xvfb-1.0.5.log" 2>&1 & XPID=$!
APP_PID=""
cleanup() {
  kill "$APP_PID" 2>/dev/null
  pkill -f "STILLVAULT_CONFIG_DIR=$CFG" 2>/dev/null
  kill "$XPID" 2>/dev/null
  rm -rf "$CFG" "$HOME_DIR"
}
trap cleanup EXIT
for _ in $(seq 1 40); do
  xdpyinfo -display "$D" >/dev/null 2>&1 && break
  sleep 0.25
done

HOME="$HOME_DIR" STILLVAULT_CONFIG_DIR="$CFG" "$BIN" --smoke --hold-secs 300 \
  --window-size 1280x800 --ui-scale 1.0 >"$LOGS/app-1.0.5.log" 2>&1 &
APP_PID=$!
WID=""
for _ in $(seq 1 80); do
  WID=$(xdotool search --class stillvault 2>/dev/null | tail -1)
  [ -n "$WID" ] && break
  sleep 0.25
done
[ -n "$WID" ] || { echo "FAIL 应用未启动"; exit 1; }
sleep 2.5
xdotool windowfocus --sync "$WID" 2>/dev/null

# ---------- S-02 二次启动不产生第二个实例 ----------
count_procs() { pgrep -fc "stillvault --smoke --hold-secs 300" 2>/dev/null || echo 0; }
START_MS=$(date +%s%3N)
HOME="$HOME_DIR" STILLVAULT_CONFIG_DIR="$CFG" "$BIN" --hold-secs 60 \
  --window-size 1280x800 >"$LOGS/second-instance-1.0.5.log" 2>&1
SECOND_RC=$?
END_MS=$(date +%s%3N)
ELAPSED=$((END_MS - START_MS))
echo "第二个进程退出码=$SECOND_RC 耗时=${ELAPSED}ms"
cat "$LOGS/second-instance-1.0.5.log" >>"$LOG"
[ "$SECOND_RC" = "0" ]; check "S-02 二次启动进程正常退出（退出码 0）" "$?"
[ "$ELAPSED" -lt 5000 ]; check "S-02 二次启动进程快速退出（${ELAPSED}ms < 5000ms）" "$?"
PROCS=$(count_procs)
[ "$PROCS" -eq 1 ]; check "S-02 仍只有 1 个实例进程（实际 $PROCS）" "$?"

# ---------- S-03 已有窗口唯一、可见、标题不变 ----------
WCOUNT=$(xdotool search --class stillvault 2>/dev/null | wc -l | tr -d ' ')
[ "$WCOUNT" -eq 1 ]; check "S-03 仍只有 1 个应用窗口（实际 $WCOUNT）" "$?"
VIS=$(xdotool search --onlyvisible --class stillvault 2>/dev/null | wc -l | tr -d ' ')
[ "$VIS" -eq 1 ]; check "S-03 已有窗口仍然可见（可见窗口 $VIS）" "$?"
TITLE=$(xdotool getwindowname "$WID" 2>/dev/null)
[ "$TITLE" = "静匣 StillVault" ]; check "S-03 窗口标题未变（$TITLE）" "$?"
kill -0 "$APP_PID" 2>/dev/null; check "S-03 原实例进程仍在运行" "$?"
import -window "$WID" "$REG/S-03-main-window-after-second-launch.png" 2>/dev/null

# ---------- S-05 剪贴板到期自动清除（R-05，TTL=2s） ----------
clip_get() { xclip -o -selection clipboard 2>/dev/null | tr -d '\n'; }
xdotool windowfocus --sync "$WID" 2>/dev/null
xdotool mousemove 300 214; sleep 0.3; xdotool click 1; sleep 0.6
xdotool key ctrl+c; sleep 0.8
C1="$(clip_get)"
[ "$C1" = "Smoke#Prod-2026" ]; check "S-05 Ctrl+C 复制密码写入剪贴板" "$?"
sleep 1
C2="$(clip_get)"
[ "$C2" = "Smoke#Prod-2026" ]; check "S-05 未到 TTL 时仍保留（1s）" "$?"
sleep 2.5
C3="$(clip_get)"
[ -z "$C3" ]; check "S-05 到期后自动清空（2s TTL）" "$?"
# 新复制取消旧计时：两次复制间隔 1.2s，旧 deadline 到时不得清掉新内容
xdotool mousemove 300 214; sleep 0.3; xdotool click 1; sleep 0.4
xdotool key ctrl+c; sleep 1.2
xdotool key ctrl+c; sleep 1.2
C4="$(clip_get)"
[ "$C4" = "Smoke#Prod-2026" ]; check "S-05 新复制取消旧计时（2.4s 时仍在）" "$?"
sleep 1.5
C5="$(clip_get)"
[ -z "$C5" ]; check "S-05 新计时到期后清空" "$?"

# ---------- S-04 关闭窗口 → 进程退出、实例锁释放 ----------
xdotool windowclose "$WID" 2>/dev/null
GONE=1
for _ in $(seq 1 40); do
  if ! kill -0 "$APP_PID" 2>/dev/null; then GONE=0; break; fi
  sleep 0.25
done
[ "$GONE" = "0" ]; check "S-04 关闭窗口后进程退出" "$?"
# 锁释放后可再次启动
HOME="$HOME_DIR" STILLVAULT_CONFIG_DIR="$CFG" "$BIN" --hold-secs 6 \
  --window-size 1280x800 >"$LOGS/restart-1.0.5.log" 2>&1 &
RESTART_PID=$!
WID2=""
for _ in $(seq 1 60); do
  WID2=$(xdotool search --class stillvault 2>/dev/null | tail -1)
  [ -n "$WID2" ] && break
  sleep 0.25
done
[ -n "$WID2" ]; check "S-04 实例锁已释放：可再次启动（窗口 $WID2）" "$?"
kill "$RESTART_PID" 2>/dev/null

echo
echo "== gui-regression-1.0.5: PASS=$PASS FAIL=$FAIL =="
[ "$FAIL" -eq 0 ]
