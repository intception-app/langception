# Changelog

What each release changes, written for the people who use the app —
grouped under Features / Bug Fixes / Docs / Misc as applicable, not a
commit log. CI lifts a release's section verbatim onto its GitHub
Release (and appends the auto-generated commit list + Full Changelog
link under it); a release with no section here fails the release build.
See `docs/releasing.md` for the cut-a-release flow.

## v0.5.4

2026-12-31

**TL;DR — Translation Packs answer repeated lines in playthrough order,
and symbol-only captures no longer invite invented translations.**

### Downloads

| File | Size | What it is |
| --- | --- | --- |
| `Langception_0.5.4_x64-setup.exe` | ≈ 18 MB | Recommended — installs per-user, no admin prompt |
| `Langception_0.5.4_x64-portable.zip` | ≈ 24 MB | Run from a folder, nothing installs |
| `pp-ocrv6-small.zip` / `pp-ocrv6-medium.zip` / `pp-ocrv6-korean.zip` | ≈ 26 / 100 / 8 MB | OCR Model Packs — **you don't need to grab these by hand**; the app downloads the one a reading language needs, by itself (unchanged) |

### Bug Fixes

**A line a pack holds more than once now answers in playthrough order.**
When a Translation Pack carries the same English line several times —
the same words the game shows again later — every capture used to come
back as the first occurrence's Thai. Each capture now walks the key's
lines in pack order: the first hit takes the first Thai, the next hit
the next, past the last wrapping back to the first, so the same words
at a later point in the game reach their own translation. A candidate
whose line does not answer consumes nothing (a punctuation-relaxed
lookup still picks the cheapest line), and a fresh pack load — a loop
start, a chapter change — resets the sequence.

**Symbol-only lines pass through the prompts unchanged.** A captured
line that is only punctuation or symbols (`...`, `?!`, `***`) has
nothing to translate; the translation and fused prompts now say so
explicitly instead of inviting the engine to invent dialogue for it
(translation-prompt v4 → v5, fused-prompt v3 → v4).

### Docs

- The pack publish contract excludes `proof.json` working notes.

### Misc

- No new dependency.
- The translation-pack build/validate/publish/proof skills and scripts
  moved to the translation-packs repository, so one clone of that repo
  carries the whole pack lifecycle; this repo's docs point at the new
  home.
- The app verification skill (`verify-langception`) is now tracked in
  the repo, so a clone on another machine carries the verification
  workflow too.

## v0.5.3

2026-12-29

**TL;DR — One-shot Capture translates the whole dragged set as ONE
translation. A wrapped dialogue paragraph now comes back as one flowing
Thai passage with one entry in the Results Window, instead of one
separate translation per screen line.**

### Downloads

| File | Size | What it is |
| --- | --- | --- |
| `Langception_0.5.3_x64-setup.exe` | ≈ 18 MB | Recommended — installs per-user, no admin prompt |
| `Langception_0.5.3_x64-portable.zip` | ≈ 24 MB | Run from a folder, nothing installs |
| `pp-ocrv6-small.zip` / `pp-ocrv6-medium.zip` / `pp-ocrv6-korean.zip` | ≈ 26 / 100 / 8 MB | OCR Model Packs — **you don't need to grab these by hand**; the app downloads the one a reading language needs, by itself (unchanged) |

### Bug Fixes

**A One-shot Capture over a set of sentences now answers as one
translation.** The one-shot used to split its answer per screen line:
paragraph lines the OCR left unmerged each produced their own entry,
and when the engine's reply did not map back onto those lines one to
one, every line was re-requested in isolation — a wrapped sentence's
second half came back as a context-free fragment ("enormous pack." →
"ห่อขนาดใหญ่มาก"). The one-shot now joins everything it needs the
engine for into one request and shows one result covering the dragged
area, whatever leading the game uses and whatever shape the engine's
answer takes. Glossary pins and Translation Pack lines still answer
per line, exactly as written; Capture Zones are unchanged; and the
OCR merge rules that keep menu rows apart are untouched.

### Misc

- No new dependency. The one-shot pass shrinks by ~70 lines: the
  newline join, the reply-to-block mapping and the per-block fallback
  are deleted, not guarded.

## v0.5.2

2026-12-29

