---
name: VRCLT site
description: "Landing page for VRCLT, printed as a risograph sheet. Pink is the other person's language, blue is the visitor's, sunflower is the action, and black is type and keylines."
colors:
  pink: "#ff4f9a"
  blue: "#3566e8"
  sun: "#ffd21f"
  ink: "#1b1a1f"
  paper: "#f4efe3"
  soft: "#4b4658"
  screen: "#33343a"
  on-blue: "#ffffff"
typography:
  display:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "clamp(2.5rem, calc(100cqw / var(--fit)), 5.8rem)"
    fontWeight: 700
    lineHeight: 1.04
    letterSpacing: "-0.02em"
  headline:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "clamp(1.9rem, 1rem + 3.1vw, 3.4rem)"
    fontWeight: 700
    lineHeight: 1.14
    letterSpacing: "-0.03em"
  line:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "clamp(1.3rem, 5.3cqw, 3.1rem)"
    fontWeight: 700
    lineHeight: 1.22
    letterSpacing: "-0.03em"
  title:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "1.3rem"
    fontWeight: 700
    lineHeight: 1.35
    letterSpacing: "-0.02em"
  body:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "clamp(100%, 0.6rem + 0.45vw, 118.75%)"
    fontWeight: 400
    lineHeight: 1.68
  label:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "0.95rem"
    fontWeight: 700
  fine:
    fontFamily: "VRCLT Sans, Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif"
    fontSize: "0.82rem"
    fontWeight: 400
rounded:
  pill: "99rem"
  bubble: "clamp(1.4rem, 5.8cqw, 3.2rem)"
  button: "0.9rem"
  menu: "0.8rem"
  screen: "0.6rem"
  tab: "0.55rem"
  chip: "0.5rem"
  caption: "0.35rem"
spacing:
  gutter: "clamp(1rem, 4vw, 3.5rem)"
  section: "clamp(3rem, 8vw, 6rem)"
  column-gap: "4rem"
  row-gap: "2.5rem"
  control-gap: "0.8rem"
components:
  button-download:
    backgroundColor: "{colors.sun}"
    textColor: "{colors.ink}"
    rounded: "{rounded.button}"
    padding: "1.05rem 1.7rem"
  tab:
    textColor: "{colors.ink}"
    rounded: "{rounded.tab}"
    padding: "0.5rem 1.05rem"
  tab-hover:
    backgroundColor: "{colors.sun}"
  tab-selected:
    backgroundColor: "{colors.blue}"
    textColor: "{colors.on-blue}"
  route-chip:
    textColor: "{colors.ink}"
    typography: "{typography.label}"
    rounded: "{rounded.chip}"
    padding: "0.4rem 0.9rem"
  route-chip-first:
    backgroundColor: "{colors.blue}"
    textColor: "{colors.on-blue}"
  route-chip-last:
    backgroundColor: "{colors.pink}"
    textColor: "{colors.ink}"
  text-link:
    textColor: "{colors.ink}"
  language-select:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    typography: "{typography.label}"
    rounded: "{rounded.pill}"
    padding: "0.42rem 0.9rem"
  language-menu:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.menu}"
    padding: "0.4rem"
  language-menu-item:
    rounded: "{rounded.chip}"
    padding: "0.5rem 0.8rem"
  language-menu-item-hover:
    backgroundColor: "{colors.sun}"
  language-menu-item-current:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
  bubble-pink:
    backgroundColor: "{colors.pink}"
    textColor: "{colors.ink}"
    typography: "{typography.line}"
    rounded: "{rounded.bubble}"
    padding: "4cqw 5.4cqw 13cqw"
    width: "74%"
  bubble-blue:
    backgroundColor: "{colors.blue}"
    textColor: "{colors.on-blue}"
    typography: "{typography.line}"
    rounded: "{rounded.bubble}"
    padding: "9.6cqw 5.4cqw 4cqw"
    width: "71%"
  screen-plate:
    backgroundColor: "{colors.screen}"
    rounded: "{rounded.screen}"
  screen-label:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
    rounded: "{rounded.caption}"
    padding: "0.2rem 0.65rem"
  ribbon-blue:
    backgroundColor: "{colors.blue}"
    textColor: "{colors.on-blue}"
  ribbon-pink:
    backgroundColor: "{colors.pink}"
    textColor: "{colors.ink}"
  speed-band:
    backgroundColor: "{colors.sun}"
    textColor: "{colors.ink}"
    padding: "clamp(3.5rem, 9vw, 6.5rem) clamp(1rem, 4vw, 3.5rem)"
  step-spot:
    size: "5.2rem"
  engine-row:
    textColor: "{colors.ink}"
    padding: "1.05rem 0.6rem"
  engine-row-hover:
    backgroundColor: "{colors.sun}"
  question:
    textColor: "{colors.ink}"
    padding: "1.15rem 0.6rem"
  question-hover:
    backgroundColor: "{colors.sun}"
  skip-link:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
    rounded: "{rounded.chip}"
    padding: "0.6rem 1rem"
