---
name: VRCLT site
description: Landing page for VRCLT, built as a synced-lyrics screen. The line being read is white and its translation sits under it in lime.
colors:
  lime: "#c8ff4f"
  lime-hover: "#dcff8a"
  pink: "#ffa8ec"
  violet: "#5a1bb8"
  magenta: "#8f1272"
  blue: "#1f3fbf"
  ground-stop-violet: "#4a17a8"
  ground-stop-indigo: "#241068"
  ground-stop-blue: "#1b2f9e"
  ground-stop-magenta: "#7a1166"
  ground: "#170b36"
  panel: "#0e0626"
  stage: "#07030f"
  ink: "#ffffff"
  ink-waiting: "rgb(255 255 255 / 0.5)"
  soft: "#dcd2ff"
  rule: "rgb(220 210 255 / 0.22)"
typography:
  display:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "clamp(2.75rem, 9.4vw, 8.75rem)"
    fontWeight: 700
    lineHeight: 1.08
    letterSpacing: "-0.03em"
  headline:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "clamp(2.5rem, 7.2vw, 6rem)"
    fontWeight: 700
    lineHeight: 1.12
    letterSpacing: "-0.03em"
  line:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "clamp(1.9rem, 4.6vw, 3.75rem)"
    fontWeight: 700
    lineHeight: 1.18
    letterSpacing: "-0.03em"
  said:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "clamp(1.5rem, 3.6vw, 2.9rem)"
    fontWeight: 700
    lineHeight: 1.25
    letterSpacing: "-0.03em"
  translation:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "clamp(1.35rem, 3.6vw, 3rem)"
    fontWeight: 700
    lineHeight: 1.3
    letterSpacing: "-0.02em"
  translation-sm:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "clamp(1.05rem, 2vw, 1.5rem)"
    fontWeight: 700
    lineHeight: 1.4
  title:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "1.6rem"
    fontWeight: 700
    lineHeight: 1.3
    letterSpacing: "-0.02em"
  body:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "17px"
    fontWeight: 400
    lineHeight: 1.7
  label:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "0.95rem"
    fontWeight: 700
  fine:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "0.88rem"
    fontWeight: 400
rounded:
  pill: "999px"
  stage: "16px"
  menu: "14px"
  screen: "10px"
  item: "8px"
spacing:
  gutter: "48px"
  gutter-narrow: "22px"
  section: "clamp(88px, 12vw, 168px)"
  line-to-content: "56px"
  between-items: "40px"
  hero-stack: "36px"
  note: "28px"
components:
  button-play:
    backgroundColor: "{colors.lime}"
    textColor: "{colors.panel}"
    rounded: "{rounded.pill}"
    padding: "8px 30px 8px 8px"
    height: "64px"
  button-play-hover:
    backgroundColor: "{colors.lime-hover}"
  text-link:
    textColor: "{colors.lime}"
    typography: "{typography.label}"
  tab:
    textColor: "{colors.soft}"
    rounded: "{rounded.pill}"
    padding: "0 20px"
    height: "46px"
  tab-selected:
    backgroundColor: "{colors.lime}"
    textColor: "{colors.panel}"
  route-chip:
    textColor: "{colors.ink}"
    rounded: "{rounded.pill}"
    padding: "0 18px"
    height: "44px"
  language-select:
    textColor: "{colors.ink}"
    rounded: "{rounded.pill}"
    padding: "0 16px"
    height: "44px"
  language-menu:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.soft}"
    rounded: "{rounded.menu}"
    padding: "8px"
  track-row:
    textColor: "{colors.ink}"
    height: "76px"
  track-row-hover:
    textColor: "{colors.lime}"
  stage:
    backgroundColor: "{colors.stage}"
    rounded: "{rounded.stage}"
    padding: "clamp(16px, 4vw, 48px)"
  scrubber:
    backgroundColor: "{colors.lime}"
    height: "4px"
---

# Design System: VRCLT site

Source of truth: `styles.css`, `app.js`, `index.html` and `content.json` in this
directory. Token values live in the frontmatter above; the prose says where and
why each is used. Component heights in the frontmatter are minimum heights in
the stylesheet. The stylesheet's own custom properties are `--ground`,
`--violet`, `--magenta`, `--blue`, `--ink`, `--soft`, `--lime`, `--pink`,
`--panel`, `--rule`, `--waiting`, `--ease`, `--display`, `--sung` and `--line`.
Every other key in the frontmatter (`lime-hover`, `stage`, `ground-stop-*`,
`ink-waiting`, and all `typography`, `rounded` and `spacing` keys) names a
literal value from the stylesheet and was assigned in this file.

