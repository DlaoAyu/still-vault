#!/usr/bin/env bash
# 1.0.5：Windows 托盘 / 单实例的真实冒烟（Wine + Xvfb + openbox）。
#
# 托盘点击不是用鼠标坐标瞎点，而是由 tools/win/tray_probe.c 编译出的小工具，
# 在托盘消息窗口上投递**与真实交互完全一致**的消息：
#   left      → WM_APP+1 lParam=WM_LBUTTONUP        （左键单击托盘）
#   double    → WM_APP+1 lParam=WM_LBUTTONDBLCLK    （双击托盘）
#   menu-show → WM_COMMAND wParam=1                 （菜单「显示主窗口」）
#   menu-quit → WM_COMMAND wParam=2                 （菜单「退出静匣」）
# 二次启动则直接再跑一次 exe，验证单实例信令。
#
# 依赖：wine、xvfb、xdotool、openbox、x86_64-w64-mingw32-gcc、ImageMagick
# 用法：./scripts/win-tray-smoke.sh [exe 路径]
# 退出码：0 全部通过；1 有失败；3 环境缺少 Wine 等依赖（跳过，需在 Windows 实机验证）。
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
EXE="${1:-$ROOT/target/x86_64-pc-windows-gnu/release/stillvault.exe}"
EVID="$ROOT/test-evidence/retest-1.0.5/wine"
SHOTS="$EVID/shots"
mkdir -p "$SHOTS"
LOG="$EVID/win-tray-smoke.log"
: >"$LOG"
exec > >(tee -a "$LOG") 2>&1

for tool in wine Xvfb xdotool openbox import; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "SKIP 缺少 $tool，Windows 托盘真机冒烟未执行（需在 Windows 实机验证）"
    exit 3
  fi
done
if ! command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
  echo "SKIP 缺少 x86_64-w64-mingw32-gcc，无法编译托盘探针"
  exit 3
fi
[ -x "$EXE" ] || { echo "找不到 $EXE"; exit 2; }

PASS=0; FAIL=0
ok() { PASS=$((PASS + 1)); echo "PASS $1"; }
bad() { FAIL=$((FAIL + 1)); echo "FAIL $1"; }
check() { if [ "$2" = "0" ]; then ok "$1"; else bad "$1"; fi; }

D=":98"
export DISPLAY="$D"
pkill -x Xvfb 2>/dev/null
sleep 1
Xvfb "$D" -screen 0 1920x1200x24 -nolisten tcp >"$EVID/xvfb.log" 2>&1 & XPID=$!
for _ in $(seq 1 40); do xdpyinfo >/dev/null 2>&1 && break; sleep 0.25; done
openbox >"$EVID/openbox.log" 2>&1 & OPID=$!
sleep 1

# Wine 前缀放在 /tmp（体积数百 MB，不进 evidence、不入库），重复运行可复用。
export WINEPREFIX="${STILLVAULT_WINEPREFIX:-/tmp/stillvault-wine-prefix}"
export WINEDEBUG=-all
export WINEDLLOVERRIDES="mscoree,mshtml="
APP=""
cleanup() {
  [ -n "$APP" ] && kill "$APP" 2>/dev/null
  wineserver -k >/dev/null 2>&1
  kill "$OPID" "$XPID" 2>/dev/null
}
trap cleanup EXIT

wineboot -u >"$EVID/wineboot.log" 2>&1
wine wineserver -w >/dev/null 2>&1

# Wine 前缀里没有中文字体，界面会显示成方块；拷一份 Noto CJK 当微软雅黑，截图才可读。
CJK_SRC=/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc
FONTDIR="$WINEPREFIX/drive_c/windows/Fonts"
if [ -f "$CJK_SRC" ] && [ -d "$FONTDIR" ] && [ ! -f "$FONTDIR/msyh.ttc" ]; then
  cp "$CJK_SRC" "$FONTDIR/msyh.ttc" && echo "已注入中文字体（msyh.ttc）"
fi

CFGDIR="$WINEPREFIX/drive_c/svcfg"
mkdir -p "$CFGDIR"
cat > "$CFGDIR/config.json" <<'JSON'
{"vault_path":null,"window":null,"lock_on_session_lock":true,"close_behavior":"minimize_to_tray","tray_hint_shown":true}
JSON
export STILLVAULT_CONFIG_DIR='C:\svcfg'

PROBE="$EVID/tray_probe.exe"
if ! x86_64-w64-mingw32-gcc -O2 -o "$PROBE" "$ROOT/tools/win/tray_probe.c" -luser32; then
  echo "FAIL 托盘探针编译失败"; exit 1
fi