---

# Design System: VRCLT site

Source of truth: `styles.css`, `index.html`, `app.js` and `content.json` in this
directory. Token values live in the frontmatter above; the prose says where and
why each is used. The stylesheet's own custom properties are `--paper`, `--ink`,
`--soft`, `--pink`, `--blue`, `--sun`, `--screen`, `--line`, `--rule`, `--ease`,
`--gutter`, `--h2`, `--fit`, `--tooth` and `--wear`. Every other key in the
frontmatter (`on-blue`, and every `typography`, `rounded`, `spacing` and
`components` key except `gutter`) names a literal value from the stylesheet and
was assigned in this file.

## Overview

**Creative North Star: "Two Inks on One Sheet"**

The page is a risograph print. The ground is warm paper with a visible tooth, and four inks are printed on it. Each language is one spot ink: pink for the other person, blue for the visitor. A sentence is printed in one ink and its translation is printed over it in the other, and where the two plates overlap the inks mix into a violet that nobody picked. Sunflower is the ink of the action, which is the download and the highlights. Black is type and keylines.

What a print shop leaves behind is kept and put to work. A fill sits a hair off its keyline. Tone is carried by halftone dots, never by a blend. Ink is worn, so paper shows through every fill. Registration marks stand in the top corners of the sheet, and the footer ends with the colour bar of the four inks. Real app screens are tipped in over the print like photographs, each on a flat of ink that missed register.

The first screen shows the product at work. The pitch is on the left: the headline in black then blue, one sentence, and the download with what it needs. The printed sheet is on the right: two tags that flip the direction of a sample exchange, a pink speech bubble overprinted by a blue one under a halftone sun, and two real app screens.

Motion is the press running. A plate is laid in one pass from its side, a hair out of register, and then snaps into place. Further down, plates slide into register as they scroll into view. Hovering a control shakes its plates apart and pressing brings them into register. All of it sits behind one class on the root element, set only when motion is allowed. The page is complete with JavaScript off, and under reduced motion every layer stands still and in register.

There is one theme: light, on paper (`color-scheme: light`).

**Key Characteristics:**

- Warm paper with a tooth, printed in three spot inks and black.
- Ink has a meaning: pink is the other person's language, blue is the visitor's, sunflower is the action, black is type and keylines.
- Ink fills multiply, so an overlap makes its own colour.
- Halftone dots carry tone. No soft blend is ever visible.
- Printed controls: the black keyline stays put and the fill sits off register.
- No shadows. Depth is the order in which the plates were laid.
- One sans family in two weights; the headline is sized to its column, per language.
- Real app screens, tipped in at a slight angle on a flat of ink.
- With a mouse, the pointer is a sunflower ink spot that overprints what it crosses.
- Five languages from one template. Korean is written first, in a polite register.

## Colors

Warm paper, three spot inks and black. Colour is always ink: flat, worn, and mixed only by printing one plate over another.

### Primary

The two language inks.

