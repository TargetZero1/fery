"""Generates Fery brand graphics and animated benchmark chart for README & GitHub.

    python docs/brand_assets.py

Outputs:
  - docs/logo.png                 (512x512 app icon)
  - docs/wordmark.png             (dark-theme README header)
  - docs/wordmark-light.png       (light-theme README header)
  - docs/social.png               (1280x640 GitHub Social Preview)
  - docs/images/fery-banner.png   (1600x900 release / launch banner)
  - docs/speed.gif                (animated benchmark chart from docs/bench.ps1)
"""

import json
import os
from PIL import Image, ImageDraw, ImageFilter, ImageFont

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
EMERALD_BG = (16, 42, 39)

FG_LIGHT = (15, 23, 42)
MUTED_LIGHT = (71, 85, 105)

BENCH_JSON = os.path.join(DIR, "bench_results.json")
STUDIO_DARK = os.path.join(DIR, "images", "fery-studio-dark.png")
BANNER_OUT = os.path.join(DIR, "images", "fery-banner.png")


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
    ImageDraw.Draw(mask).rounded_rectangle(
        (pad, pad, s - pad, s - pad), radius=rad, fill=255
    )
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

    d.rounded_rectangle(
        (42, 42, w - 42, h - 42), radius=24, fill=CARD_DARK, outline=BORDER_DARK, width=2
    )
    ic = icon.resize((128, 128), Image.Resampling.LANCZOS)
    img.paste(ic, (96, 118), ic)

    d.text((254, 102), "Fery", font=font_bold(96), fill=FG_DARK)
    d.text(
        (258, 232),
        "Zero-adware dual-pane file transfer studio & CLI in pure Rust.",
        font=font_reg(28),
        fill=MUTED_DARK,
    )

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
        d.rounded_rectangle(
            (x, sy, x + cw, sy + 148),
            radius=14,
            fill=BG_DARK,
            outline=BORDER_DARK,
            width=2,
        )
        d.text((x + 22, sy + 28), val, font=font_bold(42), fill=col)
        d.text((x + 22, sy + 94), label, font=font_reg(18), fill=MUTED_DARK)

    d.text((96, 528), foot_metrics, font=font_reg(20), fill=MUTED_DARK)
    img.save(path, optimize=True)


