#!/usr/bin/env bash
# 1.0.4 新增能力的 GUI 回归：
#   B-07 表头与数据列对齐（截图像素校验）
#   B-08 服务名：详情展示 + 表单字段绑定（复制校验）
#   B-09 地址/主机列复制：剪贴板内容与 Toast
#   B-10 关闭按钮行为持久化到 config.json
#   B-11 锁屏/休眠自动锁定开关持久化到 config.json
#   B-12 环境分组：分组容器/间距/标题栏截图为证（视觉项，脚本记录截图路径）
#
# 依赖：Xvfb、xdotool、xclip、ImageMagick、python3 + Pillow
# 用法：./scripts/gui-regression-1.0.4.sh [二进制路径]
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${1:-$ROOT/target/debug/stillvault}"
[ -x "$BIN" ] || { echo "找不到可执行文件：$BIN"; exit 2; }
EVID="$ROOT/test-evidence/retest-1.0.4"
REG="$EVID/regression"
LOGS="$EVID/logs"
mkdir -p "$REG" "$LOGS"
PY="${PYTHON_BIN:-python3}"
LOG="$LOGS/gui-regression-1.0.4.log"
: >"$LOG"
exec > >(tee -a "$LOG") 2>&1

D=":96"
export DISPLAY="$D"
export WINIT_X11_SCALE_FACTOR=1
CFG="$(mktemp -d)"; HOME_DIR="$(mktemp -d)"
PASS=0; FAIL=0
ok() { PASS=$((PASS + 1)); echo "PASS $1"; }
bad() { FAIL=$((FAIL + 1)); echo "FAIL $1"; }
check() { if [ "$2" = "0" ]; then ok "$1"; else bad "$1"; fi; }  # 0=通过

Xvfb "$D" -screen 0 1920x1200x24 -nolisten tcp >"$LOGS/xvfb-reg.log" 2>&1 & XPID=$!
APP_PID=""
trap 'kill "$APP_PID" 2>/dev/null; kill "$XPID" 2>/dev/null; rm -rf "$CFG" "$HOME_DIR"' EXIT
for _ in $(seq 1 40); do
  xdpyinfo -display "$D" >/dev/null 2>&1 && break
  sleep 0.25
done

HOME="$HOME_DIR" STILLVAULT_CONFIG_DIR="$CFG" "$BIN" --smoke --hold-secs 300 \
  --window-size 1280x800 --ui-scale 1.0 >"$LOGS/app-reg.log" 2>&1 &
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
click() { xdotool mousemove "$1" "$2"; sleep 0.3; xdotool click 1; sleep 0.9; }
shot() { import -window "$WID" "$REG/$1" 2>/dev/null; }

# ---------- B-07 表头对齐 ----------
shot "B-07-table-alignment-1280x800.png"
if "$PY" "$ROOT/scripts/check-table-alignment.py" "$REG/B-07-table-alignment-1280x800.png" \
  --header-y 222:236 --row-y 250:300 --x 240:980 >"$REG/B-07-alignment.txt" 2>&1; then
  ok "B-07 表头与数据列对齐（1280×800 @100%）"
else
  bad "B-07 表头与数据列对齐（1280×800 @100%）"
fi
cat "$REG/B-07-alignment.txt"

# ---------- B-08 服务名 ----------
click 100 429            # 选中「财务库 Oracle」
shot "B-08-service-name-detail.png"
click 898 277            # 操作列「编辑账号」
sleep 0.6
shot "B-08-service-name-form.png"
click 700 452            # 服务名字段
xdotool key ctrl+a; sleep 0.2; xdotool key ctrl+c; sleep 0.5
SVC="$(xclip -o -selection clipboard 2>/dev/null)"
[ "$SVC" = "FINPDB" ]; check "B-08 服务名字段绑定值（复制到剪贴板：$SVC）" "$?"
xdotool key Escape; sleep 0.6

# ---------- B-09 地址列复制 ----------
click 100 200            # 选中「订单库 MySQL」
printf 'SENTINEL' | xclip -selection clipboard 2>/dev/null
xdotool mousemove 600 277; sleep 0.3; xdotool click 3; sleep 1.0
shot "B-09-context-menu.png"
click 640 350            # 菜单「复制地址」
sleep 0.4
shot "B-09-toast-address-copied.png"
ADDR="$(xclip -o -selection clipboard 2>/dev/null)"
[ "$ADDR" = "db.internal" ]; check "B-09 地址复制写入剪贴板（$ADDR）" "$?"

# ---------- B-10 关闭行为持久化 ----------
click 1218 66            # 设置
sleep 0.6
xdotool mousemove 600 500; for _ in 1 2 3 4 5; do xdotool click 5; sleep 0.12; done
sleep 0.8
shot "B-10-close-behavior.png"
click 250 608            # 「最小化到系统托盘」单选（圆心实测 250,608）
sleep 0.6
grep -q '"minimize_to_tray"' "$CFG/config.json" 2>/dev/null
check "B-10 关闭行为写入 config.json（minimize_to_tray）" "$?"
cat "$CFG/config.json" 2>/dev/null | tr -d '\n' | head -c 400; echo

# ---------- B-11 锁屏/休眠开关持久化 ----------
click 28 68              # 返回工作区
click 1218 66            # 设置（回到顶部）
sleep 0.8
shot "B-11-session-lock-toggle.png"
click 1200 290           # 「锁屏 / 休眠时自动锁定」复选框
sleep 0.8
grep -q '"lock_on_session_lock": false' "$CFG/config.json" 2>/dev/null
check "B-11 锁屏锁定开关写入 config.json（false）" "$?"
shot "B-11-session-lock-off.png"

# ---------- B-12 环境分组视觉 ----------
click 28 68
sleep 0.8
shot "B-12-environment-grouping.png"
[ -f "$REG/B-12-environment-grouping.png" ]; check "B-12 环境分组截图产出" "$?"

# ---------- B-14 账号切换环境 ----------
SMOKE_VAULT=$(ls -dt /tmp/stillvault-smoke-*/vault.svvault 2>/dev/null | head -1)
BEFORE=$(sha256sum "$SMOKE_VAULT" 2>/dev/null | cut -d' ' -f1)
click 898 277            # 编辑账号（订单库/生产 app_rw）
sleep 0.4
shot "B-14-account-env-selector.png"
click 488 180            # 展开环境下拉
sleep 0.4
shot "B-14-account-env-dropdown.png"
click 456 262            # 选择「测试」
sleep 0.3
click 900 690            # 保存
sleep 1.2
shot "B-14-account-env-switched.png"
AFTER=$(sha256sum "$SMOKE_VAULT" 2>/dev/null | cut -d' ' -f1)
[ -n "$BEFORE" ] && [ "$BEFORE" != "$AFTER" ]
check "B-14 切换环境后库文件已改写（${BEFORE:0:8} → ${AFTER:0:8}）" "$?"

# ---------- 既有主流程冒烟：复制密码 ----------
printf 'SENTINEL' | xclip -selection clipboard 2>/dev/null
xdotool windowfocus --sync "$WID" 2>/dev/null
xdotool key ctrl+c; sleep 0.6
PW="$(xclip -o -selection clipboard 2>/dev/null)"
[ "$PW" = "Smoke#Prod-2026" ]; check "主流程 Ctrl+C 复制密码（$PW）" "$?"
shot "B-13-copy-password-toast.png"

echo "========================"
echo "GUI 回归：PASS=$PASS FAIL=$FAIL"
[ "$FAIL" -eq 0 ]