- **Fluorescent Pink** (`pink`, #ff4f9a): the other person's language. It fills the bubble that holds their sentence, their end of each ribbon, the bar on the ruler where the translation arrives, and the last chip of the audio route. As a plain second colour it is the download's outer keyline, the underline of text links, every other section rule, the flat behind the caption screen, and the halftone that runs off the end of the headline. It is never a type colour.
- **Spot Blue** (`blue`, #3566e8): the visitor's language. It fills the bubble that holds the visitor's sentence or caption, their end of each ribbon, the bar on the ruler while they speak, and the first chip of the audio route. It is also the selected tag, the second sentence of the headline (the only blue type on the page), the focus ring, every other section rule, the default flat behind an app screen, the scrollbar thumb, and the underline of a text link on hover.

### Secondary

- **Sunflower** (`sun`, #ffd21f): the action. It is the fill of the download button and the highlighter under the two phrases of the pitch that say what the app does. It is also whatever the pointer is on: the highlight under a header link, the fill of a hovered tag, the pass across a hovered engine row or question, the hovered language in the menu, and the pointer's own ink spot. Its one large field is the flood behind the measured number. It also prints the halftone sun, text selection, and the browser's text-fragment highlight (at 55% opacity).

### Neutral

- **Key Black** (`ink`, #1b1a1f): type, keylines, the rules between rows, registration marks, the labels on tipped-in screens, the current language in the menu, the skip link, and one band of halftone dots under the sheet.
- **Warm Paper** (`paper`, #f4efe3): the ground, the language menu's surface, type on black labels, the gap inside the focus ring, the scrollbar track and the browser theme colour.
- **Soft Ink** (`soft`, #4b4658): secondary text only: fine-print notes, the requirements line, engine descriptions, the gallery caption and the footer note. It is not a fifth ink; it never fills a shape.
- **Screen Grey** (`screen`, #33343a): the ground behind an app screen while its image loads. Nothing else.
- **White on Blue** (`on-blue`, #ffffff): type and the ribbon arrow on blue ink, and the pointer's crosshair. It is a literal `#fff` in the stylesheet, not a custom property.

Ornaments that carry no meaning take the inks in colour-bar order. The three step numerals are pink, blue and sunflower. The four engine spots are pink, blue, sunflower and black. The colour bar in the footer reads PINK, BLUE, SUN, BLACK.

The wordmark (`logo-light.svg`) and the app screens keep their own colours. They are tipped in, not printed.

### Overprints

Ink fills are laid with `mix-blend-mode: multiply`, so an overlap is a third colour. Pink over blue gives a deep violet (about #35208c from the flat tokens) and sunflower over pink gives a red-orange (about #ff4113). Neither is a token and neither is written anywhere in the stylesheet.

Fills that lie straight on the paper (speech bubbles, halftones, the flats behind screens, the pointer's spot) also multiply with the paper and its tooth, so they sit a little darker and warmer than their token. Two groups are isolated (`isolation: isolate`) so their inks mix with each other only: the ribbons, and the ruler, whose bars would otherwise mix with the sunflower flood under them.

### Texture

- **Paper tooth** (`--tooth`): an inline SVG noise tile (320px) of faint dark specks, repeated over the paper ground on the root element.
- **Worn ink** (`--wear`): a second noise tile (320px) of paper-coloured specks. It is the background image of every ink fill: bubbles, the download's fill, tag and chip fills, ribbons, ruler bars, step and engine spots, the flats behind screens, the sunflower band and the colour bar.

### Where the ink values repeat

A token is not the only place its value is written. Changing an ink means changing all of these:

- the `:root` custom properties in `styles.css`;
- the flood colours of the three halftone filters at the top of `index.html`: `#tone-sun` (sunflower), `#tone-pink` (pink) and `#tone-ink` (black);
- the `theme-color` meta tag in `index.html` (paper);
- four literals in `styles.css`: the arrow between audio-route chips (black, inside a data URI), the text-fragment highlight (sunflower, as `rgb()`), the near-black of the `--tooth` specks and the paper colour of the `--wear` specks;
- the constants `PAPER`, `INK`, `PINK`, `BLUE` and `SUN` in `scripts/build_site.py`, which draws `social.png` and `apple-touch-icon.png`.

### Named Rules

**The Ink Meaning Rule.** Wherever speech is shown, pink is the other person's language and blue is the visitor's: in speech bubbles, ribbons, the ruler and the audio route. Sunflower is for the action and for what the pointer is on. Black is type and keylines. Where an ornament means nothing, the inks are used in colour-bar order: pink, blue, sunflower, black.

**The Overprint Rule.** Ink fills are laid with `mix-blend-mode: multiply` over the worn-ink texture, and overlaps are left to mix. The mixed colours are never authored as fills. A group that sits on a flood of ink, or needs its inks at full strength, is isolated so its plates mix only with each other.

**The Type on Ink Rule.** Black type goes on paper, pink and sunflower. White type goes on blue and nowhere else. Type on black is paper-coloured. Measured on the flat tokens: black on paper 15.07:1 (and paper on black the same), soft ink on paper 7.90:1, black on sunflower 11.93:1, black on pink 5.63:1, white on blue 4.98:1. Blue on paper is 4.34:1, so blue type is used at headline size only. Pink on paper is 2.68:1, so pink is never type.

## Typography

**Display Font:** VRCLT Sans (with Malgun Gothic, Yu Gothic UI, Microsoft YaHei, sans-serif)

**Body Font:** VRCLT Sans (same stack)

**Label/Mono Font:** none; labels use the same family

**Character:** One heavy sans, set large and tight for display and plain for reading. VRCLT Sans is Noto Sans CJK KR, subset by `scripts/make_site_fonts.py` to ASCII plus the characters in `content.json`, and self-hosted as two WOFF2 files (Regular 400, Bold 700) with `font-display: swap`; the bold file is preloaded. `font-synthesis: none`, so there is no faux bold or italic. A character missing from the subset falls back to a system font, so the script is rerun after a copy change.

### Hierarchy

- **Display** (700, `clamp(2.5rem, calc(100cqw / var(--fit)), 5.8rem)`, 1.04, -0.02em): the headline. Two sentences, each its own block, the first black and the second blue. It is sized to its column (The Fit Rule). At 46rem and below it is `clamp(1.7rem, calc(100cqw / var(--fit)), 4.3rem)`.
- **Headline** (700, `clamp(1.9rem, 1rem + 3.1vw, 3.4rem)` as `--h2`, 1.14, -0.03em): section headings.
- **Line** (700, `clamp(1.3rem, 5.3cqw, 3.1rem)`, 1.22, -0.03em): the sentence inside a speech bubble, sized to the sheet with container units.
- **Title** (700, 1.3rem, 1.35, -0.02em): step titles and the headset note. Close to it, all 700: the download label (1.3rem, 1.3), ribbon text (`clamp(1rem, 0.7rem + 1.3vw, 1.6rem)`, 1.35; 0.95rem at 46rem and below), engine names (`clamp(1.15rem, 0.9rem + 1vw, 1.6rem)`, 1.3, -0.02em) and questions (1.2rem).
- **Body** (400, root size, 1.68): paragraphs in black. The root size is `clamp(100%, 0.6rem + 0.45vw, 118.75%)`: 16px up to a window about 1420px wide, rising to 19px at about 2090px. Paragraphs are held to 26rem (the pitch sentence, at 1.14rem), 38rem (the two ribbon paragraphs, at 1.1rem) or 44rem (answers).
- **Label** (700, 0.95rem): header links, the language menu and audio-route chips. Smaller labels keep the weight: tags and the key link on an engine row 0.92rem, the speaker label in a bubble `clamp(0.8rem, 1.75cqw, 0.98rem)`, ruler labels 0.82rem (tabular figures for the seconds), labels on tipped-in screens 0.78rem.
- **Fine** (400, 0.82rem, soft ink): the notes beside sample data and under the measured number (black on the sunflower band). Near it, also soft ink: the requirements line 0.86rem, the footer 0.88rem, the gallery caption 0.9rem, engine descriptions 0.95rem.

Headings and bubble lines are balanced (`text-wrap: balance`) with strict line breaking. The headline and section headings carry a 0.012em stroke in their own colour, so display sizes gain a little ink as they do in print.

A section opens with its heading; no smaller label sits above a heading anywhere on the page. The only tracked capitals are the four ink names in the footer's colour bar (0.62rem, 700, 0.08em). They belong to that mark and are not a label style.

### Known gap

The display face is the bundled Bold with the thin stroke described above. A true heavy face would suit the print better (the surface brief names Noto Sans CJK Black, and a condensed heavy grotesque for English), but sourcing one means adding font files and has not been approved. The stroke is a stand-in for that face. It is recorded here as what is built, not as the intended display weight.

### Named Rules

**The Fit Rule.** The headline's size is the width of its column divided by `--fit`, the number of ems its longest line needs in that language. On wide screens a sentence may break once, at a word or phrase boundary: Korean 4.6, English 4.85, Chinese 5.3, Japanese 8.05 (in a wider column, 33rem against 27rem). At 46rem and below each sentence takes one line: Korean 7.8, English 7.5, Chinese 7.3, Japanese 12.2. Copy is polite in every language, so sentences are long; when a headline changes, measure `--fit` again for that language.

**The Phrase Boundary Rule.** Korean is the source copy and breaks between words (`word-break: keep-all`). Japanese and Chinese headings, bubble lines and ribbon text carry U+200B at phrase boundaries in `content.json` and are set `word-break: keep-all` with `overflow-wrap: anywhere`, so they break at those boundaries unless a phrase cannot fit. New display copy in those languages needs its boundaries marked.

## Layout

- **Wrap:** `min(100% - 2 × gutter, 83rem)`, centred. The gutter is `clamp(1rem, 4vw, 3.5rem)`. The page clips horizontal overflow, because halftones and tilted plates reach past their boxes.
- **Header:** in normal flow, not sticky, with 1.1rem above and below: wordmark, links pushed to the right at 1.75rem gaps, then the language menu. A registration mark stands in each top corner, outside the wrap.
- **Hero:** two columns, top-aligned, 2.5rem apart: the pitch (`minmax(0, 27rem)`, 33rem for Japanese) and the printed sheet in the rest. The sheet's sun rises above the sheet into the header, and its band of black dots runs below it.
- **Sections:** `clamp(3rem, 8vw, 6rem)` above and below is the base rhythm (up to 6.5rem on the sunflower band, 7rem on the close, 8rem under the ribbons). A section opens with a 0.2rem rule (`--rule`) across the wrap, alternating pink and blue down the page. The sunflower band is full-bleed and has no rule, and neither has the steps section that follows it.
- **Two-column sections:** app screens (23rem and the rest), engines (25rem and the rest) and the close (1.1fr and 1fr), with a 2.5rem row gap and a 4rem column gap. The narrow column holds the heading and text; the wide one holds screens or rows.
- **Ribbons:** two full-width articles `clamp(3.5rem, 8vw, 6rem)` apart. The second is mirrored: its heading and paragraph are right-aligned and its ribbon runs right to left.
- **Steps:** a heading row with the guide link at its far end, then three equal columns (2.5rem by 3rem gaps) 3rem below, then the audio route 3.5rem below that.
- **Footer:** wordmark, note and links in one row, with the colour bar on its own row beneath.
- **Container units:** the sheet and the closing exchange are size containers. Bubble geometry, the spacing of tipped-in screens and halftone sizes are in `cqw`, so a print scales as one piece.
- **At 64rem and below** (1024px): the hero, app screens, engines and close become one column; the pitch is held to 34rem; gallery tags wrap in a row; the closing text comes before its bubbles; the registration marks are removed.
- **At 46rem and below** (736px): the header keeps the wordmark, GitHub and the language menu; each headline sentence takes one line so the sheet starts in the first screen; bubbles widen to 90% and 88%; the two tipped-in screens stack, the wrist menu at 64% width on the right; steps become one column with the numeral on the left; the second ribbon article is left-aligned; an engine row's key link moves under its description; the footer stacks.

## Elevation & Depth

Flat. Nothing on the page casts a shadow. Depth is the order in which plates were laid, shown in three ways:

- **Overprint.** A later plate multiplies over an earlier one, so the overlap shows both.
- **Misregistration.** Two plates of one object sit slightly apart. A control's fill is 0.14rem to 0.17rem right and 0.12rem to 0.15rem below its keyline; the download's pink keyline is 0.44rem right and 0.42rem below; the flat of ink behind a screen is 0.34rem left and below (0.5rem in the gallery); the keyline circle of a step numeral is 0.5rem right and 0.45rem below its spot.
- **Tipping in.** App screens lie over the print at a small angle, with a black keyline.

Stacking order is short: pitch and tipped-in screens 3, the tags above the sheet 4, header and registration marks 6, the open language list 10, the skip link 30, the ink pointer 40. A printed control's fill sits at `z-index: -1`, so the control isolates itself (the download) or its group makes a stacking context (tags and route chips).

### Shadow Vocabulary

- **Focus ring** (`box-shadow: 0 0 0 0.3rem var(--paper), 0 0 0 0.5rem var(--blue)`): the only `box-shadow` in the stylesheet. It is not elevation. Printed controls use their outline as the keyline, so their focus ring is drawn this way instead: a 0.3rem gap of paper, then a 0.2rem blue ring.

### Named Rules

**The Register Rule.** Layers are separated by printing them out of register or over one another, never by shadow or blur. `box-shadow` is the focus ring on printed controls and nothing else.

## Shapes

- **Corners** are rounded, on a short scale: speech bubbles `clamp(1.4rem, 5.8cqw, 3.2rem)`, the download 0.9rem, the language list 0.8rem, app screens and their flats 0.6rem, tags 0.55rem, route chips, menu items and the skip link 0.5rem, labels on screens 0.35rem. Pills (99rem) are the language selector and the language tag inside a bubble.
- **Keylines** are black and 0.14rem wide (`--line`): control outlines, screen borders, the language menu, the rules between rows, and the ruler's baseline and ticks. Section rules are 0.2rem (`--rule`) in pink or blue. Registration marks are drawn at 0.09rem, and the language tag in a bubble has a 0.1rem outline in the bubble's type colour.
- **Circles:** step numerals (5.2rem), engine spots (1.5rem), registration marks (1.3rem, with a crosshair reaching 0.5rem past the circle), the halftone discs and the pointer's spot (7.4rem).
- **Clipped shapes:** a bubble's tail is a triangle below its lower edge; a ribbon has a 1.2rem notch at its start and a 1.8rem point at its end.
- **Tilt:** printed and tipped-in pieces are turned a little: bubbles -3deg (pink) and 2.2deg (blue), tipped-in screens -1.6deg and 3.6deg, the band of black dots -16deg, and every dot screen 28deg. Controls, rows and text outside bubbles are level.
- **Icons** are inline SVG line icons: stroke in the current colour, 1.6 wide, round caps and joins, no fill, 14px to 22px. The download arrow and the ribbon arrow are 2.4 wide and the plus on a question is 2.
- **Focus** is a 0.2rem blue ring 0.3rem outside the element (`outline` with `outline-offset`). Printed controls draw the same ring with `box-shadow`; see Elevation & Depth.

## Components

### Buttons

- **Download button:** the one promoted action, used twice: under the pitch and in the close. Rounded (0.9rem), padding 1.05rem by 1.7rem, a 22px download arrow and a 700 label at 1.3rem, 0.8rem apart.
- **Its plates:** the black keyline is the element's outline (0.14rem, drawn inside the edge) and never moves. The sunflower fill, with worn ink, is a pseudo-element printed 0.17rem right and 0.15rem down. A second keyline in pink is printed 0.44rem right and 0.42rem down.
- **Hover / Active:** hovering shakes the plates apart: the fill moves to 0.3rem and 0.26rem, the pink keyline to 0.62rem and 0.6rem (0.2s, `--ease`). Pressing brings both to 0 0, in register.
- **Focus:** the box-shadow ring; the keyline stays.
- **Under it:** the requirements line (0.86rem, soft ink) says what the app costs and needs before the click.
- **Text link:** black, 700, with a 14px arrow after the text (0.35rem gap) and a pink underline 0.16em thick, 0.28em below. The underline turns blue on hover (0.2s). Footer links use the same underline without the arrow.

### Chips

- **Tags** are the two direction tags above the sheet and the four screen tags in the gallery. They are tabs (`role="tab"`). Rounded (0.55rem), padding 0.5rem by 1.05rem, 700 at 0.92rem, black keyline as outline, no fill at rest.
- **Tag states:** the fill is a pseudo-element printed 0.14rem right and 0.12rem down. Hover prints it in sunflower and moves it to 0.25rem and 0.21rem. The selected tag is blue with a white label, and stays blue under the pointer. Focus is the box-shadow ring.
- **Tag behaviour:** roving `tabindex`; arrow keys, Home and End move and select. A link to a screen's panel (for example `#panel-wrist`) opens the gallery on that screen. With JavaScript off the tags are hidden and every panel is shown.
- **Route chips** show the path a translated voice takes and are not interactive. Same construction as a tag (0.5rem corners, padding 0.4rem by 0.9rem, 700 at 0.95rem). The first chip, the visitor's microphone, is blue with a white label. The last, VRChat or Discord, is pink. The chips between have no fill. Black arrows 2.4rem long join them, and the row wraps.
- **Language tag:** inside a bubble, the name of the language is a pill with a 0.1rem outline in the bubble's type colour, weight 400.

### Cards / Containers

The system has no cards. Its containers are these.

- **Screen plate:** a real app screen with a black keyline (0.14rem) and 0.6rem corners, on Screen Grey while it loads. Behind it lies a flat of ink the same size, with worn ink, multiplied, 0.34rem left and below. The flat is blue by default and pink behind the caption screen and behind every second gallery screen.
- **Tipped in (hero):** the caption screen and the wrist menu sit side by side (2.05fr and 1fr, 9cqw apart, bottoms aligned), turned -1.6deg and 3.6deg, the wrist menu raised 7cqw. Each has a black label above it (paper type, 700 at 0.78rem, 0.35rem corners) that names it and says it is an actual screen.
- **Gallery:** one screen at a time, centred and level, with the flat 0.5rem off. The console is held to 43rem and the wrist menu to 34rem. A caption, when there is one, is 0.9rem in soft ink, centred 1.4rem below. A fine-print note under the gallery says which screens these are and that the captions use a sample conversation. The gallery opens on the SteamVR dashboard.
- **Imagery:** the only images are the app's own screens, the brand marks and the two pictures the build draws from them. `scripts/build_site.py` copies the screens from `docs/images` (English, Korean, Japanese and Chinese; the Traditional Chinese page uses the Chinese set) and draws `social.png` and `apple-touch-icon.png` on paper with the same inks. It writes each image's origin into the PNG.
- **Sunflower band:** the full-bleed flood behind the measured number: the heading, the ruler, and a fine-print note in black.

### Navigation

- **Header links:** 700 at 0.95rem. On hover a sunflower highlighter stroke, 0.5em tall and low on the line, grows from the left (0.3s, `--ease`). An external link carries a 14px arrow.
- **Language menu:** a `<details>`. Its summary is a pill with a black keyline on paper: globe icon, language name, and a chevron that turns 180 degrees when open (0.25s). The list is a paper surface with a black keyline and 0.8rem corners, 0.4rem padding, at least 11rem wide, aligned to the right edge 0.6rem below. Items have 0.5rem corners; the hovered one is sunflower and the current language is black with paper type. It closes on an outside click and on Escape, which returns focus to the summary.
- **Skip link:** black with paper type, 700, 0.5rem corners. It moves on screen at the top left when focused.
- **Registration marks:** a 1.3rem circle and crosshair in each top corner, 1.1rem from the top and 0.75rem from the side, removed at 64rem and below.
- **Footer:** a blue rule above; the wordmark, the affiliation note in soft ink, three underlined links, and the colour bar: four 4.8rem swatches of worn ink labelled PINK, BLUE, SUN and BLACK.

### Speech bubbles (signature)

- **A turn** is two bubbles: a sentence, and its translation printed over it. The label line says who is speaking or what the visitor sees, followed by the language tag; the sentence is set in Line type.
- **Shape:** large rounded corners and a triangular tail below the lower edge. The pink tail is near the left and leans left; the blue tail is right of centre and leans right.
- **Placement belongs to the ink, not to the order of speech.** Pink is always the upper bubble (74% wide, turned -3deg, black type). Blue is always the lower one (71% wide, on the right, turned 2.2deg, white type) and is pulled up 8.6cqw over the pink. Each bubble has extra padding on the overlapping side (13cqw under the pink, 9.6cqw over the blue) so no sentence is overprinted.
- **Direction:** the two tags choose who speaks. When the visitor speaks, the blue bubble is printed first and the pink one lands over it; nothing changes place.
- **Cycling:** in the hero the other direction is printed every 6 seconds. Choosing a direction stops this for good. It waits while the sheet is hovered or focused, while the page is hidden, and under reduced motion.
- **The close** repeats one turn, pink then blue, under a halftone sun, beside the second download button.

### Ribbons

- A ribbon is a band in two halves: a voice goes in as one ink and comes out as the other. Text is 700 at `clamp(1rem, 0.7rem + 1.3vw, 1.6rem)`; each half is at least 3.6em tall.
- The halves overlap by 3.2rem and multiply, so the middle is violet. A white arrow (2.4rem) sits on the overlap.
- The start has a 1.2rem notch and the end a 1.8rem point. Going out, blue (the visitor's voice) runs left to right into pink. Coming in, the ribbon is mirrored: pink (their voice) on the right runs into blue (captions in the visitor's language) on the left, and its text is right-aligned.

### Ruler (signature)

- The one measured number is drawn as a ruler three seconds long: a black baseline with a tick every half second, and the labels 0, 1, 2 and 3 under it. The second labels are centred under their ticks; the last is right-aligned to the end.
- A blue bar (2.3rem tall) runs the full three seconds: the visitor speaking. A pink bar starts at 63.3% of the width, which is 1.9 seconds: the translation. They overlap by 1.1rem, in violet. A dashed black keyline marks 1.9 seconds, with its label beside it.
- Once 80% of the ruler is on screen it plays once in real time: the blue bar is drawn across in 3 seconds, and the pink starts at 1.9 seconds and takes 1.1. Until then, and where it cannot be observed, the ruler shows its finished state.
- The ruler is hidden from assistive technology; the heading states the number and the note under it says how it was measured.

### Steps

- An ordered list of three. Each numeral is a 5.2rem spot of worn ink (pink, blue, sunflower) holding the list's own number at 2.6rem (white on blue), with a black keyline circle of the same size printed 0.5rem right and 0.45rem down.
- Under it: a title, a paragraph and a text link. At 46rem and below the numeral sits to the left of its step.

### Rows

- **Engine rows:** full-width links. Each has a 1.5rem ink spot (pink, blue, sunflower, black), the engine's name, a line in soft ink saying what it is for, and a key link with an arrow at the right. Padding 1.05rem by 0.6rem.
- **Questions:** `<details>` rows. The question is 700 at 1.2rem with a plus icon that turns 45 degrees when open (0.3s, `--ease`); the answer is at most 44rem wide. Padding 1.15rem by 0.6rem.
- **Shared:** black keylines (0.14rem) separate rows, between rows only. On hover a pass of sunflower fills the row from the left (0.45s, `--ease`).

### Halftones (signature)

- A halftone is a square, multiplied onto the page, that prints dots in one ink. Inside it a soft radial gradient (solid to 38% of the radius, fading out at 96%) is crossed with a dot screen (0.72rem pitch, turned 28deg, blended with `overlay`). An SVG filter hardens the result and prints only the dots, in its flood colour, so whatever lies under the halftone still shows.
- Three filters are defined inline at the top of the template: `#tone-sun`, `#tone-pink` and `#tone-ink`. Their flood colours repeat `--sun`, `--pink` and `--ink`.
- Uses: the sun behind the sheet (56cqw wide) and behind the closing turn (52cqw); a pink disc that runs off the end of the headline (2.7em wide) and another at the lower left of the sheet (30cqw); one band of black dots under the tipped-in screens (62cqw, a straight band in place of a disc, 0.62rem pitch, turned -24deg).
- Halftones are decoration: hidden from assistive technology and transparent to the pointer.

### Pointer (signature)

- The pointer is the third ink. A sunflower spot (7.4rem), multiplied, trails the mouse and overprints what it crosses; it closes 16% of the remaining distance each frame. A white crosshair (1.6rem, 0.12rem lines) blended with `difference` sits at the exact position, so it shows on paper, on ink and on the dark app screens.
- Over a link, button or summary the spot shrinks to 46% (0.35s, `--ease`). When the mouse leaves the window both fade out (0.25s).
- It exists only when `(hover: hover) and (pointer: fine)` matches and motion is allowed, and it answers mouse input only. Only then is the system cursor hidden. It is removed if either condition stops holding.

### Printing (motion)

- **The gate:** an inline script in the head sets `js`, and sets `press` only when reduced motion is not requested. Every animation is scoped under `press`. `app.js` removes `press` if reduced motion is turned on during a visit.
- **A pass** (`pass`, 0.8s, `--ease`): the plate is wiped in from its left edge while held 0.9rem left and 0.5rem low, then snaps into register over the last 40%. The second plate of a pair uses `pass-over`: wiped in from the right, held 1.1rem right and 0.7rem high.
- **On load:** headline sentences at 0s and 0.12s; the first bubble at 0s and the second over it at 0.42s; the caption screen at 0.8s and the wrist menu over it at 0.95s. The visible gallery screen takes one pass.
- **On choosing** a direction or a screen, that panel's bubbles or plate are pressed again from the first frame.
- **On scroll** (`settle`, `settle-over`), where the browser supports view timelines: ribbon halves and the closing bubbles slide into register as they enter, the first plate from 1.8rem left and 1rem low, the second from 2.2rem right and 1.2rem high. They only move; they are never hidden.
- **Hover** shakes a control's plates apart (0.2s, `--ease`).
- **Easing:** `--ease` (`cubic-bezier(0.16, 1, 0.3, 1)`) for everything that moves by itself or under the pointer. Colour changes are a plain 0.2s. Real-time and scroll-tied motion is linear.

### Fallbacks

- **No JavaScript:** `js` and `press` are never set. Both directions of the sample exchange are shown and the tags are hidden; all four gallery screens are shown with a note. The language menu and the questions are native `<details>`.
- **Reduced motion at load:** `press` is not set, so nothing is wiped, slid or played. The directions do not cycle, the ruler shows its finished state, smooth scrolling is off and the system pointer is kept.
- **Reduced motion turned on during a visit:** `press` is removed, cycling stops and the ink pointer is removed.
- **No view timelines:** ribbons and the closing bubbles sit in register.
- **No IntersectionObserver:** the ruler stays in its finished state.
- **Touch or coarse pointer:** the system pointer; no ink pointer.

### Named Rules

**The Keyline Stays Rule.** On a printed control the black keyline is the element's own outline and does not move on hover, press or focus. Only the plates behind it move, and the label stays with the keyline. Because the outline is taken, focus is a ring drawn with `box-shadow` outside the keyline.

**The Same Place Rule.** Both directions of the sample exchange occupy the same cell of the sheet, and a bubble's place belongs to its ink. Flipping the direction changes which plate is printed first and what the labels say; nothing below it moves.

**The Press Rule.** Nothing depends on scripting or motion to be read. Load passes are stylesheet animations that finish by themselves, scroll-tied motion only moves plates, and the ruler shows its finished state until it plays. Content is hidden only behind the visitor's own controls: a tab panel that has not been chosen, or a closed disclosure. With JavaScript off every tab panel is shown.

## Do's and Don'ts

### Do:

- **Do** give each side of a conversation its ink wherever speech is shown: pink for the other person, blue for the visitor (The Ink Meaning Rule).
- **Do** lay ink fills with `mix-blend-mode: multiply` over the worn-ink texture (`--wear`), and let overlaps make the mixed colours.
- **Do** put black type on paper, pink and sunflower, white type on blue, and paper-coloured type on black.
- **Do** build a new control as a printed control: the keyline is the outline (`--line`, 0.14rem) and stays put; the fill is a pseudo-element printed 0.14rem right and 0.12rem down, sunflower on hover and blue when selected.
- **Do** carry tone with a halftone through one of the three filters (`#tone-sun`, `#tone-pink`, `#tone-ink`), one ink per halftone.
- **Do** change an ink everywhere its value is written: the stylesheet token, the filter's flood colour in the template, and the constants in `scripts/build_site.py` (see Where the ink values repeat).
- **Do** scope every animation under `press` and make the resting state the finished print, visible and in register.
- **Do** use `--ease` (`cubic-bezier(0.16, 1, 0.3, 1)`) for passes and hover movement, and linear timing for real-time and scroll-tied motion.
- **Do** write Korean first, in a polite register, and translate from it; mark phrase boundaries with U+200B in Japanese and Chinese display lines, rerun `scripts/make_site_fonts.py`, and measure `--fit` again when a headline changes.
- **Do** put a fine-print note (0.82rem) beside sample data and measured numbers.
- **Do** show the app with its own screens, tipped in on a flat of ink with a black keyline.

### Don't:

- **Don't** set type in pink, or in blue below headline size (The Type on Ink Rule).
- **Don't** author the mixed colours; violet and red-orange exist only where two inks overlap.
- **Don't** add a fifth ink; the colour bar in the footer lists the four that print this page.
- **Don't** show a soft blend. A gradient is either a hard-edged fill or the input of a halftone filter.
- **Don't** add shadows; `box-shadow` is the focus ring on printed controls and nothing else.
- **Don't** move a control's black keyline or its label on hover, press or focus; the plates behind them move.
- **Don't** make content wait, hidden, for a scroll position or a script; content is hidden only behind the visitor's own controls (tabs and disclosures).
- **Don't** show the ink pointer for touch, coarse pointers or reduced motion, and don't hide the system cursor unless the ink pointer is present.
- **Don't** use stock or AI-generated imagery; the images are the app's own screens, the brand marks and what the build draws from them.
