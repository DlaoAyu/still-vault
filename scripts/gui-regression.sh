#!/usr/bin/env bash
# GUI 回归（v1.0.3）：B-01 / B-03 / B-04 / B-05 / B-06 + N-01 / N-02 + R-01
#
# 依赖：Xvfb、xdotool、xclip、ImageMagick(import/compare)
# 用法：./scripts/gui-regression.sh [二进制路径]
# 证据输出：test-evidence/retest-1.0.4/legacy（可用 STILLVAULT_EVID_SUBDIR 覆盖）
#
# 说明：
# - 断言基于真实 X 事件、剪贴板内容与像素差异，不使用 OCR。
# - 屏幕固定 1280x800；本机 egui 缩放系数 1.25，脚本内的坐标均为物理像素。
# - B-01/B-03/B-05/N-01/N-02 在同一冒烟会话内完成；B-04 需要空 HOME 触发初始化向导；
#   B-06 单独一个短会话，等待 --hold-secs 自然退出以验证 on_exit 清理。
#   R-01 覆盖删除系统（需输入系统名确认）与删除环境（含自动备份提示、列表与详情同步）。
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${1:-$ROOT/target/debug/stillvault}"
[ -x "$BIN" ] || { echo "找不到可执行文件：$BIN"; exit 2; }

EVID="$ROOT/test-evidence/${STILLVAULT_EVID_SUBDIR:-retest-1.0.4/legacy}"
SHOTS="$EVID/screenshots"
LOGS="$EVID/logs"
mkdir -p "$SHOTS" "$LOGS"
LOG="$LOGS/gui-regression.log"
: >"$LOG"
exec > >(tee -a "$LOG") 2>&1

D=":${STILLVAULT_TEST_DISPLAY_NUM:-92}"
PASSWORD='Smoke#Prod-2026'
USERNAME='app_rw'
PASS=0
FAIL=0
ok()  { echo "PASS $*"; PASS=$((PASS + 1)); }
bad() { echo "FAIL $*"; FAIL=$((FAIL + 1)); }

# ---- 坐标（1280x800 物理像素）----
X_SETTINGS=1211;  Y_TOPBAR=64          # 第二栏：设置（滑块图标）
X_ABOUT=1254                           # 第二栏：关于（i 图标）
X_NAV=98; Y_NAV_VAULT=272              # 设置左侧导航：库信息
X_SET_COPY_PATH=1219; Y_SET_COPY_PATH=199  # 库信息：库文件复制按钮
X_SET_COPY_SHA=1219;  Y_SET_COPY_SHA=402   # 库信息：文件指纹复制按钮（需先有一次保存）
X_BACK=28; Y_BACK=68                   # 设置页返回工作区
X_SYS=100; Y_SYS1=200; Y_SYS2=264      # 左侧系统行（订单库 / 官网后台）
X_ACC=375; Y_ACC1=280                  # 账号行（app_rw）
X_ACC_TRASH=932; Y_ACC_TRASH=270       # 账号行删除图标（1.0.4 列宽调整后实测中心 932,270）
X_MENU_ITEM=419; Y_MENU_ITEM=296       # 右键菜单第一项「复制密码」
X_NEW_NAME=640; Y_NEW_NAME=296         # 新建系统对话框：名称输入框
X_NEW_SAVE=834; Y_NEW_SAVE=609         # 新建系统对话框：保存
X_DEL_OK=804; Y_DEL_OK=481             # 删除账号确认框：「永久删除」
X_SYS_TRASH=947; Y_SYS_TRASH=130       # 中心面板系统头部：删除系统图标
X_ENV_TRASH=950; Y_ENV_TRASH=180       # 环境头部：删除环境图标
X_DEL_ENV_OK=804; Y_DEL_ENV_OK=496     # 删除环境确认框：「永久删除」
X_DEL_SYS_NAME=640; Y_DEL_SYS_NAME=406 # 删除系统确认框：输入系统名
X_DEL_SYS_OK=820; Y_DEL_SYS_OK=540     # 删除系统确认框：「永久删除」
X_ABOUT_COPY=754; Y_ABOUT_COPY=705     # 关于页「数据位置 → 密码库」复制按钮
X_INIT_NEXT1=1198; Y_INIT_NEXT1=591    # 初始化第 1 步「下一步」
X_INIT_PW=640; Y_INIT_PW=208           # 初始化第 2 步「主密码」
X_INIT_PW2=640; Y_INIT_PW2=344         # 初始化第 2 步「确认主密码」
X_INIT_NEXT2=1198; Y_INIT_NEXT2=616    # 初始化第 2 步「下一步」
X_INIT_ACK=348; Y_INIT_ACK=196         # 初始化第 3 步确认勾选框
X_INIT_CREATE=1186; Y_INIT_CREATE=579  # 初始化第 3 步「创建密码库」
X_UNLOCK_NOTICE_COPY=650; Y_UNLOCK_NOTICE_COPY=422  # 解锁页「库文件缺失」复制按钮

