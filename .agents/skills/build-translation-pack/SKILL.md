---
name: build-translation-pack
description: Build a Langception Translation Pack, the pre-translated EN to TH dialogue lines the app looks up by OCR text, for one game. Pulls the transcript from its source, cleans it, locks the pack Glossary and cast, translates in story order, and writes pack.json + glossary.json + one JSONL per chapter that passes scripts/validate_pack.mjs. Publishes a finished pack to the pack repository's catalog (github.com/intception-app/translation-packs) with scripts/publish_pack.mjs. Use whenever the user asks to dig out, extract, scrape, pre-translate or rebuild game dialog for Langception, add a chapter or a game to an existing pack, or publish one, even when they do not say "pack".
---

# Build a translation pack

A pack folder is the only output. The app loads it and never edits it, so every rule below is about what the app's lookup can trust.

## Pack folder contract

```
<translation_packs>/<pack-id>/          one pack per game
  pack.json          manifest, see below
  glossary.json      the pack's own Glossary: flat object, source term -> Thai. Same shape as the app's Glossary JSON export.
  <chapter>.jsonl    one screen line per line, story order. One file per chapter; the file stem is the chapter id (ch-14, ch-14sp).
```

`pack.json`:

```json
{
  "schema": 1,
  "id": "reverse-1999",
  "name": "Reverse: 1999",
  "exe": "reverse1999.exe",
  "source_lang": "en",
  "target_lang": "th",
  "version": "1.0.0",
  "source": "https://uttu.merui.net/story/main/",
  "style": { "genderless": false },
  "cast": { "Vertin": "f", "Creius": "m" },
  "chapters": {
    "ch-14": { "title_en": "...", "title_th": "...", "subtitle_en": "...", "subtitle_th": "...", "game_version": "4.0", "source": "https://..." }
  }
}
```

- `id` equals the folder name. `exe` lets the app offer the pack for the matching Profile.
- `version` is `X.Y.Z`. Raise it before every publish that changes a file. Step 7 refuses the same version with other files.
- `cast` is speaker -> `m` or `f`, only for speakers whose gender is known. It keeps later chapters consistent.
- `chapters` holds what the app's chapter picker shows. Titles, never counts.
- `style.genderless` is `false` by default. Set it to `true` only when the user wants the pack to match the app's Genderless Mode.

Each JSONL line:

```json
{"en":"Ah, gotcha.","th":"อ๊ะ เจอแล้ว","speaker":"Lilya","type":"dialog","part":1}
```

- `en` and `th` are required and non-empty. `speaker` (the English speaker label, without quotes), `type` (`dialog`, `narration`, `screen_text`, `location`, `title`), `part` are optional context.
- One line is one screen page as the game shows it, exactly as the transcript lists it. Never merge or split transcript lines.
- Chapter and part titles are `title` lines, in place, so the app can translate a title card.
- No derived files. No counts in `pack.json`. The app globs `*.jsonl` and counts for itself.

## How the app uses a pack

The user picks one pack (and optionally one chapter). A captured line that matches a pack line is shown from the pack. Any other line goes to the selected Translate Engine, with the pack Glossary merged under the app's own Glossary (pack, then global, then Profile; the later wins).

Packs live in the `translation_packs` folder beside the app's `config.toml`. Settings → **Translation Packs** lists every pack the repo publishes, and downloads or updates the one the user picks. Copying a folder there by hand still works. Settings → Profiles → **Open packs folder** opens it. A pack that lands there while the app is open lists on the Profiles tab after the `↻` beside the pack select is pressed. The loop needs no refresh: it reads the pack from disk each time the Profile's app comes back to the front.

A pack line skips the engine, so its names and gender wording are whatever the pack says. Two guarantees keep that manageable:

- A line whose `en` contains a glossary term carries that term's Thai in `th` (the validator checks it). The app can therefore swap in a different spelling from its own Glossary.
- A speaker's lines use one gender's wording, matching `cast` (the validator checks it).

## Inputs

Ask only for what is missing, then proceed on these defaults:

| Input | Default |
|---|---|
| game id / folder | kebab-case of the game name, e.g. `reverse-1999` |
| exe | ask, it binds the pack to the app Profile |
| transcript source | the game's recipe below, or a path the user gives |
| Glossary | an existing pack `glossary.json` first. For a new term, use the user's app Glossary spelling when it has one, else decide once |
| `style.genderless` | `false` |
| chapters | the ones the user names |

## Steps

### 1. Fetch

One request per chapter. Cache the raw page under `sources/<slug>.html` in the scratch folder and never refetch a cached one. Report each chapter URL in the final report.

### 2. Extract

Split the transcript into ordered lines: speaker, text, type, part. Drop image, music, scene and UI rows. Decode HTML entities. Keep `...`, `—`, quotes and the final punctuation exactly as the source has them.

Fold homoglyphs: any Cyrillic, Greek or full-width letter inside English text becomes its Latin look-alike (`в`→`b`, `е`→`e`, `а`→`a`, `о`→`o`, `р`→`p`, `с`→`c`). A lowercase Cyrillic letter can stand for either case (`Su-02ве` is `Su-02Be` in the game), so confirm each folded word against the game's own spelling and fold both `en` and `th`. List every folded word in the report.

