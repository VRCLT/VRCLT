# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

The landing page speaks first to VRChat users who meet people speaking another
language and cannot follow or answer them. They are usually on a Windows PC,
often inside a SteamVR headset, and many are Korean, Japanese, English or
Chinese speakers talking across those languages. Discord voice-chat users are a
secondary audience. (Confirmed by the maintainer on 2026-12-05.)

## Product Purpose

VRCLT is a Windows app that translates a conversation in both directions while
it happens. What you say into the microphone reaches the other person as
translated speech and as text in the VRChat chatbox. What they say is shown to
you as translated captions on the desktop and inside the headset. The site
succeeds when a visitor downloads the latest release; no other action is being
promoted.

## Positioning

- Both directions at once: your voice out, their words in as captions.
- Works inside VR: captions float in the headset, and a wrist menu and SteamVR
  dashboard change languages and settings without taking the headset off.
- You choose the translation engine and bring your own API key: Soniox
  (speaker-labeled captions), Gemini 4 Live Translate (usable within Google AI
  Studio's free tier), Qwen LiveTranslate or GPT (OpenAI Realtime).
- The app is open source under the MIT license.

## Operating Context

- Windows x64. SteamVR is needed only for in-headset captions and menus.
- Translated voice reaches VRChat or Discord through VB-CABLE; text mode and
  captions work without it.
- Translation is billed by the chosen provider; the app itself is free.
- From 2.1 the app installs new versions when it quits.

## Capabilities and Constraints

- The site is static and built by `scripts/build_site.py` from one template,
  one stylesheet and `content.json`, then published to `vrclt.github.io`.
- Five language versions: English, Korean, Japanese, Simplified Chinese and
  Traditional Chinese. Korean copy is written first; the other languages are
  translations of it (maintainer decision, 2026-12-05).
- No analytics, forms, external fonts or client-side API calls. Fonts are
  self-hosted subsets.
- Content must remain visible without JavaScript, and reduced-motion
  preferences are honored.
- The only promoted action is the download link to the latest GitHub release.

## Brand Commitments

- Name: VRCLT. Logo and icon assets live in `docs/brand/`.
- VRCLT is an independent project and is not affiliated with VRChat, Discord
  or Valve; the footer says so.
- Copy speaks politely. Korean uses the polite register (존댓말) in headlines as
  well as body text, and the translations follow it; the maintainer rejected casual
  banmal headlines on 2026-12-05.
- Visual direction requested for the redesign (maintainer's words, 2026-12-05):
  contest-grade, striking within two seconds, hard-working copy, one playful
  mouse pointer, more colorful yet with refined passages, a Gen-Z feel.
- The first redesign (a synced-lyrics screen) was rejected by the maintainer the
  same day as text-only, unclear about what the app does, and generic. The
  first screen must show the product at work, not only type.
- Chosen direction (maintainer, 2026-12-05, from three coded sketches): a
  risograph print. Two spot inks stand for the two languages.

## Evidence on Hand

- Real app renders with sample conversations in `docs/images/` (console,
  desktop captions, headset captions, wrist menu, SteamVR dashboard) in Korean,
  English, Japanese and Chinese.
- Measured in the 2.2.0 release notes: with Gemini 4 Live Translate the first
  translated words arrived about 1.9 seconds after speech began.
- There are no testimonials, user counts, press quotes or benchmarks against
  other products. Do not invent any.

## Product Principles

1. Show the conversation, not the settings: the product is two people
   understanding each other.
2. Say what it costs and what it needs before the download, not after.
3. Only real screens and measured numbers; sample data is labeled as such.
4. Every language version is a first-class page, even when translated.

## Accessibility & Inclusion

Keyboard-operable navigation, tabs and disclosures; visible focus; reduced
motion honored, including changes during a visit; all content readable with
JavaScript disabled.
