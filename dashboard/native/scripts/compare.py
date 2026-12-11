"""Compares captured frames with the design's PNGs: a side-by-side image per frame, a diff
image (changed pixels in red over a faded design), and the share of pixels that differ.

usage: python3 -I scripts/compare.py <design-dir> <capture-dir> <out-dir>
"""
import sys
from pathlib import Path

from PIL import Image, ImageChops

THRESHOLD = 48  # per-channel difference that counts as changed (text antialiasing is noisier)


def compare(design: Path, capture: Path, out: Path) -> float:
    a = Image.open(design).convert("RGB")
    b = Image.open(capture).convert("RGB").resize(a.size)
    diff = ImageChops.difference(a, b).convert("L").point(lambda v: 255 if v > THRESHOLD else 0)
    changed = sum(1 for v in diff.get_flattened_data() if v) / (a.width * a.height)
    faded = Image.blend(a, Image.new("RGB", a.size, "white"), 0.7)
    red = Image.new("RGB", a.size, (220, 30, 30))
    Image.composite(red, faded, diff).save(out / f"{design.stem}-diff.png")
    side = Image.new("RGB", (a.width * 2, a.height))
    side.paste(a, (0, 0))
    side.paste(b, (a.width, 0))
    side.save(out / f"{design.stem}-side.png")
    return changed


def main() -> None:
    design_dir, capture_dir, out = (Path(p) for p in sys.argv[1:4])
    out.mkdir(parents=True, exist_ok=True)
    for design in sorted(design_dir.glob("*.png")):
        capture = capture_dir / design.name
        if capture.exists():
            print(f"{design.stem}: {compare(design, capture, out) * 100:.2f}% of pixels differ")


if __name__ == "__main__":
    main()