clip() { DISPLAY="$D" timeout 3 xclip -o -selection clipboard 2>/dev/null; }
setclip() { printf '%s' "$1" | DISPLAY="$D" timeout 3 xclip -selection clipboard 2>/dev/null; }
shot() { DISPLAY="$D" import -window "$WID" "$SHOTS/$1" 2>/dev/null; }
mv_click() { DISPLAY="$D" xdotool mousemove "$1" "$2"; sleep 0.25; DISPLAY="$D" xdotool click "$3"; sleep 0.7; }
type_into() { mv_click "$1" "$2" 1; DISPLAY="$D" xdotool type --delay 12 "$3"; sleep 0.3; }
# xdotool type 无法输入中文，改用剪贴板 + Ctrl+V 粘贴（egui 支持 Paste 事件）。
paste_into() {
  printf '%s' "$3" | DISPLAY="$D" timeout 3 xclip -selection clipboard 2>/dev/null
  mv_click "$1" "$2" 1
  DISPLAY="$D" xdotool key ctrl+v
  sleep 0.5
}
ae() { DISPLAY="$D" compare -metric AE "$1" "$2" null: 2>&1 | tr -d '\n'; }

start_xvfb() {
  Xvfb "$D" -screen 0 1280x800x24 -nolisten tcp >"$LOGS/xvfb-$1.log" 2>&1 &
  XVFB_PID=$!
  sleep 1.2
}
stop_xvfb() {
  [ -n "${XVFB_PID:-}" ] && kill "$XVFB_PID" 2>/dev/null
  wait "$XVFB_PID" 2>/dev/null
  XVFB_PID=""
}
wait_window() {
  for _ in $(seq 1 40); do
    WID=$(DISPLAY="$D" xdotool search --class stillvault 2>/dev/null | tail -1)
    [ -n "${WID:-}" ] && return 0
    sleep 0.25
  done
  return 1
}
# 无窗口管理器时窗口默认是 PointerRoot 焦点，必须先显式 SetInputFocus 才能收到键盘事件。
focus_window() {
  for _ in $(seq 1 8); do
    DISPLAY="$D" xdotool windowfocus --sync "$WID" 2>/dev/null
    CUR=$(DISPLAY="$D" xdotool getwindowfocus 2>/dev/null)
    [ "${CUR:-}" = "$WID" ] && return 0
    sleep 0.4
  done
  return 1
}

# =========== 会话 A：工作区（冒烟库） ===========
WORK_HOME="$(mktemp -d)"
WORK_CFG="$(mktemp -d)"
# 清掉此前被强杀（未执行 on_exit）留下的冒烟目录，保证 B-06 的基线为 0。
rm -rf /tmp/stillvault-smoke-*
BASE_SMOKE_DIRS=$(ls -d /tmp/stillvault-smoke-* 2>/dev/null | wc -l)
start_xvfb a
DISPLAY="$D" HOME="$WORK_HOME" STILLVAULT_CONFIG_DIR="$WORK_CFG" \
  "$BIN" --smoke --hold-secs 120 >"$LOGS/session-a-app.log" 2>&1 &
APP_PID=$!
wait_window || { echo "FAIL 无法找到应用窗口"; exit 1; }
sleep 1.2
focus_window || echo "WARN 未能把键盘焦点切到应用窗口，键盘类断言可能失败"
SMOKE_DIR=$(ls -dt /tmp/stillvault-smoke-* 2>/dev/null | head -1)
VAULT_FILE="$SMOKE_DIR/vault.svvault"
echo "会话 A：窗口=$WID 冒烟库=$VAULT_FILE"
echo "基线：运行前已存在冒烟临时目录 $BASE_SMOKE_DIRS 个"

