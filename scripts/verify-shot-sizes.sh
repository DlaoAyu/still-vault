#!/usr/bin/env bash
# 核对 gui-shots 截图尺寸：9 张矩阵图（3 尺寸 × 3 缩放）逐一比对期望物理像素，
# 并输出全部截图的真实尺寸清单。结果追加写入 regression/gui-shots.log。
#
# 矩阵图期望值：物理像素 = 逻辑尺寸 × 缩放（脚本以 WINIT_X11_SCALE_FACTOR=1 启动）。
# 用法：./scripts/verify-shot-sizes.sh [截图目录] [日志路径]
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SHOTS="${1:-$ROOT/test-evidence/retest-1.0.4/screenshots}"
LOG="${2:-$ROOT/test-evidence/retest-1.0.4/regression/gui-shots.log}"
mkdir -p "$(dirname "$LOG")"
: >"$LOG"

exec > >(tee -a "$LOG") 2>&1

command -v identify >/dev/null 2>&1 || { echo "FAIL 缺少 ImageMagick identify"; exit 2; }

echo "== 矩阵截图尺寸核对（identify） =="
echo "逻辑窗口   缩放   期望物理尺寸   实际尺寸       结果"
fails=0
for size in 960x640 1280x800 1440x900; do
  w="${size%x*}"; h="${size#*x}"
  for scale in 1.0 1.5 2.0; do
    pct=$(awk -v s="$scale" 'BEGIN{printf "%d", s*100}')
    pw=$(awk -v w="$w" -v s="$scale" 'BEGIN{printf "%d", w*s}')
    ph=$(awk -v h="$h" -v s="$scale" 'BEGIN{printf "%d", h*s}')
    file="$SHOTS/workspace-${size}-${pct}.png"
    if [ ! -f "$file" ]; then
      echo "$size   ${pct}%   ${pw}x${ph}   -    FAIL(缺文件)"
      fails=$((fails + 1))
      continue
    fi
    got=$(identify -format '%wx%h' "$file" 2>/dev/null)
    if [ "$got" = "${pw}x${ph}" ]; then
      printf '%-11s %-6s %-14s %-14s PASS\n' "$size" "${pct}%" "${pw}x${ph}" "$got"
    else
      printf '%-11s %-6s %-14s %-14s FAIL\n' "$size" "${pct}%" "${pw}x${ph}" "$got"
      fails=$((fails + 1))
    fi
  done
done
echo "矩阵结果：$((9 - fails)) / 9 PASS"

echo
echo "== 全部截图尺寸（identify） =="
count=0
for f in "$SHOTS"/*.png; do
  [ -f "$f" ] || continue
  printf '%-36s %s\n' "$(basename "$f")" "$(identify -format '%wx%h' "$f" 2>/dev/null)"
  count=$((count + 1))
done
echo "截图合计：${count} 张"

if [ "$fails" -gt 0 ]; then
  echo "结论：FAIL（${fails} 张矩阵图尺寸与期望不符）"
  exit 1
fi
echo "结论：PASS（矩阵 9/9 与期望一致）"
exit 0
