"""Generates Fery brand graphics and animated benchmark chart for README & GitHub.

    python docs/brand_assets.py

Outputs (next to this script):
  - docs/logo.png            (512x512 app icon)
  - docs/wordmark.png        (dark-theme README header)
  - docs/wordmark-light.png  (light-theme README header)
  - docs/social.png          (1280x640 GitHub Social Preview)
  - docs/speed.gif           (animated benchmark chart from docs/bench.ps1)
"""

import json
import os
from PIL import Image, ImageDraw, ImageFont

DIR = os.path.dirname(os.path.abspath(__file__))

BG_DARK = (11, 15, 23)
CARD_DARK = (21, 30, 46)
BORDER_DARK = (38, 49, 68)
FG_DARK = (240, 243, 246)
MUTED_DARK = (148, 163, 184)
ACCENT = (59, 130, 246)
ACCENT_LIGHT = (96, 165, 250)
CYAN = (56, 189, 248)
EMERALD = (52, 211, 153)

FG_LIGHT = (15, 23, 42)
MUTED_LIGHT = (71, 85, 105)

BENCH_JSON = os.path.join(DIR, "bench_results.json")


def load_font(candidates, size):
    search_dirs = (
        "C:/Windows/Fonts",
        "/usr/share/fonts/truetype/dejavu",
        "/System/Library/Fonts/Supplemental",
    )
    for name in candidates:
        for base in search_dirs:
            path = os.path.join(base, name)
            if os.path.exists(path):
                return ImageFont.truetype(path, size)
    return ImageFont.load_default()


def font_bold(size):
    return load_font(("segoeuib.ttf", "DejaVuSans-Bold.ttf", "arialbd.ttf"), size)


def font_semi(size):
    return load_font(("seguisb.ttf", "segoeuib.ttf", "DejaVuSans-Bold.ttf"), size)


def font_reg(size):
    return load_font(("segoeui.ttf", "DejaVuSans.ttf", "arial.ttf"), size)


def draw_icon(size=512):
    # Supersample 2x for crisp rounded edges and opposing transfer arrows.
    s = size * 2
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    pad = int(s * 0.06)
    rad = int(s * 0.19)
    for y in range(pad, s - pad):
        t = (y - pad) / max(1, (s - 2 * pad))
        r = int(29 + (15 - 29) * t)
        g = int(78 + (23 - 78) * t)
        b = int(216 + (42 - 216) * t)
        d.line((pad, y, s - pad, y), fill=(r, g, b, 255))

    mask = Image.new("L", (s, s), 0)
    ImageDraw.Draw(mask).rounded_rectangle((pad, pad, s - pad, s - pad), radius=rad, fill=255)
    bg = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    bg.paste(img, (0, 0), mask)
    ad = ImageDraw.Draw(bg)

    def sc(x, y):
        return (int(x * s / 256.0), int(y * s / 256.0))

    right_arrow = [
        sc(56, 94), sc(158, 94), sc(136, 72), sc(154, 54),
        sc(206, 106), sc(154, 158), sc(136, 140), sc(158, 118), sc(56, 118),
    ]
    left_arrow = [
        sc(200, 162), sc(98, 162), sc(120, 184), sc(102, 202),
        sc(50, 150), sc(102, 98), sc(120, 116), sc(98, 138), sc(200, 138),
    ]
    ad.polygon(right_arrow, fill=(56, 189, 248, 255))
    ad.polygon(left_arrow, fill=(226, 232, 240, 238))
    return bg.resize((size, size), Image.Resampling.LANCZOS)


def build_wordmark(path, icon, dark=True):
    w, h = 920, 210
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    icon_sz = 132
    ic = icon.resize((icon_sz, icon_sz), Image.Resampling.LANCZOS)

    title_font = font_bold(94)
    sub_font = font_semi(20)
    title_text = "Fery"
    sub_text = "PURE-RUST SFTP  ·  S3  ·  R2  ·  GCS  ·  AZURE  ·  WEBDAV"

    tw = d.textlength(title_text, font=title_font)
    sw = d.textlength(sub_text, font=sub_font)
    block_w = max(tw, sw)
    gap = 34
    start_x = int((w - (icon_sz + gap + block_w)) / 2)

    img.paste(ic, (start_x, int((h - icon_sz) / 2)), ic)
    tx = start_x + icon_sz + gap
    fg = FG_DARK if dark else FG_LIGHT
    sub_fg = MUTED_DARK if dark else MUTED_LIGHT

    d.text((tx, 26), title_text, font=title_font, fill=fg)
    d.text((tx + 2, 154), sub_text, font=sub_font, fill=sub_fg)
    img.save(path, optimize=True)