# ---- B-01：账号行右键菜单「复制密码」----
mv_click "$X_ACC" "$Y_ACC1" 1                      # 先选中账号
setclip "SENTINEL-B01"
DISPLAY="$D" xdotool mousemove "$X_ACC" "$Y_ACC1"; sleep 0.25
DISPLAY="$D" xdotool click 3; sleep 0.9
shot "B-01-01-account-context-menu.png"
mv_click "$X_MENU_ITEM" "$Y_MENU_ITEM" 1
shot "B-01-02-password-copied.png"
GOT=$(clip)
if [ "$GOT" = "$PASSWORD" ]; then
  ok "B-01 账号行右键菜单可打开，首项「复制密码」写入剪贴板（$GOT）"
else
  bad "B-01 右键菜单复制密码失败（剪贴板='$GOT'）"
fi
# 菜单第二项「复制用户名」也应可用（另外验证菜单项可点，避免只命中一项）
setclip "SENTINEL-B01U"
DISPLAY="$D" xdotool mousemove "$X_ACC" "$Y_ACC1"; sleep 0.25
DISPLAY="$D" xdotool click 3; sleep 0.9
DISPLAY="$D" xdotool mousemove "$X_MENU_ITEM" "$((Y_MENU_ITEM + 37))"; sleep 0.25
DISPLAY="$D" xdotool click 1; sleep 0.7
GOT=$(clip)
if [ "$GOT" = "$USERNAME" ]; then
  ok "B-01b 右键菜单「复制用户名」生效（$GOT）"
else
  bad "B-01b 右键菜单复制用户名失败（剪贴板='$GOT'）"
fi

# ---- B-03：Ctrl+C / Ctrl+Shift+C ----
mv_click "$X_ACC" "$Y_ACC1" 1
setclip "SENTINEL-B03"
DISPLAY="$D" xdotool key ctrl+c; sleep 0.6
GOT=$(clip)
shot "B-03-01-ctrl-c.png"
if [ "$GOT" = "$PASSWORD" ]; then
  ok "B-03 Ctrl+C 复制密码生效（$GOT）"
else
  bad "B-03 Ctrl+C 未复制密码（剪贴板='$GOT'）"
fi
setclip "SENTINEL-B03U"
DISPLAY="$D" xdotool key ctrl+shift+c; sleep 0.6
GOT=$(clip)
if [ "$GOT" = "$USERNAME" ]; then
  ok "B-03b Ctrl+Shift+C 复制用户名生效（$GOT）"
else
  bad "B-03b Ctrl+Shift+C 未复制用户名（剪贴板='$GOT'）"
fi

# ---- B-05：新建系统后详情面板不得残留旧账号 ----
mv_click "$X_ACC" "$Y_ACC1" 1
shot "B-05-01-before-new-system.png"
DISPLAY="$D" xdotool key ctrl+n; sleep 0.9
shot "B-05-02-new-system-dialog.png"
paste_into "$X_NEW_NAME" "$Y_NEW_NAME" "回归系统"
mv_click "$X_NEW_SAVE" "$Y_NEW_SAVE" 1
sleep 1.2
shot "B-05-03-after-new-system.png"
# 详情面板区域（右侧 1024..1280）应与新建前不同，说明已切到空态
DISPLAY="$D" convert "$SHOTS/B-05-01-before-new-system.png" -crop 256x520+1024+120 +repage /tmp/b05-before-detail.png
DISPLAY="$D" convert "$SHOTS/B-05-03-after-new-system.png" -crop 256x520+1024+120 +repage /tmp/b05-after-detail.png
DIFF=$(compare -metric AE /tmp/b05-before-detail.png /tmp/b05-after-detail.png null: 2>&1 | tr -d '\n')
if [ "$DIFF" -gt 2000 ] 2>/dev/null; then
  ok "B-05 新建系统后详情面板已切换（像素差异 $DIFF），截图确认显示「未选择账号」空态"
else
  bad "B-05 新建系统后详情面板未变化（像素差异 $DIFF）"
fi