def build_banner(path, icon, screenshot_path, version_label="v0.7.0", cli_mb=9.73):
    """Build a crisp 1600x900 release/launch banner pairing real UI with key metrics."""
    w, h = 1600, 900
    canvas = Image.new("RGBA", (w, h), BG_DARK + (255,))

    # Subtle background dot grid for depth without visual noise.
    grid = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gd = ImageDraw.Draw(grid)
    for gx in range(36, w, 36):
        for gy in range(36, h, 36):
            gd.ellipse((gx, gy, gx + 2, gy + 2), fill=(148, 163, 184, 18))
    canvas = Image.alpha_composite(canvas, grid)

    # Soft blue/cyan radial glow behind the desktop screenshot frame.
    glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gld = ImageDraw.Draw(glow)
    gld.ellipse((620, 70, 1580, 810), fill=(37, 99, 235, 58))
    gld.ellipse((860, 180, 1610, 840), fill=(56, 189, 248, 42))
    glow = glow.filter(ImageFilter.GaussianBlur(95))
    canvas = Image.alpha_composite(canvas, glow)

    # Subtle outer frame line.
    frame_layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    fd = ImageDraw.Draw(frame_layer)
    fd.rounded_rectangle(
        (20, 20, w - 20, h - 20),
        radius=22,
        outline=(48, 63, 90, 165),
        width=2,
    )
    canvas = Image.alpha_composite(canvas, frame_layer)

    d = ImageDraw.Draw(canvas)

    # Left column brand lockup.
    lx = 64
    ic = icon.resize((84, 84), Image.Resampling.LANCZOS)
    canvas.paste(ic, (lx, 128), ic)

    title_font = font_bold(76)
    title_text = "Fery"
    tx = lx + 104
    d.text((tx, 118), title_text, font=title_font, fill=FG_DARK)

    # Version / license pill next to Fery wordmark.
    tw = d.textlength(title_text, font=title_font)
    pill_font = font_semi(17)
    pill_text = f"{version_label}  ·  MIT"
    pw = int(d.textlength(pill_text, font=pill_font)) + 28
    px0 = int(tx + tw + 22)
    py0 = 152
    d.rounded_rectangle(
        (px0, py0, px0 + pw, py0 + 36),
        radius=18,
        fill=EMERALD_BG,
        outline=(52, 211, 153, 140),
        width=1,
    )
    d.text((px0 + 14, py0 + 6), pill_text, font=pill_font, fill=EMERALD)

    # Headline & subtitle.
    d.text(
        (lx, 250),
        "Fast file transfers.\nZero adware. Zero JVM.",
        font=font_bold(39),
        fill=FG_DARK,
        spacing=8,
    )
    d.text(
        (lx, 378),
        "Dual-pane desktop studio & CLI in pure safe Rust.\nSFTP · FTPS · S3 · R2 · B2 · MinIO · GCS · Azure · WebDAV",
        font=font_reg(19),
        fill=MUTED_DARK,
        spacing=10,
    )

    # Compact 2x2 metric cards.
    cards = [
        ("204 ms", "GPUI warm start", CYAN),
        ("98 MB", "Idle RAM · 200k rows", EMERALD),
        ("0 unsafe", "forbid(unsafe_code)", EMERALD),
        (f"{cli_mb:.2f} MB", "Single CLI + MCP", ACCENT_LIGHT),
    ]
    cw, ch, gap = 262, 102, 18
    sy = 486
    for i, (val, label, col) in enumerate(cards):
        col_i = i % 2
        row_i = i // 2
        cx0 = lx + col_i * (cw + gap)
        cy0 = sy + row_i * (ch + gap)
        d.rounded_rectangle(
            (cx0, cy0, cx0 + cw, cy0 + ch),
            radius=14,
            fill=CARD_DARK,
            outline=BORDER_DARK,
            width=2,
        )
        d.text((cx0 + 22, cy0 + 16), val, font=font_bold(34), fill=col)
        d.text((cx0 + 22, cy0 + 64), label, font=font_reg(17), fill=MUTED_DARK)

    # Bottom subtle repo link.
    d.text((lx, 754), "github.com/TargetZero1/fery", font=font_semi(19), fill=MUTED_DARK)

    # Right column: real desktop studio screenshot with rounded frame & shadow.
    os.makedirs(os.path.dirname(path), exist_ok=True)
    if os.path.exists(screenshot_path):
        shot = Image.open(screenshot_path).convert("RGBA")
        target_w = 880
        target_h = int(round(shot.height * (target_w / shot.width)))
        shot = shot.resize((target_w, target_h), Image.Resampling.LANCZOS)

        rx = 660
        ry = int((h - target_h) / 2)
        rad = 14

        # Layered drop shadow.
        shadow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        sd = ImageDraw.Draw(shadow)
        sd.rounded_rectangle(
            (rx + 4, ry + 18, rx + target_w + 4, ry + target_h + 18),
            radius=rad + 2,
            fill=(0, 0, 0, 170),
        )
        shadow = shadow.filter(ImageFilter.GaussianBlur(28))
        canvas = Image.alpha_composite(canvas, shadow)

        # Rounded screenshot paste.
        mask = Image.new("L", (target_w, target_h), 0)
        ImageDraw.Draw(mask).rounded_rectangle(
            (0, 0, target_w - 1, target_h - 1), radius=rad, fill=255
        )
        canvas.paste(shot, (rx, ry), mask)

        # Crisp border and subtle cyan top edge highlight.
        overlay = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        od = ImageDraw.Draw(overlay)
        od.rounded_rectangle(
            (rx, ry, rx + target_w, ry + target_h),
            radius=rad,
            outline=(44, 62, 94, 255),
            width=2,
        )
        od.line(
            (rx + 26, ry + 1, rx + target_w - 26, ry + 1),
            fill=(56, 189, 248, 120),
            width=2,
        )
        canvas = Image.alpha_composite(canvas, overlay)

    canvas.convert("RGB").save(path, optimize=True)


def ease_out_cubic(t):
    return 1.0 - (1.0 - t) ** 3


def build_speed_gif(path, rows, foot, version_label="v0.7.0"):
    w, h = 920, 480
    max_val = max(v for _, v, _ in rows) * 1.15
    label_x = 42
    bar_x = 420
    bar_max_w = 380
    start_y = 98
    row_h = 44

    frames = []
    total_steps = 22
    for step in range(total_steps + 12):
        t = min(1.0, step / total_steps)
        eased = ease_out_cubic(t)
        img = Image.new("RGB", (w, h), BG_DARK)
        d = ImageDraw.Draw(img)

        d.rounded_rectangle(
            (14, 14, w - 14, h - 14),
            radius=16,
            fill=CARD_DARK,
            outline=BORDER_DARK,
            width=2,
        )
        d.text(
            (label_x, 32),
            f"Fery {version_label} - Real Windows x64 --release Benchmarks",
            font=font_bold(24),
            fill=FG_DARK,
        )
        d.text(
            (label_x, 66),
            "Lower is faster (median of 3 runs, full process spawn + disk I/O)",
            font=font_reg(15),
            fill=MUTED_DARK,
        )

        for idx, (label, val, col) in enumerate(rows):
            y = start_y + idx * row_h
            d.text((label_x, y + 8), label, font=font_reg(15), fill=FG_DARK)
            d.rounded_rectangle(
                (bar_x, y + 6, bar_x + bar_max_w, y + 30), radius=6, fill=BG_DARK
            )
            bw = max(6, int(bar_max_w * (val / max_val) * eased))
            d.rounded_rectangle(
                (bar_x, y + 6, bar_x + bw, y + 30), radius=6, fill=col
            )
            d.text((bar_x + bar_max_w + 14, y + 7), f"{val * eased:.1f} ms", font=font_semi(15), fill=col)

        fy = h - 54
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


