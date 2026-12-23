#!/usr/bin/env bash
# 1.0.4 布局审计截图：三尺寸 × 三缩放 + 各页面/弹窗/空状态/Toast/锁定。
#
# 依赖：Xvfb、xdotool、xclip、ImageMagick(import)
# 用法：./scripts/gui-shots.sh [二进制路径]
# 说明：
# - 以 WINIT_X11_SCALE_FACTOR=1 启动，物理像素 = 逻辑像素 × --ui-scale，
#   因此 960x640@200% 截图正好是 1920x1280，可验证逻辑 960x640 下的排版。
# - --window-size / --ui-scale 是 1.0.4 新增的测试用启动参数，不改变默认行为。
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${1:-$ROOT/target/debug/stillvault}"
[ -x "$BIN" ] || { echo "找不到可执行文件：$BIN"; exit 2; }

EVID="$ROOT/test-evidence/retest-1.0.4"
SHOTS="$EVID/screenshots"
LOGS="$EVID/logs"
mkdir -p "$SHOTS" "$LOGS"
LOG="$LOGS/gui-shots.log"
: >"$LOG"
exec > >(tee -a "$LOG") 2>&1

D=":${STILLVAULT_SHOT_DISPLAY:-94}"
export DISPLAY="$D"
export WINIT_X11_SCALE_FACTOR=1
XVFB_PID=""

start_xvfb() {
  Xvfb "$D" -screen 0 3200x2000x24 -nolisten tcp >"$LOGS/xvfb.log" 2>&1 &
  XVFB_PID=$!
  sleep 1.2
}
stop_xvfb() {
  [ -n "$XVFB_PID" ] && kill "$XVFB_PID" 2>/dev/null
  wait "$XVFB_PID" 2>/dev/null
  XVFB_PID=""
}
wait_window() {
  WID=""
  for _ in $(seq 1 80); do
    WID=$(xdotool search --class stillvault 2>/dev/null | tail -1)
    [ -n "$WID" ] && return 0
    sleep 0.25
  done
  return 1
}
shot() { import -window "$WID" "$SHOTS/$1" 2>/dev/null || echo "WARN 截图失败：$1"; }
click() { xdotool mousemove "$1" "$2"; sleep 0.3; xdotool click 1; sleep 0.9; }
wheel() { xdotool mousemove "$1" "$2"; for _ in $(seq 1 "$3"); do xdotool click 5; sleep 0.15; done; sleep 0.8; }

start_xvfb

# ================= 矩阵：3 种窗口 × 3 种缩放 =================
if [ "${SKIP_MATRIX:-0}" != "1" ]; then
for size in 960x640 1280x800 1440x900; do
  w="${size%x*}"; h="${size#*x}"
  for scale in 1.0 1.5 2.0; do
    pct=$(awk -v s="$scale" 'BEGIN{printf "%d", s*100}')
    pw=$(awk -v w="$w" -v s="$scale" 'BEGIN{printf "%d", w*s}')
    ph=$(awk -v h="$h" -v s="$scale" 'BEGIN{printf "%d", h*s}')
    cfg="$(mktemp -d)"; home="$(mktemp -d)"
    # 物理窗口 = 逻辑尺寸 × 缩放，配合 --ui-scale 让逻辑视口恒为 w×h。
    HOME="$home" STILLVAULT_CONFIG_DIR="$cfg" "$BIN" --smoke --hold-secs 30 \
      --window-size "${pw}x${ph}" --ui-scale "$scale" >"$LOGS/app-${size}-${pct}.log" 2>&1 &
    APP_PID=$!
    if wait_window; then
      sleep 3
      shot "workspace-${size}-${pct}.png"
      got=$(identify -format '%wx%h' "$SHOTS/workspace-${size}-${pct}.png" 2>/dev/null)
      echo "矩阵 ${size} @${pct}%：窗口 ${got}（期望 ${pw}x${ph}）"
    else
      echo "FAIL 矩阵 ${size}@${pct}% 未找到窗口"
    fi
    kill "$APP_PID" 2>/dev/null; wait "$APP_PID" 2>/dev/null
    rm -rf "$cfg" "$home"
  done
done
fi

# ================= 数据会话：1280x800 @100% =================
CFG="$(mktemp -d)"; HOME_DIR="$(mktemp -d)"
HOME="$HOME_DIR" STILLVAULT_CONFIG_DIR="$CFG" "$BIN" --smoke --hold-secs 240 \
  --window-size 1280x800 --ui-scale 1.0 >"$LOGS/app-data.log" 2>&1 &
APP_PID=$!
wait_window || { echo "FAIL 数据会话未启动"; exit 1; }
sleep 2.5
xdotool windowfocus --sync "$WID" 2>/dev/null
SMOKE_DIR=$(ls -dt /tmp/stillvault-smoke-* 2>/dev/null | head -1)
cp "$SMOKE_DIR/vault.svvault" /tmp/stillvault-shot-vault.svvault 2>/dev/null