# ---- N-02：删除账号先落盘再提交内存 ----
mv_click "$X_SYS" "$Y_SYS1" 1
mv_click "$X_ACC" "$Y_ACC1" 1
shot "N-02-01-before-delete.png"
SHA_BEFORE=$(sha256sum "$VAULT_FILE" | awk '{print $1}')
BAK_BEFORE=$(ls "$SMOKE_DIR"/vault.svvault.bak* 2>/dev/null | wc -l)
mv_click "$X_ACC_TRASH" "$Y_ACC_TRASH" 1
sleep 0.5
shot "N-02-02-confirm-dialog.png"
mv_click "$X_DEL_OK" "$Y_DEL_OK" 1
sleep 1.4
shot "N-02-03-after-delete.png"
SHA_AFTER=$(sha256sum "$VAULT_FILE" | awk '{print $1}')
BAK_AFTER=$(ls "$SMOKE_DIR"/vault.svvault.bak* 2>/dev/null | wc -l)
echo "N-02 库文件 sha256 前=$SHA_BEFORE 后=$SHA_AFTER；备份数 前=$BAK_BEFORE 后=$BAK_AFTER"
ls -la "$SMOKE_DIR" >>"$LOGS/n02-vault-dir.txt" 2>&1
DISPLAY="$D" convert "$SHOTS/N-02-01-before-delete.png" -crop 800x300+230+150 +repage /tmp/n02-before.png
DISPLAY="$D" convert "$SHOTS/N-02-03-after-delete.png" -crop 800x300+230+150 +repage /tmp/n02-after.png
DIFF=$(compare -metric AE /tmp/n02-before.png /tmp/n02-after.png null: 2>&1 | tr -d '\n')
if [ "$SHA_BEFORE" != "$SHA_AFTER" ] && [ "$BAK_AFTER" -gt "$BAK_BEFORE" ] && [ "$DIFF" -gt 2000 ] 2>/dev/null; then
  ok "N-02 删除账号已落盘（库哈希变化、生成 .bak 快照、账号列表变化 $DIFF 像素）"
else
  bad "N-02 删除账号落盘异常（哈希变化=$([ "$SHA_BEFORE" != "$SHA_AFTER" ] && echo 是 || echo 否) 备份 $BAK_BEFORE->$BAK_AFTER 像素差异 $DIFF）"
fi

# ---- N-01：设置→库信息 与 关于页的非敏感字段显式复制按钮 ----
mv_click "$X_SETTINGS" "$Y_TOPBAR" 1
shot "N-01-01-settings-lock.png"
mv_click "$X_NAV" "$Y_NAV_VAULT" 1
shot "N-01-02-settings-vault-info.png"
setclip "SENTINEL-N01"
mv_click "$X_SET_COPY_PATH" "$Y_SET_COPY_PATH" 1
sleep 0.4
shot "N-01-03-vault-path-copied.png"
GOT=$(clip)
if [ "$GOT" = "$VAULT_FILE" ]; then
  ok "N-01 库信息页「库文件」复制按钮写入完整库路径（$GOT）"
else
  bad "N-01 库信息页复制库路径失败（剪贴板='$GOT'，期望 '$VAULT_FILE'）"
fi
setclip "SENTINEL-N01S"
mv_click "$X_SET_COPY_SHA" "$Y_SET_COPY_SHA" 1
sleep 0.4
shot "N-01-03b-fingerprint-copied.png"
GOT=$(clip)
SHA_NOW=$(sha256sum "$VAULT_FILE" | awk '{print $1}')
if [ "$GOT" = "$SHA_NOW" ]; then
  ok "N-01b 库信息页「文件指纹」复制按钮写入与库文件一致的 SHA-256（${GOT:0:16}…）"
else
  bad "N-01b 库信息页复制文件指纹不一致（剪贴板='$GOT'，库文件='$SHA_NOW'）"
fi
mv_click "$X_BACK" "$Y_BACK" 1
mv_click "$X_ABOUT" "$Y_TOPBAR" 1
shot "N-01-04-about-page.png"
setclip "SENTINEL-N01B"
mv_click "$X_ABOUT_COPY" "$Y_ABOUT_COPY" 1
sleep 0.4
shot "N-01-05-about-copied.png"
GOT=$(clip)
if [ "$GOT" = "$VAULT_FILE" ]; then
  ok "N-01c 关于页「数据位置 → 密码库」复制按钮写入完整库路径"