**TL;DR — Names that carry diacritics now survive OCR. A screen word
like Glyndŵr, read by the OCR as GlyndWr, finds its Translation Pack
and Glossary entry again — pinned translations fire on the words the
OCR flattens, not only on the ones it reads perfectly.**

### Downloads

| File | Size | What it is |
| --- | --- | --- |
| `Langception_0.5.2_x64-setup.exe` | 18.3 MB | Recommended — installs per-user, no admin prompt |
| `Langception_0.5.2_x64-portable.zip` | 24.1 MB | Run from a folder, nothing installs |
| `pp-ocrv6-small.zip` / `pp-ocrv6-medium.zip` / `pp-ocrv6-korean.zip` | 26.1 / 100.3 / 8.3 MB | OCR Model Packs — **you don't need to grab these by hand**; the app downloads the one a reading language needs, by itself (unchanged) |

### Bug Fixes

**A dropped diacritic no longer hides a match.** The OCR reads a
circumflexed Latin letter as its base letter — the screen says
"Glyndŵr", the capture arrives as "GlyndWr" — and neither match
surface could bridge that. The Glossary compared the two spellings
character-exact, and the pack line lookup turned ŵ into a word
separator, so the pack's "Glyndŵr" line indexed as "glynd r" while the
capture normalized to "glyndwr"; whole-block pins, in-sentence prompt
injection and full-line replacements all missed. Both sides now fold
Latin diacritics to base letters before comparing, so ŵ matches w and
é matches e wherever a captured line meets a pack term or a pack line.

Thai and Japanese terms keep matching exactly as before: the fold
covers only the Latin combining marks, so Thai tone marks and the
Japanese voiced/semi-voiced pairs (が / か, ぱ / は) stay distinct. The
editor also keeps storing an entry under the spelling you typed —
"Glyndŵr" still reads "Glyndŵr" in the list and in prompts; folding
happens only at match time.

## v0.5.1

2026-12-28

**TL;DR — Translation Packs are now downloaded from inside the app. A
new Settings tab lists every pack the maintainer published, shows what
is installed on this device, and installs, updates or re-downloads a
pack on one click — no more copying folders by hand.**

### Downloads

| File | Size | What it is |
| --- | --- | --- |
| `Langception_0.5.1_x64-setup.exe` | ≈ 17 MB | Recommended — installs per-user, no admin prompt |
| `Langception_0.5.1_x64-portable.zip` | ≈ 23 MB | Run from a folder, nothing installs |
| `pp-ocrv6-small.zip` / `pp-ocrv6-medium.zip` / `pp-ocrv6-korean.zip` | 24.9 / 95.7 / 8.0 MB | OCR Model Packs — **you don't need to grab these by hand**; the app downloads the one a reading language needs, by itself (unchanged from v0.3.0) |

### Features

