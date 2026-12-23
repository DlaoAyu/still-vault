#!/usr/bin/env bash
# GUI 自动化驱动辅助函数（Xvfb :77 + openbox + xdotool + scrot）
# 坐标以 1024x640 的截图基准给出，脚本自动换算到 1280x800 客户区并加上窗口偏移。
export DISPLAY=:77
SHOT_DIR=/home/trae/vault-project/test-evidence/screenshots
WIN=$(xdotool search --name "静匣 StillVault" 2>/dev/null | head -1)
WIN=${WIN:-0x400003}
OX=${OX:-0}
OY=${OY:-0}
SCALE=1.25

focus() { xdotool windowactivate --sync "$WIN" 2>/dev/null || xdotool windowfocus "$WIN" 2>/dev/null; }
C() { echo $(( OX + $(python3 -c "print(int($1*$SCALE))") )) $(( OY + $(python3 -c "print(int($2*$SCALE))") )); }
click() {
  read -r px py <<< "$(C "$1" "$2")"
  xdotool mousemove "$px" "$py"
  sleep 0.15
  xdotool mousedown 1
  sleep 0.18
  xdotool mouseup 1
  sleep 0.45
}
rclick() {
  read -r px py <<< "$(C "$1" "$2")"
  xdotool mousemove "$px" "$py"
  sleep 0.15
  xdotool mousedown 3
  sleep 0.18
  xdotool mouseup 3
  sleep 0.45
}
type_text() { xdotool type --delay 30 --clearmodifiers -- "$1"; sleep 0.4; }
key() { xdotool key --clearmodifiers "$1"; sleep 0.5; }
shot() { scrot "$SHOT_DIR/$1"; echo "shot $1"; }
