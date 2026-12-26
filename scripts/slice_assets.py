#!/usr/bin/env python3
"""Slice raw Pawsel sprite sheets into clean, transparent, nearest-neighbor PNGs."""

from collections import deque
from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
RAW_DIR = ROOT / "assets" / "raw"
SPRITES_DIR = ROOT / "assets" / "sprites"
ACCESSORIES_DIR = ROOT / "assets" / "accessories"


def clean_alpha_and_white_bg(img: Image.Image) -> Image.Image:
    """Snap anti-aliased alpha fringe and flood-fill remove near-white border background."""
    img = img.convert("RGBA")
    w, h = img.size
    px = img.load()

    # Step 1: Snap semi-transparent fringe to crisp pixel-art alpha
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            if a < 140:
                px[x, y] = (0, 0, 0, 0)
            else:
                px[x, y] = (r, g, b, 255)

    # Step 2: Flood-fill remove any near-white background connected to borders
    def is_bg_white(x: int, y: int) -> bool:
        r, g, b, a = px[x, y]
        return a > 0 and r > 240 and g > 240 and b > 240

    visited = set()
    queue = deque()
    for x in range(w):
        for y in (0, h - 1):
            if is_bg_white(x, y):
                visited.add((x, y))
                queue.append((x, y))
    for y in range(h):
        for x in (0, w - 1):
            if (x, y) not in visited and is_bg_white(x, y):
                visited.add((x, y))
                queue.append((x, y))

    # Only run flood-fill removal if border actually has white pixels (avoid eating white fur inside)
    if len(queue) > (w + h) // 3:
        while queue:
            cx, cy = queue.popleft()
            px[cx, cy] = (0, 0, 0, 0)
            for nx, ny in ((cx - 1, cy), (cx + 1, cy), (cx, cy - 1), (cx, cy + 1)):
                if 0 <= nx < w and 0 <= ny < h and (nx, ny) not in visited and is_bg_white(nx, ny):
                    visited.add((nx, ny))
                    queue.append((nx, ny))

    return img


def find_grid_boxes(img: Image.Image) -> list[list[tuple[int, int, int, int]]]:
    """Detect rows and columns via alpha projection, returning tight bounding boxes."""
    w, h = img.size
    px = img.load()

    def detect_runs(flags: list[bool], min_len: int = 24) -> list[tuple[int, int]]:
        runs = []
        start = None
        for i, v in enumerate(flags):
            if v and start is None:
                start = i
            elif not v and start is not None:
                if i - start >= min_len:
                    runs.append((start, i))
                start = None
        if start is not None and len(flags) - start >= min_len:
            runs.append((start, len(flags)))
        return runs

    row_flags = [any(px[x, y][3] > 140 for x in range(0, w, 2)) for y in range(h)]
    rows = detect_runs(row_flags)

    grid: list[list[tuple[int, int, int, int]]] = []
    for y0, y1 in rows:
        col_flags = [any(px[x, y][3] > 140 for y in range(y0, y1, 2)) for x in range(w)]
        cols = detect_runs(col_flags)
        row_boxes = []
        for x0, x1 in cols:
            crop = img.crop((x0, y0, x1, y1))
            bbox = crop.getbbox()
            if bbox:
                bx0, by0, bx1, by1 = bbox
                row_boxes.append((x0 + bx0, y0 + by0, x0 + bx1, y0 + by1))
        grid.append(row_boxes)
    return grid


def fit_nearest(
    sprite: Image.Image, canvas_size: int, max_inner: int, align_bottom: bool
) -> Image.Image:
    """Scale sprite with NEAREST resampling preserving aspect ratio onto a clean transparent canvas."""
    sw, sh = sprite.size
    scale = min(max_inner / max(sw, 1), max_inner / max(sh, 1))
    nw = max(1, round(sw * scale))
    nh = max(1, round(sh * scale))
    resized = sprite.resize((nw, nh), Image.Resampling.NEAREST)

    canvas = Image.new("RGBA", (canvas_size, canvas_size), (0, 0, 0, 0))
    ox = (canvas_size - nw) // 2
    if align_bottom:
        oy = canvas_size - 2 - nh
    else:
        oy = (canvas_size - nh) // 2
    canvas.paste(resized, (ox, oy), resized)
    return canvas


def main() -> None:
    SPRITES_DIR.mkdir(parents=True, exist_ok=True)
    ACCESSORIES_DIR.mkdir(parents=True, exist_ok=True)

    # 1. Pets sheet (top: Bunny, Cat, Dog; bottom: Red Fox, Frog, Duck)
    pets_path = RAW_DIR / "pets_sheet.png"
    pets_img = clean_alpha_and_white_bg(Image.open(pets_path))
    pets_grid = find_grid_boxes(pets_img)
    assert len(pets_grid) == 2 and len(pets_grid[0]) == 3 and len(pets_grid[1]) == 3, (
        f"Unexpected pets_sheet grid: {[len(r) for r in pets_grid]}"
    )

    pet_names = [
        ["bunny.png", "cat.png", "dog.png"],
        ["red_fox.png", "frog.png", "duck.png"],
    ]
    for r in range(2):
        for c in range(3):
            box = pets_grid[r][c]
            cropped = pets_img.crop(box)
            out = fit_nearest(cropped, canvas_size=64, max_inner=60, align_bottom=True)
            dest = SPRITES_DIR / pet_names[r][c]
            out.save(dest)
            print(f"Saved {dest.relative_to(ROOT)} ({out.size}, src box={box})")

    # 2. Accessories & Bunny skins sheet
    acc_path = RAW_DIR / "accessories_skins_sheet.png"
    acc_img = clean_alpha_and_white_bg(Image.open(acc_path))
    acc_grid = find_grid_boxes(acc_img)
    assert len(acc_grid) == 2 and len(acc_grid[0]) == 6 and len(acc_grid[1]) == 4, (
        f"Unexpected accessories_skins_sheet grid: {[len(r) for r in acc_grid]}"
    )

    accessory_names = [
        "wizard_hat.png",
        "straw_hat.png",
        "bowtie.png",
        "sunglasses.png",
        "crown.png",
        "backpack.png",
    ]
    for c, name in enumerate(accessory_names):
        box = acc_grid[0][c]
        cropped = acc_img.crop(box)
        out = fit_nearest(cropped, canvas_size=48, max_inner=44, align_bottom=False)
        dest = ACCESSORIES_DIR / name
        out.save(dest)
        print(f"Saved {dest.relative_to(ROOT)} ({out.size}, src box={box})")

    bunny_skin_names = [
        "bunny_strawberry_pink.png",
        "bunny_tuxedo_black.png",
        "bunny_cyber_bunny.png",
        "bunny_golden_caramel.png",
    ]
    for c, name in enumerate(bunny_skin_names):
        box = acc_grid[1][c]
        cropped = acc_img.crop(box)
        out = fit_nearest(cropped, canvas_size=64, max_inner=60, align_bottom=True)
        dest = SPRITES_DIR / name
        out.save(dest)
        print(f"Saved {dest.relative_to(ROOT)} ({out.size}, src box={box})")


if __name__ == "__main__":
    main()
