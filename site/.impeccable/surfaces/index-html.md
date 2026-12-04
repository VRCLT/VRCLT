---
version: 1
slug: "index-html"
primary_target: "index.html"
related_targets: []
---

# Surface brief: VRCLT landing page

Scope: the five-language landing page built from `site/index.html`. Visitor mode: Persuade.

Audience and job: VRChat users who cannot follow or answer people speaking another language. The page should leave them wanting to download the Windows app, and that is the only action it promotes.

Proof and content: real app renders with sample conversations; the measured 1.9 seconds to the first translated words with Gemini 4 Live Translate; four translation engines; MIT license; what it needs and what it costs, stated before the download.

Constraints: static build from one template; self-hosted fonts; no tracking or external requests; readable without JavaScript; reduced motion honored; Korean copy is written first and the other four languages translate it.

Memorable moment: the headline is being translated while you read it.

Unresolved: the Japanese and Chinese copy has not been reviewed by native speakers.

## Direction contract

THESIS: A conversation read like synced lyrics: the line being spoken lights up and its translation lands right under it. Refuses the dark gradient hero with a screenshot beside a headline.

OWN-WORLD: A drenched, slowly drifting colour field (deep violet ground with magenta, electric blue and lime). Very large bold lines: the current line is white, lines not being read are dimmed, translation lines are lime and smaller. Controls are player parts: a round play-style primary button, a scrubber, a lyrics-language selector, track rows.

STORY: The visitor watches a line get translated as it is sung, understands VRCLT does this to live voice in both directions, sees the real app screens, learns what it needs and costs, and downloads.

FIRST VIEWPORT: Full-bleed colour field. The headline is the current lyric line at display size, filling from left to right; under it the same line appears in another language, cycling through languages. Below: one sentence, then the download control with the requirements beside it. Top bar: wordmark, lyrics-language selector, GitHub. A scrubber along the bottom edge shows progress through the page.

FORM: The synced-lyrics screen of a music app; first on the second ordered list; seed:6320374feaab049a. Signature interaction: lines light up as they reach the reading position, and the pointer carries a small ring whose bars bounce with its speed. Motion grammar: left-to-right fills, lines rising with an exponential ease-out, a drifting ground.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
