# VRCLT official site

Static, five-language site for `https://vrclt.github.io/`. English, Korean,
Japanese, Simplified Chinese and Traditional Chinese live at `/en/`, `/ko/`,
`/ja/`, `/zh/` and `/zh-hant/`.
No analytics, forms, external fonts or client-side API calls are included.

The root chooses a language from the browser's ordered language preferences,
or the user's last explicit menu choice stored in `vrclt.site.language`.
Explicit language URLs never redirect. Chinese Hant/TW/HK/MO selects Traditional
Chinese; Hans/CN/SG selects Simplified Chinese. Explicit script tags take priority
over region tags. Unsupported languages fall back to English. With JavaScript
disabled, the root remains an English page with normal language links.

All variants share one template and stylesheet. CSS, scripts and font URLs carry
content versions so a cached asset cannot hold a new page on an older design.
Automatic entry and menu links also version the HTML request, then remove only
that version parameter from the visible address, preserving other query data
and anchors. This prevents a cached older language page from reappearing.
The Traditional Chinese page currently uses the app's Simplified Chinese screenshots
and guide, explicitly labeled as such; it does not add a new app UI locale.

The page is designed as a risograph print: warm paper, one spot ink per language
(pink for the other person, blue for the visitor), sunflower yellow for the download,
black for type. In the first screen someone's sentence is printed in a pink speech
bubble and the visitor's caption lands over it in blue; two tags flip the direction,
and real app screens are tipped in below. Inks multiply where they overlap, halftone
screens carry tone, and plates sit a little out of register. `PRODUCT.md` and
`DESIGN.md` record the product facts and the visual system; `.impeccable/surfaces/`
holds the page's direction contract.
Noto Sans CJK is self-hosted as three small WOFF2 subsets under `assets/`, with its OFL
license alongside them. Regular and Bold hold every character in the copy. Black, the
display weight, holds only the headings and the sample conversation. After changing any
copy, refresh the subsets with `scripts/make_site_fonts.py` (build-time dependency:
fonttools and brotli). The app does not bundle the Black weight, so the script downloads
its source once from the Noto CJK repository into `build/fonts/` and checks a pinned hash.

Korean copy is written first, in a polite register; the other four languages
translate it. In the pitch, `[[double brackets]]` in `heroSub` mark the two phrases
that get the highlighter. Motion is an enhancement: without JavaScript both
directions of the sample conversation and all gallery screens are shown, and with
reduced motion nothing lands or swaps by itself and the system pointer is kept. The
custom pointer (a sunflower spot of ink that overprints whatever it crosses, with a
crosshair at the exact position) exists only for fine pointers. The halftones are
drawn by three small SVG filters at the top of the template; their ink colours repeat
the stylesheet's `--sun`, `--pink` and `--ink`.

Content comes from `content.json`; `config.json` holds the canonical URL.
Downloads link to the latest public
release at `https://github.com/VRCLT/VRCLT/releases/latest`.

From the application repository root:

```powershell
.\.venv\Scripts\python.exe scripts\build_site.py
.\.venv\Scripts\python.exe -m http.server 8765 --bind 127.0.0.1 --directory build/site
```

Build output is isolated in `build/site/`. The builder copies only the selected
public brand assets and screenshot images, clears `build/site/assets` first, and
records each published PNG's origin in a text chunk. The `Site` workflow validates pull
requests and publishes the output to `VRCLT/vrclt.github.io` after a merge to
`main`. GitHub Pages serves that repository's `main` branch root. Commit source
changes through a pull request; generated output and private configuration do
not belong in the application commit.

Before publishing, run `node tests/smoke_site_locale.cjs`, then check every language
on desktop and mobile, automatic entry and remembered choices, the two direction
tags in the first screen and the four gallery tabs (including arrow-key navigation),
language links, FAQ disclosures, and
download/documentation targets. The builder validates local files and anchors.

The gallery uses renders and captures of the app itself. The headset captions, wrist menu and SteamVR dashboard are rendered by a test: set `VRCLT_PREVIEW_DIR` to the absolute path of `docs/images` and run `cargo test --release export_headset_previews -- --ignored`. Its captions are the page's sample conversation, so keep the two in step when that copy changes. The console images are captures of the release build's window in each interface language, started with an empty settings folder and no API key.