## Overview

**Creative North Star: "The Synced Lyrics Screen"**

The landing page is built like the synced-lyrics view of a music app. A fixed field of colour drifts behind the content. Sentences are set very large and bold; the one being read is white, the others wait at half strength, and each translation sits under its line in lime. The controls are player parts: a round play-style download button, pill selectors, track rows and a scrubber along the bottom edge.

The first viewport is type on the ground and nothing else: the headline, its translation, one sentence, then the download control with the requirements beside it. The direction contract refuses the dark gradient hero with a screenshot beside a headline; app screens appear further down, on their own dark stage.

Motion has three patterns: lines fill from left to right, translations and screens rise into place on one exponential ease-out, and the ground drifts slowly. All of it is an enhancement. The page reads completely with JavaScript off, and reduced motion removes the fills, the language cycling, the drift and the custom pointer.

One divergence from the direction contract: it lists lime among the ground colours. The build keeps lime out of the ground so that it remains the colour of translations and controls.

**Key Characteristics:**

- A fixed full-colour ground: a four-stop gradient with three blurred fields drifting over it.
- One type family in two weights, with display lines up to 8.75rem.
- White for the line being read, 50% white for lines that wait, lime for translations.
- Lime on text and controls only; pink for the other speaker's name and for step numerals.
- No shadows. Depth comes from the fixed ground, a dimmed band and one dark stage.
- Pills and circles for controls, hairline rules for rows.
- Five languages from one template; Korean is the source copy.

## Colors

A dark, saturated violet, blue and magenta ground under white text, with one bright accent (lime) and one small-label accent (pink).

### Primary

