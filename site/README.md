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

The page is designed as a synced-lyrics screen: a fixed colour field drifts behind
very large bold lines, the line crossing the middle of the window is lit and the
others wait dimmed, and translations sit under their lines in lime. The headline is
filled from left to right on load and the same two sentences then arrive under it in
the other languages. `PRODUCT.md` and `DESIGN.md` record the product facts and the
visual system; `.impeccable/surfaces/` holds the page's direction contract.
Noto Sans CJK is self-hosted as two small WOFF2 subsets under `assets/`, with its OFL
license alongside them. After changing any copy, refresh those subsets with
`scripts/make_site_fonts.py` (build-time dependency: fonttools and brotli).

Korean copy is written first; the other four languages translate it. Motion is an
enhancement: without JavaScript every line is lit and the gallery shows all screens,
and with reduced motion the ground stands still, lines stay lit, the headline does
not animate and the system pointer is kept. The custom pointer (a dot and a ring
whose bars bounce with its speed) exists only for fine pointers.

Content comes from `content.json`; `config.json` holds the canonical URL.
Downloads link to the latest public
release at `https://github.com/VRCLT/VRCLT/releases/latest`.

From the application repository root:

```powershell
.\.venv\Scripts\python.exe scripts\build_site.py
.\.venv\Scripts\python.exe -m http.server 8765 --bind 127.0.0.1 --directory build/site
```

Build output is isolated in `build/site/`. The builder copies only the selected
public brand assets and screenshot images. The `Site` workflow validates pull
requests and publishes the output to `VRCLT/vrclt.github.io` after a merge to
`main`. GitHub Pages serves that repository's `main` branch root. Commit source
changes through a pull request; generated output and private configuration do
not belong in the application commit.

Before publishing, run `node tests/smoke_site_locale.cjs`, then check every language
on desktop and mobile, automatic entry and remembered choices, the four gallery
tabs (including arrow-key navigation), language links, FAQ disclosures, and
download/documentation targets. The builder validates local files and anchors.

The release gallery uses native app captures and captions rendered with example text. To regenerate the headset panels, set `VRCLT_PREVIEW_DIR` to the absolute path of `docs/images` and run `cargo test --release export_headset_previews -- --ignored`.
