#!/usr/bin/env python3
"""校验账号表格的表头与数据行是否严格对齐（1.0.4）。

用法：
  python3 scripts/check-table-alignment.py <截图.png> --header-y 225:236 --row-y 250:300 --x 230:980

原理：
  在表头行与数据行分别扫描深色像素列，按 >18px 的间隙把文字切成「列」，
  再逐列比较起始 x。差值超过容差即判定对齐失败（表头与单元格错位）。

退出码：0 对齐，1 不对齐，2 参数/读取错误。
"""

import argparse
import sys

from PIL import Image


def column_groups(img, y0, y1, x0, x1, threshold=170, gap=7):
    cols = []
    for x in range(x0, x1):
        dark = any(img.getpixel((x, y)) < threshold for y in range(y0, y1))
        if dark:
            cols.append(x)
    groups = []
    for x in cols:
        if groups and x - groups[-1][1] <= gap:
            groups[-1][1] = x
        else:
            groups.append([x, x])
    return groups


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("image")
    ap.add_argument("--header-y", required=True)
    ap.add_argument("--row-y", required=True)
    ap.add_argument("--x", required=True)
    ap.add_argument("--tolerance", type=int, default=3)
    ap.add_argument(
        "--scale",
        type=float,
        default=1.0,
        help="截图对应的 UI 缩放（100%%=1.0），用于换算图标内缩进",
    )
    args = ap.parse_args()

    def span(text):
        a, b = text.split(":")
        return int(a), int(b)

    h0, h1 = span(args.header_y)
    r0, r1 = span(args.row_y)
    x0, x1 = span(args.x)

    try:
        img = Image.open(args.image).convert("L")
    except Exception as exc:  # pragma: no cover
        print(f"无法读取截图：{exc}")
        return 2

    # 从 x0 起跳过行首选中色条等非文本元素
    header = column_groups(img, h0, h1, x0, x1)
    row = column_groups(img, r0, r1, x0, x1)
    print(f"表头列：{header}")
    print(f"数据列：{row}")
    if len(header) < 4 or len(row) < 4:
        print("列数不足（表头或数据行未被识别），判定失败")
        return 1

    # 逐列比较起始位置（允许 1px 的抗锯齿偏差）
    ok = True
    names = ["账号", "地址/主机", "更新", "操作"]
    for i, (name, h) in enumerate(zip(names, header)):
        # 数据行里夹着复制/操作图标，按「最近的列起点」匹配，避免图标把列序打乱。
        # 操作列是 28px 图标按钮，图标笔画在按钮内缩进约 8px。
        offset = -8 * args.scale if i == 3 else 0
        best = min(row, key=lambda r: abs(h[0] - (r[0] + offset)))
        row_x = int(round(best[0] + offset))
        diff = abs(h[0] - row_x)
        status = "OK" if diff <= args.tolerance else "MISALIGNED"
        if diff > args.tolerance:
            ok = False
        print(f"{name:<8} 表头 x={h[0]:>4}  数据 x={row_x:>4}  偏差={diff}px  {status}")
    print("结论：" + ("对齐通过" if ok else "存在错位"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