wid() { xdotool search --name "StillVault" 2>/dev/null | tail -1; }
visible_count() { xdotool search --onlyvisible --name "StillVault" 2>/dev/null | wc -l | tr -d ' '; }
probe() { wine "$PROBE" "$1" 2>&1 | tr -d '\r'; }
# 截图统一加步骤名与时间戳：既便于人工定位，也避免不同步骤出现相同像素/相同 MD5
# （D-02：W-04~W-07 恢复后的界面外观本来就一致，日志断言才是主证据，截图仅作辅助）。
shot() {
  local name="$1" label="${2:-$1}"
  import -window root "$SHOTS/$name" 2>/dev/null
  if command -v convert >/dev/null 2>&1; then
    convert "$SHOTS/$name" -gravity north -pointsize 26 -fill '#b00020' \
      -undercolor '#ffffffc0' -annotate +0+8 "$label  $(date '+%H:%M:%S')" \
      "$SHOTS/$name" 2>/dev/null
  fi
}

# 关闭到托盘：用 WM_CLOSE（等价点关闭按钮 / Alt+F4）触发应用的关闭策略，
# 窗口应从可见列表消失、进程继续运行。
# 注意不能用 xdotool windowclose：openbox 重父化后它关的是窗口框架，应用收不到 WM_CLOSE。
hide_to_tray() {
  probe close >/dev/null 2>&1
  for _ in $(seq 1 24); do
    [ "$(visible_count)" = "0" ] && return 0
    sleep 0.25
  done
  return 1
}

# 窗口恢复：可见 + 处于前台（openbox 的 _NET_ACTIVE_WINDOW）。
assert_restored() {
  local label="$1" i act="" name=""
  for i in $(seq 1 24); do
    if [ "$(visible_count)" = "1" ]; then
      act=$(xdotool getactivewindow 2>/dev/null)
      name=$(xdotool getwindowname "$act" 2>/dev/null)
      if [ "$name" = "静匣 StillVault" ]; then
        ok "$label"
        return 0
      fi
    fi
    sleep 0.25
  done
  echo "  可见窗口=$(visible_count) 前台窗口=$act 名称=$name"
  bad "$label"
  return 1
}

echo "== 启动 Windows exe（Wine）"
wine "$EXE" >"$EVID/app.log" 2>&1 & APP=$!
WID=""
for _ in $(seq 1 180); do
  WID="$(wid)"
  [ -n "$WID" ] && [ "$(xdotool getwindowname "$WID" 2>/dev/null)" = "静匣 StillVault" ] && break
  sleep 0.5
done
[ -n "$WID" ]; check "W-01 主窗口出现（标题：$(xdotool getwindowname "$WID" 2>/dev/null)）" "$?"
sleep 2
probe find >"$EVID/probe-find.log" 2>&1
check "W-02 托盘消息窗口存在（Shell_NotifyIconW 注册成功）" "$?"
shot "W-01-started.png" "W-01 启动"

echo "== W-03 关闭到托盘"
hide_to_tray; check "W-03 关闭后窗口隐藏、进程继续（pid $APP 存活：$(kill -0 "$APP" 2>/dev/null && echo yes || echo no)）" "$?"
kill -0 "$APP" 2>/dev/null; check "W-03 隐藏后进程未退出" "$?"
shot "W-03-hidden.png" "W-03 已隐藏到托盘"

echo "== W-04 左键单击托盘"
probe left >"$EVID/probe-left.log" 2>&1
assert_restored "W-04 左键单击托盘 → 窗口可见且聚焦"
shot "W-04-after-left-click.png" "W-04 左键恢复"

echo "== W-05 双击托盘"
hide_to_tray; check "W-05 再次关闭到托盘（窗口隐藏）" "$?"
probe double >"$EVID/probe-double.log" 2>&1
assert_restored "W-05 双击托盘 → 窗口可见且聚焦"
shot "W-05-after-double-click.png" "W-05 双击恢复"

echo "== W-06 菜单「显示主窗口」"
hide_to_tray; check "W-06 再次关闭到托盘（窗口隐藏）" "$?"
probe menu-show >"$EVID/probe-menu-show.log" 2>&1
assert_restored "W-06 菜单显示主窗口 → 窗口可见且聚焦"
shot "W-06-after-menu-show.png" "W-06 菜单恢复"

echo "== W-07 隐藏状态下二次启动"
hide_to_tray; check "W-07 关闭到托盘（窗口隐藏）" "$?"
START_MS=$(date +%s%3N)
wine "$EXE" >"$EVID/second-instance.log" 2>&1
SECOND_RC=$?
END_MS=$(date +%s%3N)
ELAPSED=$((END_MS - START_MS))
echo "第二个进程退出码=$SECOND_RC 耗时=${ELAPSED}ms"
cat "$EVID/second-instance.log"
[ "$SECOND_RC" = "0" ]; check "W-07 二次启动进程正常退出（退出码 0）" "$?"
[ "$ELAPSED" -lt 15000 ]; check "W-07 二次启动进程快速退出（${ELAPSED}ms < 15000ms）" "$?"
assert_restored "W-07 二次启动 → 已有实例窗口可见且聚焦"
kill -0 "$APP" 2>/dev/null; check "W-07 原实例仍在运行（未产生第二个实例）" "$?"
shot "W-07-after-second-launch.png" "W-07 二次启动后"