- **Caption lime** (`lime`, #c8ff4f): translations under the headline and under conversation lines, text links, the visitor's speaker name, the play button fill, the selected tab, the question icon, the scrubber fill, the focus ring, the audio-route connectors, the pointer, text selection and the scrollbar thumb. Hovered track rows and the current language also turn lime.
- **Lime, hover** (`lime-hover`, #dcff8a): the play button's fill on hover and nothing else.

### Secondary

- **Speaker pink** (`pink`, #ffa8ec): the other speaker's name in the conversation and the step numerals. Small bold labels only.

### Tertiary

The ground. These seven colours appear nowhere else.

- **Field violet** (`violet`, #5a1bb8), **Field magenta** (`magenta`, #8f1272), **Field blue** (`blue`, #1f3fbf): three circles, 62vmax wide and blurred 90px, that drift across the ground on 46s, 58s and 64s loops.
- **Ground stops** (`ground-stop-violet` #4a17a8, `ground-stop-indigo` #241068 at 40%, `ground-stop-blue` #1b2f9e at 72%, `ground-stop-magenta` #7a1166): the fixed 155deg gradient under the fields. These four are literal values in the `.ground` rule, not custom properties.

### Neutral

- **Base violet-black** (`ground`, #170b36): the root background under the ground layer, the browser theme colour, and the canvas of `social.png` and `apple-touch-icon.png`.
- **Panel** (`panel`, #0e0626): the language menu surface, the text on lime controls, the play button's icon disc and the scrollbar track. At 80% opacity it is the band behind the app screens.
- **Stage black** (`stage`, #07030f): the stage behind the console, wrist and SteamVR screens. A literal value in `.stage`.
- **Lit white** (`ink`, #ffffff): the line being read, headings, and control labels on the ground.
- **Waiting white** (`ink-waiting`, white at 50%): lines that are not being read. The level is `--waiting: 0.5`, applied as opacity on `.line` headings and as text alpha on the headline and conversation lines.
- **Soft lavender** (`soft`, #dcd2ff): body copy, notes, navigation, unselected tabs and the footer.
- **Lavender rule** (`rule`, soft lavender at 22%): hairlines, pill outlines and row dividers. The same lavender at 14% is the scrubber track and at 10% the hover fill in the language menu.

### Named Rules

**The Dark Field Rule.** Every ground colour stays dark enough for white text and for a line waiting at 50% white. Measured over any blend of the seven ground colours, white is at least 8.3:1 (lowest on field blue) and 50% white at least 3.07:1 (lowest on field magenta). A new or changed ground colour must not go below either figure, and waiting lines stay large and bold.

**The Lime Carries Rule.** Lime is carried by text and controls, and by the thin marks that belong to them (scrubber fill, focus ring, route connectors, pointer, selection, scrollbar thumb). It is never a ground colour, a section fill or a decorative shape.

## Typography

**Display Font:** VRCLT Sans (with Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif)

**Body Font:** VRCLT Sans (same stack)

**Label/Mono Font:** none; labels use the same family

**Character:** One sans family at two weights. VRCLT Sans is Noto Sans CJK KR, subset by `scripts/make_site_fonts.py` to the characters in `content.json` plus ASCII and self-hosted as two WOFF2 files (Regular 400, Bold 700) with `font-display: swap`; the bold file is preloaded. `font-synthesis: none`, so there is no faux bold or italic. A character missing from the subset falls back to a system font, so the script is rerun after any copy change.

### Hierarchy

- **Display** (700, `clamp(2.75rem, 9.4vw, 8.75rem)`, 1.08, -0.03em): the headline, one sentence per line (`--sung`). Japanese pages use `clamp(2.15rem, 7.6vw, 7rem)` so each sentence stays on one line.
- **Headline** (700, `clamp(2.5rem, 7.2vw, 6rem)`, 1.12, -0.03em): sections that are one statement, the measured number and the closing line (`--display`).
- **Line** (700, `clamp(1.9rem, 4.6vw, 3.75rem)`, 1.18, -0.03em): section headings (`--line`). The three capability lines use `clamp(1.7rem, 4vw, 3.25rem)` at 1.2.
- **Said** (700, `clamp(1.5rem, 3.6vw, 2.9rem)`, 1.25, -0.03em): a spoken line in the conversation.
- **Translation** (700, `clamp(1.35rem, 3.6vw, 3rem)`, 1.3, -0.02em, lime): under the headline.
- **Translation, small** (700, `clamp(1.05rem, 2vw, 1.5rem)`, 1.4, lime): under a conversation line.
- **Title** (700, 1.6rem, 1.3, -0.02em): step titles. Row titles are close to it: engine names `clamp(1.15rem, 2vw, 1.5rem)` and questions `clamp(1.1rem, 2vw, 1.4rem)`, both 700 at -0.02em.
- **Body** (400, 17px root and 16px at 900px and below, 1.7): paragraphs in soft lavender, held to 34em (hero and capability text), 30em (engine intro), 42em (answers) or 46em (footer). The hero sentence is `clamp(1.02rem, 1.5vw, 1.2rem)` and capability text 1.1rem.
- **Label** (700, 0.95rem): speaker names (with 0.02em tracking), step numerals (tabular figures) and text links. Tabs and the screen caption use 0.95rem at 400.
- **Fine** (400, 0.88rem, soft lavender): the notes under sample data and measured numbers. Other small text sits between 0.86rem and 0.92rem (footer 0.86, engine row hint 0.9, requirements and route chips 0.92); navigation is 15px and the language selector 14px.

Display lines (headline, `line` headings, conversation lines) also use `text-wrap: balance` and `line-break: strict`.

### Named Rules

**The One Family Rule.** One family, weights 400 and 700 only. Hierarchy comes from size, weight and the white, waiting and lime states, not from a second typeface.

**The Phrase Boundary Rule.** Korean copy is the source and the other four languages translate it. Korean breaks between words (`word-break: keep-all`). Japanese and Chinese display lines (headline, `line` headings, conversation lines and translations) carry U+200B at phrase boundaries in `content.json` and are set `word-break: keep-all` with `overflow-wrap: anywhere`, so they break at those boundaries unless a phrase cannot fit. New display copy in those languages needs its boundaries marked.

## Layout

- One left-aligned column in a wrap of `min(1180px, 100% - 96px)`: 48px gutters, 22px at 900px and below. Only screens on their stage are centred.
- Top bar: 88px tall (76px at 900px and below), in normal flow, not sticky. Wordmark, two in-page links and GitHub, then the language selector.
- Hero: minimum height `calc(100svh - 88px)` with its content centred vertically. The stack is headline, translation (24px below), one sentence (36px), download and requirements (36px).
- Sections open with `clamp(88px, 12vw, 168px)` of top padding. The screens band has `clamp(112px, 13vw, 184px)` above and below its content, the measured number follows it at `clamp(24px, 4vw, 56px)`, and the closing line has `clamp(112px, 15vw, 208px)` above.
- Inside a section: 56px from the heading to its turns or steps, 40px between turns and between steps, 28px before a note.
- Grids: a conversation turn is a 5.5em name column beside the line; steps are three equal columns with a 40px gap; engines are a 5fr intro beside 6fr of rows with a 72px gap; questions are at most 860px wide.
- At 900px and below: the two in-page links leave the top bar (GitHub stays), the hero loses its minimum height, steps, engines and turns become one column with the speaker name above its line, the audio route turns vertical, and stage padding drops to 10px.
- At 520px and below: the top bar keeps only the wordmark and language selector, the download button is full width, and the headline's translation is always two lines so the language swap never moves what is below.
- Control heights: 44px to 46px for pills, 64px for the play button, 76px for rows.

## Elevation & Depth

Flat. No `box-shadow` or `text-shadow` is used. Depth is tonal and positional:

- The ground is fixed behind everything (`position: fixed`, `z-index: -1`) and content scrolls over it.
- The screens band dims the ground with panel at 80% opacity, fading in and out over 150px at each end instead of ending at an edge.
- The stage is a solid near-black surface inside that band. The caption screen has no stage: captions sit directly on the dimmed ground, as they float in the headset.
- The language menu is a solid panel surface with a hairline border.
- Stacking order: ground -1, language menu 20, scrubber 40, skip link 60, pointer 70.

### Named Rules

**The Flat Ground Rule.** Surfaces are separated by tone and hairlines, never by shadow. The only blur is on the ground fields and on translations while they land or leave.

## Shapes

- Controls are pills (999px): play button, tabs, language selector, route chips.
- Circles: the icon disc inside the play button, the ground fields, the pointer dot and ring.
- Surfaces: stage 16px (12px at 900px and below), language menu and caption plate 14px (caption plate 12px at 900px and below), a screen inside a stage 10px, menu items 8px.
- Rows have no box. Engine rows and questions sit between 1px rules, the footer has one above it, and each step has a 2px rule on top.
- Borders are 1px hairlines in `rule`. The language selector's border turns lime on hover and while open.
- Icons are inline SVG line icons: stroke `currentColor`, 1.6 wide (2 in the play button, 1.8 on the question icon), round caps and joins, no fill, 14px to 22px.
- Focus is a 3px lime outline at a 5px offset that follows each control's own shape.

## Components

### Buttons

- **Play button:** a lime pill (minimum height 64px, padding 8px 30px 8px 8px) with a 48px panel-coloured disc on the left holding the lime download arrow, and a 700 label at 1.08rem in panel colour. It appears twice, in the hero and in the closing section, both times as the download link, and is full width at 520px and below.
- **Hover / Active:** hover changes the fill to `lime-hover`, lifts the button 2px and moves the arrow down 2px (0.35s, `--ease`). Active returns it to rest at 0.98 scale.
- **Text link:** lime, 700, 0.95rem, with a 14px arrow after the text. The underline (6px offset) fades in on hover over 0.2s.

### Chips

- **Tabs:** outline pills (minimum height 46px, 20px side padding) with soft lavender text. Hover makes the text white and the border soft lavender. The selected tab is filled lime with 700 panel-coloured text.
- **Tab behaviour:** roving `tabindex`; Left, Right, Home and End move and select. With JavaScript off the tabs are hidden and all four screens are shown.
- **Route chips:** outline pills (minimum height 44px, 18px side padding, 0.92rem) joined by 28px by 2px lime connectors. At 900px and below the route is vertical with 2px by 16px connectors.

### Cards / Containers

- **Stage:** stage black, 16px radius, padding `clamp(16px, 4vw, 48px)`, minimum height `clamp(260px, 46vw, 620px)`; the screen inside is at most 560px tall with a 10px radius. Selecting a tab makes its screen rise in (18px, from 0.985 scale, 0.6s).
- **Caption plate:** no stage, full width, 14px radius. At 900px and below it is shown 116px tall and cropped from its left edge so the caption text stays readable.
- **Screens band:** the full-width section holding the gallery; see Elevation & Depth.
- **Steps:** an ordered list. Each step has a 2px rule on top, the list's own numeral in pink, a title, a paragraph and a text link.

### Navigation

- **Top bar links:** soft lavender at 15px, white on hover; the external link carries a 14px arrow.
- **Language selector:** a `<details>` whose summary is an outline pill (minimum height 44px, 16px side padding, 14px text) with a globe icon, the language name and a chevron that turns 180 degrees when open. The menu is a panel surface (14px radius, hairline border, 8px padding, at least 164px wide) aligned to the right edge 52px below. Items are soft lavender, white on a 10% lavender fill on hover, and the current language is lime. It closes on an outside click and on Escape, which returns focus to the summary.
- **Track rows:** full-width link rows (minimum height 76px) between hairlines, with the name on the left in 700 and a small soft hint with an arrow on the right. On hover the row indents 14px on both sides (0.4s, `--ease`) and turns lime.
- **Questions:** `<details>` rows (minimum height 76px) between hairlines. The question is 700; a lime plus icon rotates 45 degrees when open (0.4s). Answers are soft lavender, at most 42em wide.
- **Footer:** a hairline on top, soft lavender at 0.86rem: wordmark, the affiliation note and three links whose underline appears on hover.
- **Skip link:** lime with panel-coloured 700 text, moved on screen at the top left when focused.

### Lyric lines (signature)

- Any heading with class `line` waits at 50% opacity and is lit (opacity 1, 0.6s, `--ease`) only while it crosses the middle of the window. An IntersectionObserver with `rootMargin: -22% 0px -22% 0px` defines that as the middle 56% of the viewport height. The line dims again when it leaves.
- The class is on section headings, the three capability lines, the measured number and the closing line. Body copy, labels and controls are never dimmed.
- Without JavaScript, without IntersectionObserver, or under reduced motion, every line is lit.

### Headline and its translation (signature)

- The headline is two sentences, one per line. On load each is drawn at 50% white and a white copy is revealed over it from left to right (`clip-path`, 0.9s, `--ease`), the second sentence starting when the first ends. The white copy is a pseudo-element with empty alternative text, so the sentence is read once.
- The translation under it is lime and `aria-hidden`. Each of its two sentences lands as the matching headline sentence finishes: it rises 0.45em while a 6px blur clears, over 0.5s, at 0.7s and 1.6s.
- It then cycles through the other languages every 3.4s. The current pair moves up and fades (0.36s), the text and `lang` are swapped, and the next pair rises in.
- `scripts/build_site.py` writes the list into `data-echoes`: English, Japanese, Korean and Chinese in that order, without the page's own language and with one Chinese script per page. The first entry is in the HTML, so a translation shows without JavaScript.
- Cycling pauses while the tab is hidden and does not run under reduced motion.

### Conversation turns (signature)

- A turn is a speaker name (pink for the other person, lime for the visitor), the spoken line in white and its translation in lime under it. A `fine` note under the list says it is a sample.
- With motion on, the current turn is the one crossing the horizontal middle of the window (`rootMargin: -50% 0px -50% 0px`). It stays current until another turn reaches the middle. Its line fills from left to right (0.9s); its translation starts to land 0.45s into the fill and settles as the fill ends.
- Turns already spoken return to 50% white and keep their translation at 85% opacity. Turns not yet reached wait at 50% white with no translation.
- Without JavaScript or under reduced motion at load, every turn is white with its translation visible.

### Scrubber (signature)

- A 4px bar fixed to the bottom edge across the full width: a lavender track at 14% with a lime fill growing from the left. The fill is the scroll progress through the page.
- A CSS scroll timeline drives it where supported; elsewhere `app.js` sets `--played` on scroll and resize. It is `aria-hidden` and not interactive.

### Pointer (signature)

- It exists only when `(hover: hover) and (pointer: fine)` matches and motion is allowed. Only then is the system cursor hidden, on the page and on its links, buttons and summaries.
- An 8px lime dot sits at the exact pointer position. A 48px ring (1.5px lime) follows it, closing 20% of the remaining distance each frame.
- Three bars (3px by 13px) on the ring's lower arc scale with pointer speed: `beat = min(1, 0.25 + distance / 60)`, eased, drawn at 1, 1.6 and 0.7 times that value. At rest they sit at 0.25.
- Over a link, button or summary the ring grows to 72px; while pressed it shrinks to 38px; when the pointer leaves the window it fades out.
- `mix-blend-mode: difference` keeps it visible over both the ground and the lime controls.
- It responds to mouse input only, is `aria-hidden`, and is removed if the pointer stops being fine or reduced motion is turned on.

### Fallbacks

- **No JavaScript:** the `js` and `sing` classes are never set, so nothing is dimmed, clipped or hidden. The first translation shows under the headline, all turns show their translations, and a `<noscript>` rule shows all four screens. Menus and questions are native `<details>`.
- **No IntersectionObserver:** `js` is removed again and every line is lit.
- **Reduced motion at load:** `sing` is not set, so the headline and turns are plain white with translations visible. The translation does not cycle, the ground stands still, lines stay lit, the screen does not rise, smooth scrolling is off and the system pointer is kept.
- **Reduced motion turned on during a visit:** the cycling stops, the custom pointer is removed, the ground stops, lines stay lit, and the fills and waiting translations are switched off so every conversation line and translation is shown.
- **Forced colours:** the ground is hidden and lines and the headline use the system text colour at full strength.
- **Touch or coarse pointer:** the system pointer; no custom pointer.

### Named Rules

**The One Current Turn Rule.** In the sample conversation at most one turn is current, and once the first has reached the middle of the window exactly one is. Only the current turn fills, and its translation lands behind the fill, never before its line.

**The Enhancement Rule.** Nothing depends on scripting or motion to be read. An inline script in the head sets `js`, and sets `sing` only when motion is allowed at load; every dimmed, clipped or hidden state is scoped under those classes.

## Do's and Don'ts

### Do:

- **Do** keep every ground colour within The Dark Field Rule: white at 8.3:1 or more and 50% white at 3.07:1 or more.
- **Do** put a translation directly under the line it translates, in lime and smaller than the line.
- **Do** give a new section heading the `line` class so it is lit in the middle of the window, and keep it large and bold.
- **Do** scope every dimmed, clipped or hidden state under `.js` or `.js.sing`, so the page is complete without scripting and still under reduced motion.
- **Do** use the one easing, `--ease` (`cubic-bezier(0.16, 1, 0.3, 1)`), for fills, landings, rises and hover movement.
- **Do** write Korean first and translate from it; mark phrase boundaries with U+200B in Japanese and Chinese display lines, then rerun `scripts/make_site_fonts.py`.
- **Do** keep controls as pills or circles at least 44px tall.
- **Do** put a `fine` note directly under sample data and measured numbers.

### Don't:

- **Don't** use lime in the ground, as a section fill or as decoration (The Lime Carries Rule).
- **Don't** light more than one conversation turn at a time, or show a translation before its line has been spoken.
- **Don't** add shadows; separate surfaces by tone and hairlines.
- **Don't** add a second typeface or a weight other than 400 and 700.
- **Don't** dim body copy, labels or controls; only `line` headings, the headline and conversation lines wait.
- **Don't** show the custom pointer for touch, coarse pointers or reduced motion, and don't hide the system cursor unless the custom pointer is present.
- **Don't** use generated or stock imagery; screens come from the app (see Rasters).

## Rasters

- **App screens.** `native-console-*.png`, `native-subtitles-*.png`, `native-wrist-*.png` and `native-steamvr-dashboard-*.png` (en, ko, ja, zh) are copied by `scripts/build_site.py` from `docs/images`. The console is a native app capture. The caption, wrist menu and SteamVR dashboard panels are rendered by the app's own `export_headset_previews` test (`src/vr/tests.rs`) with sample conversations. The Traditional Chinese page uses the `zh` images and says so in its copy.
- **Generated at build.** `social.png` (1200 by 630) and `apple-touch-icon.png` (180 by 180) are generated by `scripts/build_site.py` from the brand assets in `docs/brand` (`logo-dark.png`, `icon-1024.png`) on the base violet-black. The text on `social.png` is set in Pretendard JP from `assets/fonts`.
- **Brand files.** `logo-dark.svg`, `logo-light.svg`, `icon.svg` and `icon.ico` are copied unchanged from `docs/brand` and `assets`.
- No generated or stock imagery is used.