def build_social(path, icon, foot_metrics):
    w, h = 1280, 640
    img = Image.new("RGB", (w, h), BG_DARK)
    d = ImageDraw.Draw(img)

    d.rounded_rectangle((42, 42, w - 42, h - 42), radius=24, fill=CARD_DARK, outline=BORDER_DARK, width=2)
    ic = icon.resize((128, 128), Image.Resampling.LANCZOS)
    img.paste(ic, (96, 118), ic)

    d.text((254, 102), "Fery", font=font_bold(96), fill=FG_DARK)
    d.text((258, 232), "Zero-adware dual-pane file transfer studio & CLI in pure Rust.", font=font_reg(28), fill=MUTED_DARK)

    cards = [
        ("204 ms", "GPUI cold start (warm)", CYAN),
        ("98 MB", "Idle RAM on 100k x 2 rows", EMERALD),
        ("144 FPS", "Zero dropped frames", ACCENT_LIGHT),
        ("forbid", "Zero unsafe Rust code", EMERALD),
    ]
    cw = 256
    gap = 20
    sx = 96
    sy = 338
    for i, (val, label, col) in enumerate(cards):
        x = sx + i * (cw + gap)
        d.rounded_rectangle((x, sy, x + cw, sy + 148), radius=14, fill=BG_DARK, outline=BORDER_DARK, width=2)
        d.text((x + 22, sy + 28), val, font=font_bold(42), fill=col)
        d.text((x + 22, sy + 94), label, font=font_reg(18), fill=MUTED_DARK)

    d.text((96, 528), foot_metrics, font=font_reg(20), fill=MUTED_DARK)
    img.save(path, optimize=True)


def ease_out_cubic(t):
    return 1.0 - (1.0 - t) ** 3


def build_speed_gif(path, rows, foot):
    w, h = 920, 480
    max_val = max(v for _, v, _ in rows) * 1.15
    label_x = 42
    bar_x = 400
    bar_max_w = 400
    start_y = 98
    row_h = 44

    frames = []
    total_steps = 22
    for step in range(total_steps + 12):
        t = min(1.0, step / total_steps)
        eased = ease_out_cubic(t)
        img = Image.new("RGB", (w, h), BG_DARK)
        d = ImageDraw.Draw(img)

        d.rounded_rectangle((14, 14, w - 14, h - 14), radius=16, fill=CARD_DARK, outline=BORDER_DARK, width=2)
        d.text((label_x, 32), "Fery v0.3.0 — Real Windows x64 --release Benchmarks", font=font_bold(24), fill=FG_DARK)
        d.text((label_x, 66), "Lower is faster (median of 3 runs, full process spawn + disk I/O)", font=font_reg(15), fill=MUTED_DARK)

        for idx, (label, val, col) in enumerate(rows):
            y = start_y + idx * row_h
            d.text((label_x, y + 8), label, font=font_reg(16), fill=FG_DARK)
            d.rounded_rectangle((bar_x, y + 6, bar_x + bar_max_w, y + 30), radius=6, fill=BG_DARK)
            bw = max(6, int(bar_max_w * (val / max_val) * eased))
            d.rounded_rectangle((bar_x, y + 6, bar_x + bw, y + 30), radius=6, fill=col)
            d.text((bar_x + bar_max_w + 14, y + 7), f"{val * eased:.1f} ms", font=font_semi(16), fill=col)

        fy = h - 56
        for i, line in enumerate(foot):
            d.text((label_x, fy + i * 18), line, font=font_reg(13), fill=MUTED_DARK)

        frames.append(img.convert("P", palette=Image.Palette.ADAPTIVE, colors=128))

    durations = [45] * total_steps + [180] * 12
    frames[0].save(
        path,
        save_all=True,
        append_images=frames[1:],
        duration=durations,
        loop=0,
        optimize=True,
    )


def main():
    icon = draw_icon(512)
    icon.save(os.path.join(DIR, "logo.png"), optimize=True)
    build_wordmark(os.path.join(DIR, "wordmark.png"), icon, dark=True)
    build_wordmark(os.path.join(DIR, "wordmark-light.png"), icon, dark=False)

    if os.path.exists(BENCH_JSON):
        data = json.load(open(BENCH_JSON, encoding="utf-8"))
        rows = [(r["label"], float(r["median_ms"]), tuple(r["color"])) for r in data["rows"]]
        foot = data["foot"]
        social_foot = data["social_foot"]
    else:
        rows = [
            ("Import SSH config (dry-run)", 12.0, CYAN),
            ("Import AWS/R2 config (dry-run)", 12.5, CYAN),
            ("Import FileZilla XML (strip passwords)", 13.0, CYAN),
            ("List 50-file directory", 14.0, ACCENT_LIGHT),
            ("Sync diff 50 vs 10 files (BLAKE3)", 28.0, EMERALD),
            ("Copy 50x64 KiB parallel=8 (BLAKE3)", 110.0, ACCENT),
            ("Bench 200x64 KiB parallel=8 (BLAKE3)", 350.0, ACCENT),
        ]
        foot = [
            "Placeholder timings — run docs/bench.ps1 first to write docs/bench_results.json.",
            "Binary footprints filled automatically after scripts/build-windows.ps1.",
        ]
        social_foot = "github.com/TargetZero1/fery  ·  MIT License  ·  Windows / macOS / Linux"

    build_social(os.path.join(DIR, "social.png"), icon, social_foot)
    build_speed_gif(os.path.join(DIR, "speed.gif"), rows, foot)
    print("Generated logo.png, wordmark.png, wordmark-light.png, social.png, speed.gif")


if __name__ == "__main__":
    main()
