---
version: 1
slug: "index-html"
primary_target: "index.html"
related_targets: []
---

# Surface brief: VRCLT landing page

Scope: the five-language landing page built from `site/index.html`. Visitor mode: Persuade.

Audience and job: VRChat users who cannot follow or answer people speaking another language. The page should leave them wanting to download the Windows app, and that is the only action it promotes.

Proof and content: a sample conversation printed in both directions; real app renders (headset captions, wrist menu, SteamVR dashboard, console); the measured 1.9 seconds to the first translated words with Gemini 4 Live Translate; four translation engines and what each is for; MIT license; what it needs and what it costs, stated before the download.

Constraints: static build from one template; self-hosted fonts; no tracking or external requests; readable without JavaScript; reduced motion honored; Korean copy is written first, in a polite register, and the other four languages translate it.

Memorable moment: a sentence printed in pink, and its translation landing over it in blue.

History: the maintainer rejected the first redesign (a synced-lyrics screen) on 2026-12-05 as text-only, unclear about what the app does and generic, then chose this direction from three coded first-viewport sketches. The chosen sketch is kept at `.impeccable/mocks/decision/riso.png`; its two large fields of black dots were a rendering accident and are not part of the direction.

Unresolved:
- The display face is the bundled Noto Sans CJK Bold with a thin same-colour stroke. A true heavy face (Noto Sans CJK Black, and a condensed heavy grotesque for English) would suit the world better; sourcing one means adding font files and has not been approved.
- The console render in the gallery is from version 2.1 (its Gemini card reads "3.5 Live Translate") and shows the app idle, so the gallery opens on the SteamVR dashboard instead. New captures need the app run with a translation engine.
- The headset caption render uses its own sample lines, not the sentences in the speech bubbles.
- The Japanese and Chinese copy has not been reviewed by native speakers. Safari and Firefox have not been checked.

## Direction contract

THESIS: Two languages are two spot inks on one sheet. A sentence is printed in one ink and its translation overprints it in the other. Refuses the dark gradient hero with a screenshot beside a headline.

OWN-WORLD: Warm toothy paper; fluorescent pink for the other person's language, blue for yours, sunflower yellow for the action, black for type and keylines. Inks multiply where they overlap and halftone screens carry tone. Controls are printed: the keyline stays put and the fill sits a hair off it (sunflower on the download, with a second keyline in pink further off; blue on the selected tag). Section rules are printed in pink and blue; registration marks and a labelled ink bar stay in the margins.

STORY: The visitor sees someone's sentence printed in pink and their own-language caption land over it in blue, flips the direction, sees the real app screens tipped in like photographs, learns what the app needs and costs, and downloads.

FIRST VIEWPORT: Left: the headline stacked in heavy lines, black then blue, with a pink halftone running from its last line across to the sheet; one sentence; the download with the requirements under it. Right: two tags that flip the direction and the note that this is a sample; a large pink speech bubble overprinted by a blue one under a halftone sun; two real app screens tipped in below, inside the fold at 1440 by 900. Top: wordmark, links, language menu.

FORM: Risograph-textured web system; first dealt challenger of the bolder hand, chosen by the maintainer from a coded sketch; seed:6320374feaab049a. Signature interaction: the pointer is the third ink, a yellow spot that overprints whatever it crosses, with a crosshair that inverts what is under it. Motion grammar: a plate is laid in one pass from its side, a hair out of register, then snaps into place; further down plates slide into register with the scroll; the ruler under the measured number is spoken in real time; hover shakes a control's plates apart; reduced motion locks every layer in register.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