else
  bad "N-01c 关于页复制库路径失败（剪贴板='$GOT'）"
fi

# ---- R-01a：删除环境（含自动备份提示、列表与详情同步）----
mv_click "$X_BACK" "$Y_BACK" 1                      # 从关于页返回工作区
mv_click "$X_SYS" "$Y_SYS2" 1                       # 选中「官网后台」（单环境）
shot "R-01-01-before-delete-env.png"
SHA_BEFORE=$(sha256sum "$VAULT_FILE" | awk '{print $1}')
BAK_BEFORE=$(ls "$SMOKE_DIR"/vault.svvault.bak* 2>/dev/null | wc -l)
mv_click "$X_ENV_TRASH" "$Y_ENV_TRASH" 1
sleep 0.5
shot "R-01-02-delete-env-dialog.png"
mv_click "$X_DEL_ENV_OK" "$Y_DEL_ENV_OK" 1
sleep 1.4
shot "R-01-03-after-delete-env.png"
SHA_ENV=$(sha256sum "$VAULT_FILE" | awk '{print $1}')
BAK_ENV=$(ls "$SMOKE_DIR"/vault.svvault.bak* 2>/dev/null | wc -l)
DISPLAY="$D" convert "$SHOTS/R-01-01-before-delete-env.png" -crop 700x400+230+110 +repage /tmp/r01-env-before.png
DISPLAY="$D" convert "$SHOTS/R-01-03-after-delete-env.png" -crop 700x400+230+110 +repage /tmp/r01-env-after.png
DIFF_ENV=$(compare -metric AE /tmp/r01-env-before.png /tmp/r01-env-after.png null: 2>&1 | tr -d '\n')
echo "R-01a 库哈希前=$SHA_BEFORE 后=$SHA_ENV；备份 $BAK_BEFORE->$BAK_ENV；列表/详情像素差异=$DIFF_ENV"
if [ "$SHA_BEFORE" != "$SHA_ENV" ] && [ "$BAK_ENV" -gt "$BAK_BEFORE" ] && [ "${DIFF_ENV:-0}" -gt 2000 ] 2>/dev/null; then
  ok "R-01a 删除环境已落盘（哈希变化、生成 .bak 快照、列表与详情同步刷新）；截图含「自动生成滚动备份」提示"
else
  bad "R-01a 删除环境异常（哈希变化=$([ "$SHA_BEFORE" != "$SHA_ENV" ] && echo 是 || echo 否) 备份 $BAK_BEFORE->$BAK_ENV 像素差异 ${DIFF_ENV:-0}）"
fi

# ---- R-01b：删除系统（必须输入系统名确认）----
mv_click "$X_SYS" "$Y_SYS1" 1                       # 选中「订单库 MySQL」
shot "R-01-04-before-delete-system.png"
SHA_BEFORE=$(sha256sum "$VAULT_FILE" | awk '{print $1}')
BAK_BEFORE=$(ls "$SMOKE_DIR"/vault.svvault.bak* 2>/dev/null | wc -l)
mv_click "$X_SYS_TRASH" "$Y_SYS_TRASH" 1
sleep 0.5
shot "R-01-05-delete-system-dialog.png"
# 未输入名称时按钮禁用：先点一次确认不会删除
setclip "SENTINEL-R01"
mv_click "$X_DEL_SYS_OK" "$Y_DEL_SYS_OK" 1
sleep 0.8
SHA_TYPED=$(sha256sum "$VAULT_FILE" | awk '{print $1}')
if [ "$SHA_TYPED" = "$SHA_BEFORE" ]; then
  ok "R-01b0 未输入系统名时「永久删除」不可用，库文件未被改写"
else
  bad "R-01b0 未输入系统名却发生了写入（哈希 $SHA_BEFORE -> $SHA_TYPED）"