echo "== W-08 菜单「退出静匣」"
hide_to_tray; check "W-08 关闭到托盘（窗口隐藏）" "$?"
QUIT_T0=$(date +%s%3N)
probe menu-quit >"$EVID/probe-menu-quit.log" 2>&1
EXITED=1
for _ in $(seq 1 60); do
  if ! kill -0 "$APP" 2>/dev/null; then EXITED=0; break; fi
  sleep 0.1
done
QUIT_MS=$(( $(date +%s%3N) - QUIT_T0 ))
echo "隐藏状态点「退出静匣」→ 进程退出耗时 ${QUIT_MS}ms"
[ "$EXITED" = "0" ]; check "W-08 菜单退出 → 进程退出（${QUIT_MS}ms）" "$?"
THUMB=1
for _ in $(seq 1 40); do
  if ! pgrep -f "stillvault.exe" >/dev/null 2>&1; then THUMB=0; break; fi
  sleep 0.25
done
[ "$THUMB" = "0" ]; check "W-08 退出后没有遗留 stillvault.exe 进程" "$?"

echo "== W-09 退出后可再次启动（实例锁已释放）"
wine "$EXE" >"$EVID/restart.log" 2>&1 & APP2=$!
for _ in $(seq 1 120); do
  [ -n "$(wid)" ] && break
  sleep 0.5
done
[ -n "$(wid)" ]; check "W-09 退出后再次启动成功（窗口 $(wid)）" "$?"
pgrep -f "stillvault.exe" >/dev/null; check "W-09 重启后进程存在" "$?"
shot "W-09-restarted.png" "W-09 退出后重启"

echo "== W-10 剪贴板到期自动清除（隐藏到托盘期间，R-05）"
# 独立冒烟库会话：--smoke 会建一个带演示账号的临时库，配置目录仍用 C:\svcfg，
# 因此关闭行为仍是「最小化到系统托盘」。TTL 用测试开关压到 2 秒。
pkill -f "stillvault.exe" 2>/dev/null
sleep 1
STILLVAULT_CLIPBOARD_TTL_SECS=2 wine "$EXE" --smoke --hold-secs 600 >"$EVID/app-smoke-clip.log" 2>&1 & APP=$!
for _ in $(seq 1 120); do [ -n "$(wid)" ] && break; sleep 0.5; done
[ -n "$(wid)" ]; check "W-10 冒烟库会话启动（窗口 $(wid)）" "$?"
sleep 3
# 冒烟库默认选中第一个账号（app_rw），Ctrl+C 复制密码，避免依赖像素坐标。
xdotool windowactivate --sync "$(wid)" 2>/dev/null
sleep 0.6
xdotool key ctrl+c
sleep 1
probe clip >"$EVID/probe-clip-1.log" 2>&1
FIRST="$(grep -o 'CLIP:.*' "$EVID/probe-clip-1.log" | head -1)"
echo "复制后剪贴板：$FIRST"
[ "$FIRST" = "CLIP:Smoke#Prod-2026" ]; check "W-10 Ctrl+C 复制密码写入剪贴板（$FIRST）" "$?"
shot "W-10-copied.png" "W-10 复制后"

hide_to_tray; check "W-10 关闭到托盘（窗口隐藏，UI 帧循环停止）" "$?"
sleep 4
probe clip >"$EVID/probe-clip-2.log" 2>&1
AFTER="$(grep -o 'CLIP.*' "$EVID/probe-clip-2.log" | head -1)"
echo "隐藏 4s（TTL=2s）后剪贴板：$AFTER"
[ "$AFTER" = "CLIP_EMPTY" ]; check "W-10 隐藏状态下到期已自动清空剪贴板（$AFTER）" "$?"
shot "W-10-after-ttl.png" "W-10 隐藏满 4s 后"

probe left >/dev/null 2>&1
sleep 2
probe clip >"$EVID/probe-clip-3.log" 2>&1
STILL="$(grep -o 'CLIP.*' "$EVID/probe-clip-3.log" | head -1)"
[ "$STILL" = "CLIP_EMPTY" ]; check "W-10 恢复窗口后剪贴板无残留（$STILL）" "$?"
shot "W-10-restored.png" "W-10 恢复后"

echo
echo "== win-tray-smoke: PASS=$PASS FAIL=$FAIL =="
[ "$FAIL" -eq 0 ]
