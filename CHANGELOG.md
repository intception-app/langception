# Changelog

What each release changes, written for the people who use the app —
grouped under Features / Bug Fixes / Docs / Misc as applicable, not a
commit log. CI lifts a release's section verbatim onto its GitHub
Release (and appends the auto-generated commit list + Full Changelog
link under it); a release with no section here fails the release build.
See `docs/releasing.md` for the cut-a-release flow.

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