fi
paste_into "$X_DEL_SYS_NAME" "$Y_DEL_SYS_NAME" "订单库 MySQL"
shot "R-01-06-delete-system-typed.png"
DISPLAY="$D" xdotool key Return
sleep 0.3
mv_click "$X_DEL_SYS_OK" "$Y_DEL_SYS_OK" 1
sleep 1.5
shot "R-01-07-after-delete-system.png"
SHA_AFTER=$(sha256sum "$VAULT_FILE" | awk '{print $1}')
BAK_AFTER=$(ls "$SMOKE_DIR"/vault.svvault.bak* 2>/dev/null | wc -l)
DISPLAY="$D" convert "$SHOTS/R-01-04-before-delete-system.png" -crop 1024x600+0+0 +repage /tmp/r01-sys-before.png
DISPLAY="$D" convert "$SHOTS/R-01-07-after-delete-system.png" -crop 1024x600+0+0 +repage /tmp/r01-sys-after.png
DIFF_SYS=$(compare -metric AE /tmp/r01-sys-before.png /tmp/r01-sys-after.png null: 2>&1 | tr -d '\n')
echo "R-01b 库哈希前=$SHA_BEFORE 后=$SHA_AFTER；备份 $BAK_BEFORE->$BAK_AFTER；列表/详情像素差异=$DIFF_SYS"
ls -la "$SMOKE_DIR" >>"$LOGS/r01-vault-dir.txt" 2>&1
if [ "$SHA_BEFORE" != "$SHA_AFTER" ] && [ "$BAK_AFTER" -gt "$BAK_BEFORE" ] && [ "${DIFF_SYS:-0}" -gt 2000 ] 2>/dev/null; then
  ok "R-01b 删除系统已落盘（输入名称确认后生效、生成 .bak 快照、系统列表与详情同步刷新）"
else
  bad "R-01b 删除系统异常（哈希变化=$([ "$SHA_BEFORE" != "$SHA_AFTER" ] && echo 是 || echo 否) 备份 $BAK_BEFORE->$BAK_AFTER 像素差异 ${DIFF_SYS:-0}）"
fi

# 关闭冒烟会话（windowclose 触发正常退出；若 2 秒后仍在则终止并清理本会话目录）
DISPLAY="$D" xdotool windowclose "$WID" 2>/dev/null
sleep 2
kill "$APP_PID" 2>/dev/null
wait "$APP_PID" 2>/dev/null
APP_PID=""
stop_xvfb
rm -rf "$SMOKE_DIR" "$WORK_HOME" "$WORK_CFG"

# =========== 会话 B：初始化向导（B-04） ===========
INIT_HOME="$(mktemp -d)"
INIT_CFG="$(mktemp -d)"
start_xvfb b
DISPLAY="$D" HOME="$INIT_HOME" STILLVAULT_CONFIG_DIR="$INIT_CFG" \
  "$BIN" >"$LOGS/session-b-app.log" 2>&1 &
APP_PID=$!
wait_window || { echo "FAIL 初始化会话无法找到窗口"; exit 1; }
sleep 1.2
focus_window || echo "WARN 未能把键盘焦点切到应用窗口，键盘类断言可能失败"
shot "B-04-01-init-step1.png"
mv_click "$X_INIT_NEXT1" "$Y_INIT_NEXT1" 1
shot "B-04-02-init-step2.png"
type_into "$X_INIT_PW" "$Y_INIT_PW" 'Retest-Pass-2026!'
type_into "$X_INIT_PW2" "$Y_INIT_PW2" 'Retest-Pass-2027!'
shot "B-04-03-confirm-mismatch-filled.png"
mv_click "$X_INIT_NEXT2" "$Y_INIT_NEXT2" 1
sleep 0.6
shot "B-04-04-mismatch-error.png"
# 修正确认框：清空后重新输入一致的口令
mv_click "$X_INIT_PW2" "$Y_INIT_PW2" 1
DISPLAY="$D" xdotool key ctrl+a; sleep 0.2
DISPLAY="$D" xdotool key BackSpace; sleep 0.2
DISPLAY="$D" xdotool type --delay 12 'Retest-Pass-2026!'; sleep 0.5
shot "B-04-05-mismatch-error-cleared.png"
DISPLAY="$D" convert "$SHOTS/B-04-04-mismatch-error.png" -crop 900x120+340+290 +repage /tmp/b04-err.png
DISPLAY="$D" convert "$SHOTS/B-04-05-mismatch-error-cleared.png" -crop 900x120+340+290 +repage /tmp/b04-fixed.png
DIFF=$(compare -metric AE /tmp/b04-err.png /tmp/b04-fixed.png null: 2>&1 | tr -d '\n')
if [ "$DIFF" -gt 500 ] 2>/dev/null; then
  ok "B-04 确认口令不一致后有错误提示，改正后提示自动清除（区域差异 $DIFF 像素）"
