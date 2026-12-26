#!/usr/bin/env python3
"""Unified Pawsel animation slicer, cleaner, bottom-aligner & bunny palette recolorer.

Reads all 6 raw 6x4 sprite sheets from assets/raw/{species}_anim_sheet.png:
  bunny, cat, dog, fox, frog, duck

Outputs:
  - 24 individual 64x64 RGBA PNGs per species in assets/sprites/{species}_anim/{anim}_{0..3}.png
  - Packed 256x384 sprite sheet per species in assets/sprites/{species}_sheet.png
  - 3 programmatically recolored multi-frame Bunny sheets:
      assets/sprites/bunny_strawberry_pink_sheet.png
      assets/sprites/bunny_tuxedo_black_sheet.png
      assets/sprites/bunny_golden_caramel_sheet.png
  - Visual QA contact sheets in the conversation artifact directory.
"""

from collections import deque
import os
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
RAW_DIR = ROOT / "assets" / "raw"
SPRITES_DIR = ROOT / "assets" / "sprites"
ARTIFACT_DIR = Path(
    os.environ.get(
        "PAWSEL_PREVIEW_DIR",
        "/home/akira/.gemini/antigravity/brain/93dec283-e2a4-4a5c-9f4c-b3610fb8ecf9/scratch",
    )
)

SPECIES = ["bunny", "cat", "dog", "fox", "frog", "duck"]
EXTRA_SHEETS = ["cat_tortoiseshell"]
ROWS = ["idle", "walk", "jump", "eat", "sleep", "pet"]
COLS = 4
FRAME_SIZE = 64
PAD = 2  # Minimum horizontal/top margin inside 64x64 frame
BOTTOM_PAD = 2  # Floor line at y=62 (matches existing 64x64 sprites)


def clean_alpha_and_bg(arr: np.ndarray) -> np.ndarray:
    """Snap semi-transparent fringe to crisp pixel alpha and remove border-connected white bg."""
    out = arr.copy()
    h, w, _ = out.shape
    keep = out[:, :, 3] >= 140
    out[~keep] = (0, 0, 0, 0)
    out[keep, 3] = 255

    def is_bg_white(x: int, y: int) -> bool:
        r, g, b, a = int(out[y, x, 0]), int(out[y, x, 1]), int(out[y, x, 2]), int(out[y, x, 3])
        return a > 0 and r > 240 and g > 240 and b > 240

    visited = set()
    q: deque[tuple[int, int]] = deque()
    for x in range(w):
        for y in (0, h - 1):
            if is_bg_white(x, y):
                visited.add((x, y))
                q.append((x, y))
    for y in range(h):
        for x in (0, w - 1):
            if (x, y) not in visited and is_bg_white(x, y):
                visited.add((x, y))
                q.append((x, y))

    if len(q) > (w + h) // 3:
        while q:
            cx, cy = q.popleft()
            out[cy, cx] = (0, 0, 0, 0)
            for nx, ny in ((cx - 1, cy), (cx + 1, cy), (cx, cy - 1), (cx, cy + 1)):
                if 0 <= nx < w and 0 <= ny < h and (nx, ny) not in visited and is_bg_white(nx, ny):
                    visited.add((nx, ny))
                    q.append((nx, ny))
    return out


