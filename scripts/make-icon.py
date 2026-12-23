#!/usr/bin/env python3
"""生成静匣 StillVault 应用图标（1.0.4）。

设计意象：深青绿圆角底 + 白色盾形 + 盾内锁孔，与现有 UI 品牌色（BRAND_700 #0C4A44）一致。
输出：
  assets/icon-1024.png   设计母版
  assets/icon-256.png    窗口图标（编译期 include_bytes!）
  assets/stillvault.ico  多尺寸图标 16/24/32/48/64/128/256（exe 资源、NSIS、快捷方式）

依赖：Pillow（pip install pillow）。用法：python3 scripts/make-icon.py
"""

import math
import os

from PIL import Image, ImageDraw

S = 1024  # 母版尺寸
BRAND_700 = (0x0C, 0x4A, 0x44, 255)
BRAND_500 = (0x16, 0x6A, 0x61, 255)
SHIELD = (0xF4, 0xFA, 0xF8, 255)
SHIELD_SHADE = (0xD6, 0xE7, 0xE3, 255)
ICO_SIZES = [16, 24, 32, 48, 64, 128, 256]


def quad(p0, p1, p2, steps=60):
    pts = []
    for i in range(steps + 1):
        t = i / steps
        x = (1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * p1[0] + t * t * p2[0]
        y = (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * p1[1] + t * t * p2[1]
        pts.append((x, y))
    return pts


def shield_points(cx, cy, w, h, r):
    """盾形轮廓：顶部圆角 + 两侧内收曲线 + 底部尖角（顺时针一次性闭合）。"""
    left, right = cx - w / 2, cx + w / 2
    top, bottom = cy - h / 2, cy + h / 2
    side_end_y = top + h * 0.46
    pts = [(left + r, top), (right - r, top)]
    # 右上圆角：从 12 点方向转到 3 点方向
    for i in range(13):
        a = -math.pi / 2 + (math.pi / 2) * (i / 12)
        pts.append((right - r + r * math.cos(a), top + r + r * math.sin(a)))
    # 右直边 → 底部尖角 → 左直边
    pts += quad((right, side_end_y), (right - w * 0.02, top + h * 0.80), (cx, bottom))
    pts += quad((cx, bottom), (left + w * 0.02, top + h * 0.80), (left, side_end_y))
    # 左上圆角：从 9 点方向转到 12 点方向
    for i in range(13):
        a = math.pi + (math.pi / 2) * (i / 12)
        pts.append((left + r + r * math.cos(a), top + r + r * math.sin(a)))
    return pts


def render_master():
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    # 底：圆角方块 + 轻微纵向渐变，避免纯色在浅色任务栏上显得发闷
    radius = int(S * 0.22)
    d.rounded_rectangle([0, 0, S - 1, S - 1], radius=radius, fill=BRAND_700)
    grad = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    gd = ImageDraw.Draw(grad)
    for y in range(S):
        t = y / S
        col = (
            int(BRAND_700[0] + (BRAND_500[0] - BRAND_700[0]) * t),
            int(BRAND_700[1] + (BRAND_500[1] - BRAND_700[1]) * t),
            int(BRAND_700[2] + (BRAND_500[2] - BRAND_700[2]) * t),
            255,
        )
        gd.line([(0, y), (S, y)], fill=col)
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, S - 1, S - 1], radius=radius, fill=255)
    img.paste(grad, (0, 0), mask)

    # 盾：白色主体 + 右侧淡阴影，保证 16px 下仍有轮廓
    sw, sh = S * 0.60, S * 0.70
    cx, cy = S / 2, S / 2 + S * 0.005
    d.polygon(shield_points(cx + S * 0.012, cy + S * 0.012, sw, sh, S * 0.055), fill=SHIELD_SHADE)
    d.polygon(shield_points(cx, cy, sw, sh, S * 0.055), fill=SHIELD)

    # 锁：锁梁（上半圆环）+ 锁体（圆角矩形）
    lock_cx = cx
    body_w, body_h = S * 0.20, S * 0.145
    body_cy = cy + S * 0.045
    d.rounded_rectangle(
        [lock_cx - body_w / 2, body_cy - body_h / 2, lock_cx + body_w / 2, body_cy + body_h / 2],
        radius=int(S * 0.035),
        fill=BRAND_700,
    )
    ring_r = S * 0.075
    ring_w = int(S * 0.036)
    ring_cy = body_cy - body_h / 2 - ring_r * 0.10
    d.arc(
        [lock_cx - ring_r, ring_cy - ring_r, lock_cx + ring_r, ring_cy + ring_r],
        start=180,
        end=360,
        fill=BRAND_700,
        width=ring_w,
    )
    # 锁梁两侧向下延伸接上锁体
    d.rectangle(
        [lock_cx - ring_r - ring_w / 2, ring_cy, lock_cx - ring_r + ring_w / 2, body_cy - body_h / 2 + 2],
        fill=BRAND_700,
    )
    d.rectangle(
        [lock_cx + ring_r - ring_w / 2, ring_cy, lock_cx + ring_r + ring_w / 2, body_cy - body_h / 2 + 2],
        fill=BRAND_700,
    )

    # 锁孔：底部小圆点（负空间）
    hole_r = S * 0.022
    hole_cy = body_cy + S * 0.004
    d.ellipse(
        [lock_cx - hole_r, hole_cy - hole_r, lock_cx + hole_r, hole_cy + hole_r],
        fill=SHIELD,
    )
    return img


def main():
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    assets = os.path.join(root, "assets")
    os.makedirs(assets, exist_ok=True)
    master = render_master()
    master.save(os.path.join(assets, "icon-1024.png"))
    master.resize((256, 256), Image.LANCZOS).save(os.path.join(assets, "icon-256.png"))
    master.save(
        os.path.join(assets, "stillvault.ico"),
        format="ICO",
        sizes=[(s, s) for s in ICO_SIZES],
    )
    # 供文档/截图核对的小图
    preview = Image.new("RGBA", (256 * len(ICO_SIZES), 256), (255, 255, 255, 255))
    for i, s in enumerate(ICO_SIZES):
        icon = master.resize((s, s), Image.LANCZOS)
        preview.alpha_composite(icon, (i * 256 + (256 - s) // 2, (256 - s) // 2))
    preview.save(os.path.join(assets, "icon-preview.png"))
    print("已生成：assets/icon-1024.png, icon-256.png, stillvault.ico, icon-preview.png")


if __name__ == "__main__":
    main()
