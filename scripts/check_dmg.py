"""Checks a mounted Flashboard .dmg against the window tauri.conf.json asks for.

    python3 -I scripts/check_dmg.py <mountpoint> <tauri.conf.json>

Finder keeps the window's layout in the image's .DS_Store. When Tauri skips Finder (it does
under CI unless TAURI_BUNDLER_DMG_IGNORE_CI is set) there is no .DS_Store, the background is
lost and Finder sorts the icons by name. This catches that before a release ships it.
Needs the `ds_store` package (pip install ds_store) to read the icon positions.
"""

import json
import sys
from pathlib import Path


def expected(conf: Path) -> dict[str, tuple[int, int]]:
    """Where tauri.conf.json places the app and the Applications link."""
    config = json.loads(conf.read_text())
    dmg = config["bundle"]["macOS"]["dmg"]

    def at(place: dict[str, int]) -> tuple[int, int]:
        return int(place["x"]), int(place["y"])

    return {f"{config['productName']}.app": at(dmg["appPosition"]),
            "Applications": at(dmg["applicationFolderPosition"])}


def problems(mount: Path, conf: Path) -> list[str]:
    """Everything wrong with the image at `mount`; empty when it is laid out as asked."""
    found: list[str] = []
    want = expected(conf)
    for name in want:
        if not (mount / name).exists():
            found.append(f"{name} is missing from the image")
    backgrounds = list((mount / ".background").glob("*")) if (mount / ".background").is_dir() else []
    if not backgrounds:
        found.append("no .background image: the window would be blank")
    store = mount / ".DS_Store"
    if not store.is_file():
        found.append("no .DS_Store: Finder's layout was skipped, icons will sort by name")
        return found
    from ds_store import DSStore, store as ds_store_module  # imported late: only this check needs it

    # Only icon places are read. Finder also stores a background bookmark that the library
    # cannot always decode, and it decodes every entry it walks past; leave the rest as bytes.
    ds_store_module.codecs = {code: codec for code, codec in ds_store_module.codecs.items() if code == b"Iloc"}

    with DSStore.open(str(store), "r") as d:
        for name, (x, y) in want.items():
            try:
                got = d[name]["Iloc"]
            except KeyError:
                found.append(f"{name} has no position in .DS_Store")
                continue
            if (int(got[0]), int(got[1])) != (x, y):
                found.append(f"{name} sits at {tuple(got)}, tauri.conf.json asks for {(x, y)}")
    return found


def main() -> None:
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    found = problems(Path(sys.argv[1]), Path(sys.argv[2]))
    for line in found:
        print(f"::error title=.dmg layout::{line}")
    if found:
        sys.exit(1)
    print("the .dmg window is laid out as tauri.conf.json asks")


if __name__ == "__main__":
    main()