def split_by_widest_gaps(mask_1d: np.ndarray, count: int) -> list[int]:
    """Split a 1D alpha-projection mask into `count` segments using the widest empty gaps."""
    idx = np.where(mask_1d)[0]
    if len(idx) == 0:
        raise RuntimeError("Empty alpha projection mask")
    first, last = int(idx[0]), int(idx[-1])
    gaps: list[tuple[int, int]] = []
    in_gap = False
    gap_start = 0
    for i in range(first, last + 1):
        if not mask_1d[i] and not in_gap:
            in_gap = True
            gap_start = i
        elif mask_1d[i] and in_gap:
            in_gap = False
            gaps.append((i - gap_start, (gap_start + i) // 2))
    if len(gaps) < count - 1:
        raise RuntimeError(f"Expected at least {count - 1} gaps, found {len(gaps)}")
    gaps.sort(key=lambda g: g[0], reverse=True)
    chosen = sorted(gaps[: count - 1], key=lambda g: g[1])
    return [0] + [mid for _, mid in chosen] + [len(mask_1d)]


def make_preview(packed: Image.Image, title: str, out_path: Path) -> None:
    zoom = 2
    tile = FRAME_SIZE * zoom
    pad = 6
    label_w = 56
    preview = Image.new(
        "RGBA",
        (label_w + COLS * (tile + pad) + pad, len(ROWS) * (tile + pad) + pad),
        (24, 28, 38, 255),
    )
    draw = ImageDraw.Draw(preview)
    for r, row_name in enumerate(ROWS):
        for c in range(COLS):
            cell = packed.crop(
                (c * FRAME_SIZE, r * FRAME_SIZE, (c + 1) * FRAME_SIZE, (r + 1) * FRAME_SIZE)
            )
            tx = label_w + pad + c * (tile + pad)
            ty = pad + r * (tile + pad)
            for gy in range(0, FRAME_SIZE, 8):
                for gx in range(0, FRAME_SIZE, 8):
                    col = (46, 52, 66, 255) if ((gx // 8 + gy // 8) % 2 == 0) else (36, 42, 54, 255)
                    draw.rectangle(
                        [tx + gx * zoom, ty + gy * zoom, tx + (gx + 8) * zoom - 1, ty + (gy + 8) * zoom - 1],
                        fill=col,
                    )
            preview.alpha_composite(cell.resize((tile, tile), Image.Resampling.NEAREST), (tx, ty))
            fy = ty + (FRAME_SIZE - BOTTOM_PAD) * zoom
            draw.line([tx, fy, tx + tile - 1, fy], fill=(239, 68, 68, 175), width=1)
        draw.text((8, pad + r * (tile + pad) + tile // 2 - 6), row_name.upper(), fill=(241, 245, 249, 255))
    draw.text((8, 4), title[:8], fill=(56, 189, 248, 255))
    out_path.parent.mkdir(parents=True, exist_ok=True)
    preview.save(out_path)


def slice_species(species: str) -> Image.Image:
    raw_path = RAW_DIR / f"{species}_anim_sheet.png"
    out_dir = SPRITES_DIR / f"{species}_anim"
    out_dir.mkdir(parents=True, exist_ok=True)

    raw_arr = clean_alpha_and_bg(np.array(Image.open(raw_path).convert("RGBA")))
    alpha_mask = raw_arr[:, :, 3] > 0

    y_splits = split_by_widest_gaps(np.any(alpha_mask, axis=1), len(ROWS))
    x_splits = split_by_widest_gaps(np.any(alpha_mask, axis=0), COLS)

    cells = []
    max_w = 0
    max_h = 0
    for r in range(len(ROWS)):
        row_items = []
        for c in range(COLS):
            sub = raw_arr[y_splits[r]:y_splits[r + 1], x_splits[c]:x_splits[c + 1]]
            ys, xs = np.where(sub[:, :, 3] > 0)
            if len(xs) == 0:
                raise RuntimeError(f"Empty cell {species} r={r} c={c}")
            x0, y0, x1, y1 = int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1
            bw, bh = x1 - x0, y1 - y0
            max_w = max(max_w, bw)
            max_h = max(max_h, bh)
            y_mid = (y0 + y1) // 2
            body_xs = xs[ys >= y_mid]
            body_cx = (float(body_xs.min()) + float(body_xs.max()) + 1.0) * 0.5 - x0
            crop = Image.fromarray(sub[y0:y1, x0:x1], mode="RGBA")
            row_items.append((crop, body_cx))
        cells.append(row_items)

    scale = min((FRAME_SIZE - 2 * PAD) / max_w, (FRAME_SIZE - BOTTOM_PAD - PAD) / max_h)
    packed = Image.new("RGBA", (COLS * FRAME_SIZE, len(ROWS) * FRAME_SIZE), (0, 0, 0, 0))

    floor_ys = set()
    for r, row_name in enumerate(ROWS):
        for c in range(COLS):
            crop, body_cx = cells[r][c]
            nw = max(1, round(crop.width * scale))
            nh = max(1, round(crop.height * scale))
            resized = crop.resize((nw, nh), Image.Resampling.NEAREST)
            canvas = Image.new("RGBA", (FRAME_SIZE, FRAME_SIZE), (0, 0, 0, 0))
            ox = round(FRAME_SIZE * 0.5 - body_cx * scale)
            ox = max(PAD, min(FRAME_SIZE - PAD - nw, ox))
            oy = FRAME_SIZE - BOTTOM_PAD - nh
            bbox = resized.getbbox()
            if bbox is not None and bbox[3] < nh:
                oy += nh - bbox[3]
            oy = max(0, oy)
            if bbox is not None and oy + bbox[3] > FRAME_SIZE - BOTTOM_PAD:
                oy = max(0, FRAME_SIZE - BOTTOM_PAD - bbox[3])
            canvas.paste(resized, (ox, oy), resized)
            canvas.save(out_dir / f"{row_name}_{c}.png")
            packed.paste(canvas, (c * FRAME_SIZE, r * FRAME_SIZE), canvas)
            floor_ys.add(canvas.getbbox()[3])

    dest = SPRITES_DIR / f"{species}_sheet.png"
    packed.save(dest)
    print(
        f"[{species:5s}] y_splits={y_splits} x_splits={x_splits} max={max_w}x{max_h} scale={scale:.4f} "
        f"floor_ys={sorted(floor_ys)} -> {dest.relative_to(ROOT)}"
    )
    return packed


def recolor_bunny_sheet(
    base_sheet: Image.Image,
    fur_hi: tuple[int, int, int],
    fur_mid: tuple[int, int, int],
    fur_sh: tuple[int, int, int],
    outline: tuple[int, int, int],
    tint_inner_ear: bool = False,
) -> Image.Image:
    """Recolor neutral white/cool-gray fur pixels of the 24-frame bunny sheet while
    preserving eyes, pink inner ears/blush/hearts, orange/green carrot, and Sleep Z bubble."""
    arr = np.array(base_sheet.convert("RGBA")).astype(np.float32)
    r, g, b, a = arr[:, :, 0], arr[:, :, 1], arr[:, :, 2], arr[:, :, 3]
    opaque = a > 0

    max_c = np.maximum(np.maximum(r, g), b)
    min_c = np.minimum(np.minimum(r, g), b)
    sat = max_c - min_c
    lum = 0.299 * r + 0.587 * g + 0.114 * b

    # Keep warm/saturated pixels untouched (pink ears/blush/hearts, orange/green carrot)
    is_warm_or_green = ((r - g) > 22) | ((g - r) > 18) | ((r - b) > 28)
    is_neutral = opaque & (sat <= 60) & (~is_warm_or_green)

    # Protect pure dark eyes/pupils? Slightly tinting very dark outline looks cohesive
    is_outline = is_neutral & (lum < 85)
    is_fur = is_neutral & (lum >= 85)

    # Smooth piecewise ramp from shadow (lum=110) -> mid (lum=210) -> highlight (lum=255)
    out = arr.copy()
    t = np.clip((lum - 110.0) / (255.0 - 110.0), 0.0, 1.0)
    low = t < 0.65
    t_low = np.clip(t / 0.65, 0.0, 1.0)
    t_hi = np.clip((t - 0.65) / 0.35, 0.0, 1.0)

    for ch in range(3):
        c_val = np.where(
            low,
            fur_sh[ch] + (fur_mid[ch] - fur_sh[ch]) * t_low,
            fur_mid[ch] + (fur_hi[ch] - fur_mid[ch]) * t_hi,
        )
        out[:, :, ch] = np.where(is_fur, np.clip(c_val, 0, 255), out[:, :, ch])
        # Blend outline toward requested dark tone (keep deepest black eyes dark)
        o_factor = np.clip(lum / 85.0, 0.2, 1.0)
        out[:, :, ch] = np.where(
            is_outline,
            np.clip(outline[ch] * o_factor + out[:, :, ch] * (1.0 - o_factor) * 0.4, 0, 255),
            out[:, :, ch],
        )

    if tint_inner_ear:
        # Slight soft warm highlight for tuxedo black belly contrast not needed globally
        pass

    return Image.fromarray(out.astype(np.uint8), mode="RGBA")


def main() -> None:
    packed_sheets: dict[str, Image.Image] = {}
    for sp in SPECIES:
        packed = slice_species(sp)
        packed_sheets[sp] = packed
        make_preview(packed, sp.upper(), ARTIFACT_DIR / f"preview_{sp}.png")

    for extra in EXTRA_SHEETS:
        if (RAW_DIR / f"{extra}_anim_sheet.png").exists():
            packed = slice_species(extra)
            packed_sheets[extra] = packed
            make_preview(packed, extra.upper(), ARTIFACT_DIR / f"preview_{extra}.png")

    # Generate 3 multi-frame Bunny palette variants from the sliced bunny sheet
    bunny_base = packed_sheets["bunny"]
    variants = [
        (
            "bunny_strawberry_pink_sheet.png",
            "PINK",
            (255, 224, 236),
            (250, 186, 206),
            (204, 124, 152),
            (72, 34, 52),
        ),
        (
            "bunny_tuxedo_black_sheet.png",
            "TUXEDO",
            (92, 96, 114),
            (58, 62, 76),
            (32, 34, 46),
            (18, 20, 28),
        ),
        (
            "bunny_golden_caramel_sheet.png",
            "CARAMEL",
            (254, 220, 158),
            (234, 176, 102),
            (182, 118, 52),
            (68, 40, 22),
        ),
    ]

    # Combined preview of the 3 recolored bunny Walk + Idle + Eat rows
    zoom = 2
    tile = FRAME_SIZE * zoom
    rec_prev = Image.new("RGBA", (3 * (4 * tile + 8) + 8, 3 * tile + 24), (24, 28, 38, 255))
    rdraw = ImageDraw.Draw(rec_prev)

    for vi, (filename, label, hi, mid, sh, outl) in enumerate(variants):
        recolored = recolor_bunny_sheet(bunny_base, hi, mid, sh, outl)
        dest = SPRITES_DIR / filename
        recolored.save(dest)
        print(f"[recolor] saved {dest.relative_to(ROOT)}")
        for ri, row_idx in enumerate([0, 1, 3]):  # Idle, Walk, Eat
            for c in range(4):
                cell = recolored.crop(
                    (c * FRAME_SIZE, row_idx * FRAME_SIZE, (c + 1) * FRAME_SIZE, (row_idx + 1) * FRAME_SIZE)
                )
                tx = 8 + vi * (4 * tile + 8) + c * tile
                ty = 18 + ri * tile
                rec_prev.alpha_composite(cell.resize((tile, tile), Image.Resampling.NEAREST), (tx, ty))
        rdraw.text((12 + vi * (4 * tile + 8), 4), label, fill=(56, 189, 248, 255))

    rec_prev.save(ARTIFACT_DIR / "preview_bunny_recolors.png")
    print("All 6 species + 3 bunny recolors sliced and previewed.")


if __name__ == "__main__":
    main()