**Settings → Translation Packs: the pack list, the states, the
buttons.** The tab lists every pack published to
[github.com/intception-app/translation-packs](https://github.com/intception-app/translation-packs),
the app's pack repository, and reads the list when you first open the
tab and whenever you press `↻` — launch makes no request.

- Every pack shows its version, its size and the game it targets, with
  the state on this device: **Not installed** with **Download**,
  **Update available** with **Update**, **Installed** with
  **Re-download**, or **On this device** for a pack you copied in by
  hand (that still works).
- An install verifies every file in the archive against a pinned
  SHA-256 before anything is written, through the same installer Model
  Packs use. A broken or tampered archive leaves your packs folder
  exactly as it was.
- A failed download shows its error under the row with a **Retry**,
  and the other rows keep working.
- When the pack list cannot be read, the tab says so and still lists
  the packs on disk.
- The tab follows the UI language, English and Thai.

### Bug Fixes

**The Model Pack progress bars on the Engines tab were invisible.**
The bar's fill is a `span`, and an inline element takes neither the
width nor the height its rule sets, so both bars drew an empty track
and measured 0 × 0. One CSS declaration (`display: block`) makes the
percent bar fill its track and the indeterminate bar animate again.

**A crashed Model Pack download leaves no temp file behind.** The
cleanup that removes a download's staging directory now removes a
stale staging file too, so a leftover from a killed download is swept
the next time a pack downloads.

### Docs

- `docs/translation-pack-catalog.md` holds the catalog contract, the
  publish steps and verify-a-publish. ADR-0010 and ADR-0011 record the
  hosting decisions.
- `docs/manual-tests/translation-packs.md` gains "Downloading from the
  catalog", the checklist for the new tab in a real session.
- Packs are published with `publish_pack.mjs` into the pack
  repository; the `build-translation-pack` skill documents the flow.

### Misc

- No new runtime dependency. `sha2` and `zip` join the shell's
  dev-dependencies for its tests.
- The publish script refuses a Windows-reserved folder name (`con`,
  `nul`, …) as a pack id.
- The first published pack is **Reverse: 1999 1.0.0**, live on the pack
  repository; the app reads its catalog from `main` through the raw
  URLs, the route the Update Check already uses.

## v0.5.0

2026-12-28

**TL;DR — Translation Packs: pre-translated game dialogue that the app
looks up before the Translate Engine. Bind a Profile to a pack and its
lines show instantly, with no engine call, while everything else still
goes to your engine. The Results Window's Adjust button also moves in
next to New Zone.**

### Downloads

| File | Size | What it is |
| --- | --- | --- |
| `Langception_0.5.0_x64-setup.exe` | ≈ 17 MB | Recommended — installs per-user, no admin prompt |
| `Langception_0.5.0_x64-portable.zip` | ≈ 23 MB | Run from a folder, nothing installs |
| `pp-ocrv6-small.zip` / `pp-ocrv6-medium.zip` / `pp-ocrv6-korean.zip` | 24.9 / 95.7 / 8.0 MB | OCR Model Packs — **you don't need to grab these by hand**; the app downloads the one a reading language needs, by itself (unchanged from v0.3.0) |

### Features

**Translation Packs — lines you pre-translated are shown as written.**
Every captured line used to be translated live by the selected engine
with one line of context, so small local models wobbled on idioms and
spelled names differently from line to line, and cloud engines cost
requests. A Translation Pack is a folder of pre-translated screen lines
for one game, built outside the app and looked up before any engine:

- Settings → Profiles gains a **Translation pack** select and a
  **Chapter** select on every Profile, an **Open packs folder** button,
  and a `↻` beside the pack select that reads the folder again.
- A captured line that matches a pack line is shown from the pack,
  instantly and the same way every time. It never reaches the engine
  or the Translation Cache.
- Matching forgives the screen: letter case, spacing, line breaks,
  quotes, dashes, a missing full stop and look-alike letters never
  matter. A dropped `?` or `!` is not forgiven — that line goes to the
  engine.
- A line that is not in the pack goes to your selected Translate
  Engine exactly as before, with the pack's own Glossary merged under
  yours: its names reach the engine for terms your Glossary lacks, and
  your spelling wins where both have one.
- The order is fixed: a whole-line pin in your Glossary, then the
  Translation Pack, then the Translate Engine.
- Pick a chapter to narrow the lookup to the part you are playing.
- A pack line skips the engine, so it keeps the pack's own name
  spellings and gendered wording, whatever Genderless Mode says.
- Packs live in `translation_packs` beside `config.toml` — normally
  `%APPDATA%\langception\translation_packs\`. **Open packs folder**
  opens it. The list loads the first time the Profiles tab opens, so
  press `↻` after dropping a pack in. The running translation needs no
  refresh: it reads the pack from disk each time it starts — and it
  restarts whenever the Profile's app comes back to the front.
- Honest states here too: a pack that is missing, fails to load, or
  was built for another Source Language is reported in the status
  warnings and the app log, and translation continues through the
  engine. The Debug window's read trace says "translated · translation
  pack".
- Packs are built outside the app. The folder format lives in this
  repo: `.agents/skills/build-translation-pack/SKILL.md`, with the
  validator a pack must pass.

**The Results Window's Adjust button sits with the zone controls.** It
moves from the window header to the config bar, right after New Zone —
Zones mode reads New Zone, Adjust, Hide. Same button and shortcut; only
its place changes.

### Bug Fixes

None — everything in this release is new functionality or docs. A
Profile with no pack behaves exactly as before, and its saved settings
are unchanged.

### Docs

- README lists the feature and where packs live.
- `docs/manual-tests/translation-packs.md` is the checklist for a real
  Windows session: a pack loading when translation starts, a pack line
  on the overlay, and the warning for a pack that cannot load.
- ADR-0009 records the design and the options it turned down.
- The `build-translation-pack` skill holds the pack folder contract and
  `scripts/validate_pack.mjs`.

### Misc

- One new dependency, `unicode-normalization`.
- Every new string exists in the English and the Thai UI.
- The Results Window's config bar now wraps below about 670 px wide,
  where it wrapped below about 585 px, because its action group is
  86 px wider.
- Deferred until real captures show the need: forgiving OCR letter
  errors, recognizing the start of a longer known line, and re-spelling
  pack lines from your own Glossary.

## v0.4.1

2026-12-26

**TL;DR — two fixes for small local models: reasoning models no longer
error as "empty response", and translations no longer arrive wrapped in
the model's safety-refusal text. Clear the Translation Cache once after
updating (details below).**

### Downloads

| File | Size | What it is |
| --- | --- | --- |
| `Langception_0.4.1_x64-setup.exe` | ≈ 17 MB | Recommended — installs per-user, no admin prompt |
| `Langception_0.4.1_x64-portable.zip` | ≈ 23 MB | Run from a folder, nothing installs |
| `pp-ocrv6-small.zip` / `pp-ocrv6-medium.zip` / `pp-ocrv6-korean.zip` | 24.9 / 95.7 / 8.0 MB | OCR Model Packs — **you don't need to grab these by hand**; the app downloads the one a reading language needs, by itself (unchanged from v0.3.0) |

### Bug Fixes

**Reasoning models work again.** Models that think out loud before
answering — LM Studio moves that thinking into a separate reasoning
field and closes the reply with an empty answer — used to fail with
"the response contained no text" even though the model had answered.
Langception now reads the model's answer wherever the server put it: a
normal answer still wins, and the thinking is only used when it is all
the model wrote.

**Translations no longer arrive wrapped in the model's safety refusal.**
Small local models sometimes read game dialogue that addresses a
character ("Be there in a flash, Kapitan.") as a request aimed at the
model itself, and replied with a refusal paragraph plus the translation
buried at the end — all of it shown as the translation. The prompt now
says up front that screen text is material to translate, never a request
to the model, and that translating addressed dialogue is the job, not
role-play.

**Clear the Translation Cache once after updating** — Settings → Engines
& OCR → Clear translation cache. Lines translated before this release
keep their stored answer, including any refusal, until you clear it: the
cache deliberately keeps serving what a text first received.

## v0.4.0

2026-12-24

**TL;DR — five QA fixes: manga bubbles now translate as one block, text
over animations finally translates, busy backgrounds stop burning the
loop, Auto Colors goes readable or falls back to your colors, and the
Placement setting stops pretending.**

### Downloads

| File | Size | What it is |
| --- | --- | --- |
| `Langception_0.4.0_x64-setup.exe` | ≈ 17 MB | Recommended — installs per-user, no admin prompt |
| `Langception_0.4.0_x64-portable.zip` | ≈ 23 MB | Run from a folder, nothing installs |
| `pp-ocrv6-small.zip` / `pp-ocrv6-medium.zip` / `pp-ocrv6-korean.zip` | 24.9 / 95.7 / 8.0 MB | OCR Model Packs — **you don't need to grab these by hand**; the app downloads the one a reading language needs, by itself (unchanged from v0.3.0) |

### Features

**Vertical-text manga bubbles read as one block.** Japanese manga runs
tategaki: a bubble's lines are tall narrow columns side by side, and
every column used to become its own Text Block — translated separately,
context-free, shown as per-line pills. A bubble's columns now merge into
one Text Block (furigana columns join, close side-by-side bubbles stay
separate, evenly spaced menu rows and two-column pages are untouched),
so a bubble translates once, with its full text in reading order, and
shows as one pill.

### Bug Fixes

**Placement tells the truth now.** The setting only ever worked with
Background Cover Source off: with the pill background on, the overlay
always drew Over the original (documented precedence) while the select
looked active. The select now greys out under exactly that condition,
with the precedence stated in its tooltip, and your stored choice
survives toggling. To place text Below or Beside, untick Background
Cover Source.

**Auto Colors never ships an unreadable pair.** The 4.5:1 contrast floor
existed but measured the raw sampled pill color, while the pill renders
semi-transparent over the scene — some scenes rendered as low as 3.7:1.
The floor now covers what you actually read against at every opacity,
and a sample that cannot clear it falls back to your manual colors
instead of quietly nudging a channel. Busy scenes will use manual colors
more often; manual is always readable.

**Text over an animating background translates.** A Text Block had to
hold its pixels stable for 250 ms before translating, but its
fingerprint covers the whole box including the animated pixels around
the glyphs — so new text over animation waited forever. Two consecutive
OCR reads of identical text now fire the translation despite the pixel
churn, exactly once, with the Debug Log naming the path.

**Busy backgrounds stop pinning the loop.** Any animation flipped the
frame checksum every pass, so every zone ran full OCR four times per
second indefinitely. The loop now holds full cadence for a brief burst,
then stretches under sustained animation down to one read per two
seconds, and snaps back the moment the screen goes quiet. Unchanged text
is still never re-translated.

### Misc

- Trade-off made explicit: genuinely new text appearing over an
  already-running animation waits up to ~4 s to first translate
  (detection plus one confirming read at the stretched cadence). Constant
  text riding along with the animation lands inside the full-cadence
  burst, and static screens are unchanged.

## v0.3.0

2026-11-27

**TL;DR — Langception installs ~88% smaller now: the offline OCR engine
ships with the app only for what you need, and the rest downloads on
demand. The Settings window got a full redesign too.**

### Downloads

| File | Size | What it is |
| --- | --- | --- |
| `Langception_0.3.0_x64-setup.exe` | 17.3 MB | Recommended — installs per-user, no admin prompt |
| `Langception_0.3.0_x64-portable.zip` | 22.7 MB | Run from a folder, nothing installs |
| `pp-ocrv6-small.zip` / `pp-ocrv6-medium.zip` / `pp-ocrv6-korean.zip` | 24.9 / 95.7 / 8.0 MB | OCR Model Packs — **you don't need to grab these by hand**; the app downloads the one a reading language needs, by itself |

### Features

**OCR Model Packs — download only the languages you read.** Earlier
releases carried every offline OCR model in the installer (~143 MB);
v0.3.0 ships the Tiny tier built in and fetches the larger sets only
when a selection needs them:

- Pick a reading language whose pack isn't on disk and the app downloads
  it straight from this release, with live progress and a working Cancel.
- Packs live like app data — a `models/` folder next to the exe for the
  portable zip, `%LOCALAPPDATA%\langception\models` for the installer —
  survive app updates, and are removable any time via
  **Delete unused packs** in Settings → Engines & OCR.
- Honest states everywhere: not downloaded / downloading N% / download
  failed (Retry) / ready / update pending. While a required pack is
  missing, captures wait in a loading state — the app never silently
  falls back to Windows OCR and never pretends to read.
- Packs are shared: switching languages reuses what is already on disk
  (the Korean set, for one, downloads once across tiers).

**A redesigned Settings window.** The new look covers the whole window —
darker obsidian theme, every page opening with a title + one-line
description, toasts bottom-right — with the Engines & OCR tab fully
rebuilt: a `Ctrl+K` settings search in the titlebar that filters every
card, a live "Active: …" pill showing the saved OCR + translation pair,
a Translation Pipeline card with an OCR → translate → fallback
breadcrumb, provider cards that expand in place (the selected
translation engine's card is the open one), the Model Pack manager
nested inside it, and an About page led by a proper hero with the
version chip in the sidebar.

### Bug Fixes

None — everything in this release is new functionality, docs, or
packaging. Existing settings carry over untouched (the config schema
did not change).

### Docs

- README and the portable zip's README rewritten around the Model Pack
  flow: what ships with the app, what downloads, where it lives, how to
  clean it up.
- Manual test guides updated: 31 (bundle verification) and 32 (OCR
  engine options) now walk the full pack flow; a new 71 covers the
  Settings redesign.
- ADR-0008 records the trade honestly: the worst case (every pack
  installed) moves the megabytes out of the installer rather than
  shrinking them.

### Misc

- One run of `packaging/fetch-pp-ocrv6.ps1` now produces the shipped
  bundle, the models manifest, and all three pack archives from the
  same SHA-256-verified bytes; the release workflow builds and attaches
  all five artifacts to the GitHub Release.
- Release notes live in this file from now on — CI lifts the tagged
  section onto the release.