def pick_headline_rows(results):
    wanted = [
        ("Shell completions (powershell)", CYAN),
        ("Import AWS/R2 config (dry-run)", CYAN),
        ("Import FileZilla XML (strip passwords)", CYAN),
        ("List 50-file directory", ACCENT_LIGHT),
        ("MCP tools/list (stateless 2026-07-28)", ACCENT_LIGHT),
        ("Sync diff 50 vs 10 --exclude globs", EMERALD),
        ("Copy 50x64 KiB parallel=8 (BLAKE3)", ACCENT),
    ]
    by_op = {r["Operation"]: float(r["MedianMs"]) for r in results}
    rows = []
    for label, col in wanted:
        if label in by_op:
            rows.append((label, by_op[label], col))
    if not rows:
        colors = [CYAN, CYAN, ACCENT_LIGHT, EMERALD, ACCENT]
        for i, r in enumerate(results[:7]):
            rows.append((r["Operation"], float(r["MedianMs"]), colors[i % len(colors)]))
    return rows[:7]


def main():
    icon = draw_icon(512)
    icon.save(os.path.join(DIR, "logo.png"), optimize=True)
    build_wordmark(os.path.join(DIR, "wordmark.png"), icon, dark=True)
    build_wordmark(os.path.join(DIR, "wordmark-light.png"), icon, dark=False)

    version_label = "v0.7.0"
    cli_mb = 9.73
    social_foot = "v0.7.0  ·  11.9 MB setup  ·  15.4 MB portable  ·  9.73 MB CLI  ·  MIT License"
    foot = [
        f"Windows x64 --release · fery.exe {cli_mb:.2f} MB · median of 3 runs (docs/bench.ps1)",
        "200x64 KiB BLAKE3: 3,252 ms (parallel=1) vs 736 ms (parallel=8, 4.42x faster)",
    ]

    if os.path.exists(BENCH_JSON):
        data = json.load(open(BENCH_JSON, encoding="utf-8"))
        if "results" in data:
            raw_ver = str(data.get("version", "fery 0.7.0")).strip()
            parts = raw_ver.split()
            ver_num = parts[-1] if parts else "0.7.0"
            version_label = ver_num if ver_num.startswith("v") else f"v{ver_num}"
            cli_mb = float(data.get("binary_mb", cli_mb))
            by_op = {r["Operation"]: float(r["MedianMs"]) for r in data["results"]}
            rows = pick_headline_rows(data["results"])
            p1 = by_op.get("Bench 200x64 KiB parallel=1 (BLAKE3)")
            p8 = by_op.get("Bench 200x64 KiB parallel=8 (BLAKE3)")
            foot = [
                f"Windows x64 --release · fery.exe {cli_mb:.2f} MB · median of 3 runs (docs/bench.ps1)"
            ]
            if p1 and p8 and p8 > 0:
                foot.append(
                    f"200x64 KiB BLAKE3: {p1:,.0f} ms (parallel=1) vs {p8:,.0f} ms (parallel=8, {p1 / p8:.2f}x faster)"
                )
            social_foot = (
                f"{version_label}  ·  11.9 MB setup  ·  15.4 MB portable  ·  {cli_mb:.2f} MB CLI  ·  MIT License"
            )
        else:
            rows = [(r["label"], float(r["median_ms"]), tuple(r["color"])) for r in data["rows"]]
            foot = data["foot"]
            social_foot = data["social_foot"]
    else:
        rows = [
            ("Shell completions (powershell)", 15.6, CYAN),
            ("Import AWS/R2 config (dry-run)", 17.2, CYAN),
            ("Import FileZilla XML (strip passwords)", 20.8, CYAN),
            ("List 50-file directory", 23.5, ACCENT_LIGHT),
            ("MCP tools/list (stateless 2026-07-28)", 25.4, ACCENT_LIGHT),
            ("Sync diff 50 vs 10 --exclude globs", 50.5, EMERALD),
            ("Copy 50x64 KiB parallel=8 (BLAKE3)", 137.0, ACCENT),
        ]

    build_social(os.path.join(DIR, "social.png"), icon, social_foot)
    build_banner(BANNER_OUT, icon, STUDIO_DARK, version_label=version_label, cli_mb=cli_mb)
    build_speed_gif(os.path.join(DIR, "speed.gif"), rows, foot, version_label=version_label)
    print(
        "Generated logo.png, wordmark.png, wordmark-light.png, social.png, images/fery-banner.png, speed.gif"
    )


if __name__ == "__main__":
    main()
