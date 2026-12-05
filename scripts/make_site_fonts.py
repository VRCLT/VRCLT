"""Subset the OFL fonts for the static website (build-time only).

Requires fonttools[woff] / brotli. The generated WOFF2 files are checked in
under site/assets, so ordinary site builds need no extra dependencies.
Run this again when the translated copy gains new characters.

The two text weights come from the fonts the app bundles. The display weight
(Black) is not part of the app, so its source is downloaded once from the Noto
CJK repository into build/fonts and checked against a pinned SHA-256. It is
subset to the headings and the sample conversation only, the text the template
sets in that weight.
"""
from __future__ import annotations

import hashlib
import json
import re
import shutil
import urllib.request
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "site" / "assets"
FONTS = ROOT / "assets" / "fonts"
DISPLAY_SOURCE = ROOT / "build" / "fonts" / "NotoSansCJKkr-Black.otf"
DISPLAY_URL = ("https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/"
               "Sans/OTF/Korean/NotoSansCJKkr-Black.otf")
DISPLAY_SHA256 = "dd7b46485c0796583aa1bed3576535af6047cff5b055db9e20a1de2ed027e57a"
ASCII = "".join(chr(i) for i in range(32, 127))
# Arrows and decorative symbols can use the system font fallback.
# So can the invisible break opportunity and the no-break space in the copy.
SYSTEM = "↓↗→·—⌄​ "


def display_source() -> Path:
    if not DISPLAY_SOURCE.exists():
        DISPLAY_SOURCE.parent.mkdir(parents=True, exist_ok=True)
        print(f"Downloading {DISPLAY_URL}")
        with urllib.request.urlopen(DISPLAY_URL) as response:
            DISPLAY_SOURCE.write_bytes(response.read())
    digest = hashlib.sha256(DISPLAY_SOURCE.read_bytes()).hexdigest()
    assert digest == DISPLAY_SHA256, f"{DISPLAY_SOURCE} is not Noto Sans CJK KR Black 2.004: {digest}"
    return DISPLAY_SOURCE


def display_keys() -> set[str]:
    """The content keys the template sets in the display weight."""
    template = (ROOT / "site" / "index.html").read_text(encoding="utf-8")
    heavy = re.findall(r'<h[12]\b.*?</h[12]>|<p class="line".*?</p>', template, flags=re.S)
    keys = set(re.findall(r"\{\{(\w+)\}\}", "".join(heavy)))
    assert {"hero1", "demo1Src"} <= keys, "The template's headings and conversation lines were not found"
    return keys


def write_subset(source: Path, text: str, name: str) -> None:
    font = TTFont(source)
    missing = set(map(ord, text)) - set(font.getBestCmap()) - set(map(ord, SYSTEM))
    assert not missing, f"Missing characters in {source.name}: {missing}"
    options = subset.Options()
    options.flavor = "woff2"
    options.recalc_timestamp = False
    subsetter = subset.Subsetter(options=options)
    subsetter.populate(text=text)
    subsetter.subset(font)
    font.flavor = "woff2"
    output = ASSETS / name
    font.save(output)
    print(f"{output.name}: {output.stat().st_size:,} bytes")


def main() -> None:
    content = json.loads((ROOT / "site" / "content.json").read_text(encoding="utf-8"))
    text = ASCII + SYSTEM + "".join(value for locale in content.values() for value in locale.values())
    ASSETS.mkdir(parents=True, exist_ok=True)
    for weight in ("Regular", "Bold"):
        write_subset(FONTS / f"NotoSansCJKkr-{weight}.otf", text, f"vrclt-sans-{weight.lower()}.woff2")
    keys = display_keys()
    heavy = ASCII + "".join(locale[key] for locale in content.values() for key in keys)
    write_subset(display_source(), heavy, "vrclt-sans-black.woff2")
    shutil.copyfile(FONTS / "LICENSE-NotoSansCJK.txt", ASSETS / "LICENSE-NotoSansCJK.txt")


if __name__ == "__main__":
    main()