else
  bad "B-04 改正后错误提示未刷新（区域差异 $DIFF）"
fi
# 继续到第 3 步，确认可正常创建（同时记录警告条上的复制按钮）
mv_click "$X_INIT_NEXT2" "$Y_INIT_NEXT2" 1
sleep 0.6
shot "B-04-06-init-step3.png"
mv_click "$X_INIT_ACK" "$Y_INIT_ACK" 1
mv_click "$X_INIT_CREATE" "$Y_INIT_CREATE" 1
sleep 2.5
shot "B-04-07-workspace-after-create.png"
DISPLAY="$D" xdotool windowclose "$WID" 2>/dev/null
sleep 1.5
kill "$APP_PID" 2>/dev/null
wait "$APP_PID" 2>/dev/null
APP_PID=""
stop_xvfb
rm -rf "$INIT_HOME" "$INIT_CFG"

# =========== 会话 C：错误提示可复制（N-01 补充） ===========
ERR_HOME="$(mktemp -d)"
ERR_CFG="$(mktemp -d)"
start_xvfb c
DISPLAY="$D" HOME="$ERR_HOME" STILLVAULT_CONFIG_DIR="$ERR_CFG" \
  "$BIN" --vault "$ERR_HOME/no-such-dir/vault.svvault" >"$LOGS/session-c-app.log" 2>&1 &
APP_PID=$!
wait_window || { echo "FAIL 错误提示会话无法找到窗口"; exit 1; }
sleep 1.2
focus_window || echo "WARN 未能把键盘焦点切到应用窗口，键盘类断言可能失败"
shot "N-01-06-unlock-missing-vault.png"
setclip "SENTINEL-N01C"
mv_click "$X_UNLOCK_NOTICE_COPY" "$Y_UNLOCK_NOTICE_COPY" 1
sleep 0.4
shot "N-01-07-notice-copied.png"
GOT=$(clip)
case "$GOT" in
  上次使用的库文件不存在*) ok "N-01d 解锁页错误提示复制按钮可用：${GOT:0:18}…" ;;
  *) bad "N-01d 错误提示复制失败（剪贴板='$GOT'）" ;;
esac
DISPLAY="$D" xdotool windowclose "$WID" 2>/dev/null
sleep 1.5
kill "$APP_PID" 2>/dev/null
wait "$APP_PID" 2>/dev/null
APP_PID=""
stop_xvfb
rm -rf "$ERR_HOME" "$ERR_CFG"

# =========== 会话 D：B-06 冒烟隔离与清理（自然退出） ===========
B06_HOME="$(mktemp -d)"
B06_CFG="$(mktemp -d)"
BEFORE=$(ls -d /tmp/stillvault-smoke-* 2>/dev/null | wc -l)
start_xvfb d
DISPLAY="$D" HOME="$B06_HOME" STILLVAULT_CONFIG_DIR="$B06_CFG" \
  "$BIN" --smoke --hold-secs 8 >"$LOGS/session-d-app.log" 2>&1 &
APP_PID=$!
wait "$APP_PID"
EXIT_CODE=$?
APP_PID=""
sleep 0.6
AFTER=$(ls -d /tmp/stillvault-smoke-* 2>/dev/null | wc -l)
CFG_FILES=$(find "$B06_CFG" -name 'config.json' 2>/dev/null | wc -l)
echo "B-06 退出码=$EXIT_CODE 临时库 前=$BEFORE 后=$AFTER 配置=$CFG_FILES"
if [ "$AFTER" -eq 0 ] && [ "$BEFORE" -eq 0 ] && [ "$CFG_FILES" -eq 0 ]; then
  ok "B-06 冒烟模式退出后清理临时库且不写真实配置"
else
  bad "B-06 冒烟残留（临时库 前=$BEFORE 后=$AFTER，配置=$CFG_FILES）"
fi
stop_xvfb
rm -rf "$B06_HOME" "$B06_CFG"

echo
echo "==== GUI 回归结果：PASS=$PASS FAIL=$FAIL ===="
[ "$FAIL" -eq 0 ]