shot "01-workspace-data.png"
# 财务库 Oracle → 账号详情显示服务名
click 100 429
shot "02-service-name-detail.png"
# 编辑账号弹窗（第 3 个操作图标）
click 898 277
shot "03-account-form-service-name.png"
xdotool key Escape; sleep 0.6
# 订单库 → 滚动到空环境分组
click 100 200
wheel 500 500 5
shot "04-empty-environment-group.png"
xdotool mousemove 500 500; for _ in 1 2 3 4 5; do xdotool click 4; sleep 0.1; done
sleep 0.5
# 右键菜单 → 复制地址（含 Toast）
printf 'SENTINEL' | xclip -selection clipboard 2>/dev/null
xdotool mousemove 600 277; sleep 0.3; xdotool click 3; sleep 1.0
shot "05-account-context-menu.png"
click 640 350
shot "06-toast-address-copied.png"
echo "地址复制剪贴板：[$(xclip -o -selection clipboard 2>/dev/null)]"
# 新建系统弹窗
xdotool windowfocus --sync "$WID" 2>/dev/null
xdotool key ctrl+n; sleep 1
shot "07-dialog-new-system.png"
xdotool key Escape; sleep 0.8
# 设置（安全与锁定 + 窗口与托盘）
click 1218 66
shot "08-settings-lock.png"
wheel 600 500 5
shot "09-settings-window-tray.png"
click 28 68
# 备份 / 导入 / 关于
click 1182 66; shot "10-backup.png"; click 28 68
click 1146 66; shot "11-import.png"; click 28 68
click 1254 66; shot "12-about.png"; click 28 68
# 账号切换环境（1.0.4 追加）：编辑入口 → 下拉 → 保存后分组与详情同步
click 898 277
sleep 0.6
shot "19-account-env-selector.png"
click 488 180
sleep 0.5
shot "20-account-env-dropdown.png"
click 456 262
sleep 0.4
click 900 690
sleep 1.2
shot "21-account-env-switched.png"
# 锁定遮罩
xdotool windowfocus --sync "$WID" 2>/dev/null
xdotool key ctrl+l; sleep 1.2
shot "13-lock-mask.png"
kill "$APP_PID" 2>/dev/null; wait "$APP_PID" 2>/dev/null
rm -rf "$CFG" "$HOME_DIR"

# ================= 初始化向导 / 解锁 / 异常恢复 =================
run_single() { # name, timeout, args...
  local name="$1"; shift
  local cfg; cfg="$(mktemp -d)"; local home; home="$(mktemp -d)"
  HOME="$home" STILLVAULT_CONFIG_DIR="$cfg" "$BIN" --window-size 1280x800 --ui-scale 1.0 "$@" \
    >"$LOGS/app-${name}.log" 2>&1 &
  APP_PID=$!
  if wait_window; then
    sleep 2.2
    shot "${name}.png"
  else
    echo "FAIL ${name} 未找到窗口"
  fi
  kill "$APP_PID" 2>/dev/null; wait "$APP_PID" 2>/dev/null
  rm -rf "$cfg" "$home"
}
run_single "14-init-wizard"
run_single "15-unlock" --vault /tmp/stillvault-shot-vault.svvault
head -c 120 /tmp/stillvault-shot-vault.svvault > /tmp/stillvault-shot-bad.svvault
run_single "16-recovery" --vault /tmp/stillvault-shot-bad.svvault

# ================= 应用图标（带窗口管理器，便于看到标题栏图标） =================
if command -v openbox >/dev/null 2>&1; then
  openbox >"$LOGS/openbox.log" 2>&1 &
  OB_PID=$!
  sleep 1
  CFG="$(mktemp -d)"; HOME_DIR="$(mktemp -d)"
  HOME="$HOME_DIR" STILLVAULT_CONFIG_DIR="$CFG" "$BIN" --smoke --hold-secs 40 \
    --window-size 1280x800 --ui-scale 1.0 >"$LOGS/app-icon.log" 2>&1 &
  APP_PID=$!
  if wait_window; then
    sleep 2.5
    eval "$(xdotool getwindowgeometry --shell "$WID")"
    # 标题栏在客户区上方约 20px，向左多截一点覆盖窗口图标与标题
    import -window root "$SHOTS/_root.png" 2>/dev/null
    convert "$SHOTS/_root.png" -crop "420x48+$((X > 10 ? X - 10 : 0))+$((Y > 28 ? Y - 28 : 0))" \
      +repage "$SHOTS/17-app-icon-titlebar.png" 2>/dev/null
    rm -f "$SHOTS/_root.png"
  fi
  kill "$APP_PID" 2>/dev/null; wait "$APP_PID" 2>/dev/null
  rm -rf "$CFG" "$HOME_DIR"
  kill "$OB_PID" 2>/dev/null
fi
cp "$ROOT/assets/icon-preview.png" "$SHOTS/18-app-icon-sizes.png" 2>/dev/null

stop_xvfb
echo "== 截图清单 =="
ls -1 "$SHOTS"

# 尺寸核对：9 张矩阵图逐一比对期望物理像素，结果写入 regression/gui-shots.log（D-01）
echo "== 尺寸核对 =="
"$ROOT/scripts/verify-shot-sizes.sh" "$SHOTS" "$EVID/regression/gui-shots.log"