### 3. Glossary and cast, then stop for review

Collect every proper noun: speakers, names, places, items, factions, titles. For each, the Thai spelling is:

1. the pack's existing `glossary.json`, when the term is there. Never add a second spelling.
2. the user's app Glossary, when the term is there.
3. otherwise one new spelling, decided once, used everywhere.

Leave out terms that are also common words (`Dust` the character vs dust). Narrow a faction to its phrase (`the Doves`) when the bare word also names a bird.

Fill `cast` for every speaker you can place from the story. Leave out speakers you cannot place, and list them for the user.

Write `glossary.json`, show the user the Glossary and cast with a count of lines each entry touches, and wait for their approval before translating. A wrong name or gender here multiplies across the whole pack.

### 4. Translate

Translate part by part in story order, 40 to 60 lines per call, with the previous 3 lines passed as read-only context. Input is numbered JSON lines, output is the same lines with `th` filled, same count and order.

Rules for every line:

- Terms use `glossary.json` spellings exactly. A new term mid-chapter goes into `glossary.json` first.
- Gender follows the speaker. A speaker in `cast` keeps that gender's pronouns and particles across every line. A speaker with no cast entry (including `???`) stays neutral: ฉัน, no ครับ ค่ะ คะ.
- `style.genderless` true overrides the rule above: no ครับ ค่ะ คะ จ้า จ้ะ นะครับ นะคะ, and ฉัน for first person, never ผม หนู.
- Keep `?`, `…`, `—` and quotation marks from the source. Drop the statement full stop and the exclamation mark.
- Keep numerals as Arabic digits. Keep acronyms and codes (SPDM, Su-02Be) in Latin letters.
- Translate what the line does in its scene, not word by word. Idioms stay idioms (bark and bite keeps its dog).

### 5. Validate and fix

After every chunk:

```
node .agents/skills/build-translation-pack/scripts/validate_pack.mjs <pack-folder>
```

Fix every error by retranslating the listed lines. Clear every glossary and cast warning the same way, or explain in the report why it stays. The other warnings stay in the report for the user.

For a human proofread, `node .agents/skills/build-translation-pack/scripts/proof_pack.mjs <pack-folder>` writes a self-contained proof sheet (default the OS temp folder, `--out` to choose; never the pack folder): every line side-by-side EN | TH with speaker and cast badge, grouped game → chapter → part, searchable.

### 6. Report

Lines extracted, lines translated, Glossary entries, cast, homoglyphs folded, validator warnings still open, and the validator summary. List any transcript line you dropped and why.

### 7. Publish

The pack publishes into [intception-app/translation-packs](https://github.com/intception-app/translation-packs), the repository the app downloads packs from. The pack folder must live inside a clone of it, so the working copy in the app repository's `translation_packs/` is not where a publish runs. Copy the finished pack folder into the clone, then:

```
node <path-to-langception>/.agents/skills/build-translation-pack/scripts/publish_pack.mjs <pack-folder-in-the-packs-clone>
```

The script runs the validator again and stops on an error. It refuses the Langception app repository, so a pack cannot land in a catalog the app never reads. It writes `translation-pack-releases/<id>-<version>.zip` at the pack repository's root. It adds the pack's entry to `translation-pack-releases/catalog.json` with the SHA-256 and size of every file, the zip's size, and its download URL. With the same Node version, the same files give the same zip, so a second run changes no byte. Add `--dry-run` to see the report without writing anything.

Raise `version` before every publish that changes a file. The script refuses a version lower than the one in the catalog, and the same version with other files. It deletes the pack's older zips and keeps the one before, because the raw CDN serves the previous catalog for about 5 minutes.

Commit and push in the packs repository with the git commands the script prints. A player's app sees the pack the next time the Translation Packs tab reads the catalog, on its first click or on the `↻`.

## Adding a chapter to an existing pack

Read the pack's `glossary.json`, `cast` and `pack.json` first and reuse all three. Add one `<chapter>.jsonl`, one entry under `chapters`, and any new terms to `glossary.json`. Never rewrite the other chapter files.

Raise `version` in `pack.json`. A pack already in the catalog then publishes with step 7.

## Source recipe: UTTU wiki (Reverse: 1999)

- Index of chapters: `https://uttu.merui.net/story/main/` (slugs `chapter-0` … `chapter-15sp`).
- Transcript page: `https://uttu.merui.net/story/main/<slug>/en/`. One page embeds every part.
- The text sits in `<script type="text/plain" id="chaptersData">` as JSON: `chapters[]`, each with `title` and `content`, an HTML string.
- In `content`: `<b …>Speaker:</b> Text<br>` is `dialog`, `<i>Text</i>` is `narration`, `<div class="scene-row">…`, `<img …>` and `<div class="music-cue">…` are dropped. Split on `<br>`.
- The wiki hides some words behind Cyrillic look-alikes (`Su-02ве` for `Su-02Be`). Step 2 folds them.

## What the app does with a line (why the rules exist)

The app lowercases both sides, drops everything except a-z, 0-9 and the final punctuation class, then looks for an exact hit. Spacing, line breaks and a missing full stop never matter. A line only fails when its letters differ, so the English side must be the game's real text, not a paraphrase or a cleanup.
