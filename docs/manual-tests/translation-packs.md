# Manual smoke checklist — Translation Packs (tickets 01 to 03 and 05)

The lookup rules, the config validation, the Glossary composition, and the Profile editor are covered by offline tests (`cargo test`, plus the scripted browser harness recipe `profiles-translation-pack.md` under `.zcode/skills/verify-langception/features/`). This checklist covers what only a real Windows session can show: a pack loading when the loop starts, a pack line replacing the overlay's translation, and the warning a user sees when a bound pack cannot load. Run once on a real machine.

## Setup

1. Build and run the app from the repo root with `cargo tauri dev`, or install a build that includes the feature.
2. Copy a pack into the app's packs folder. The folder is `translation_packs` beside `config.toml`, normally `%APPDATA%\langception\translation_packs\`. On the Profiles tab, **Open packs folder** reveals it.
3. Prepare a window that shows one line of the pack in plain English, in a large font. A text editor works. Keep the window's executable name at hand.
4. In Settings → Profiles, create a Profile for that executable, or use an existing one.

## Checklist

### Choosing a pack on a Profile

- [ ] **The pack lists**: the Profile's **Translation pack** select offers the copied pack by name.
- [ ] **Chapters list**: choosing the pack fills the **Chapter** select with the pack's chapters. With no pack chosen, the select is disabled.
- [ ] **Save and reopen**: choose a pack and a chapter, then save. Reopen Settings. Both selects show the saved choice. `config.toml` gains `translation_pack` and `translation_chapter` under the Profile's table.
- [ ] **A missing pack stays selected**: remove the pack folder from disk while the binding is saved, then reopen Settings. The select shows the pack id with "not found". Saving an unrelated change keeps the binding.

### Refreshing after files land

- [ ] **A late pack lists**: start the app with an empty packs folder and open Settings → Profiles. Copy a pack into the folder. Click the ↻ button beside the pack select. The pack select offers it.
- [ ] **The loop loads the pack on return**: bind the Profile to a pack id that is not on disk and start translation with the Profile's app in the foreground. The warning from "Missing pack" shows. Copy the pack into the folder, then switch back to the Profile's app. The overlay's blocks clear and come back, and the app log gains a `[loop] started` line containing `pack=<id> lines=<n>`. A pack line shows the pack's Thai.

### A pack line replaces the engine

- [ ] **Loop start names the pack**: start translation with the Profile's app in the foreground. The app log's `[loop] started` line contains `pack=<id>/<chapter> lines=<n>`.
- [ ] **Pack Thai shows**: show a line from the pack in the app's window. The overlay shows the pack's Thai. The Debug window's read trace says "translated · translation pack".
- [ ] **Layout noise still matches**: repeat with the same line split across two lines, with double spaces, and without the final full stop. The overlay shows the same Thai each time.
- [ ] **Anything else goes to the engine**: show a sentence that is not in the pack. The overlay shows an engine translation, and the read trace says "translated · engine" or "translated · cache".
- [ ] **A missing question mark does not match**: show a pack question without its `?`. The overlay shows an engine translation.
- [ ] **Chapter narrows the lookup**: bind the Profile to a chapter that does not hold the line. The overlay shows an engine translation.

### Priority rules

- [ ] **The Glossary wins**: add an app Glossary entry whose term equals a whole pack line. The overlay shows the Glossary's Thai, and the read trace says "translated · glossary".
- [ ] **Pack names reach the engine**: add a term to the pack's `glossary.json` and leave the app's Glossary without it. A sentence that contains the term, and is not in the pack, is translated by an LLM engine with the pack's spelling. Add the same term to the app's Glossary with a different spelling. The engine now uses the app's spelling.

### A pack that cannot load

- [ ] **Missing pack**: hand-edit `config.toml` so the Profile binds a pack id that is not on disk, then start the loop. The loop starts. The status warnings say the pack could not be loaded, and lines are translated by the engine. The app log has a `translation_pack` line that names the cause.
- [ ] **Broken line**: put one malformed line in a chapter file, then start the loop. The warning names the file and the line number.
- [ ] **Another Source Language**: bind a Profile that reads Japanese to a pack whose `pack.json` says `"source_lang": "en"`, then start the loop. The warning says the pack was skipped, and lines are translated by the engine.
- [ ] **Chapter without a pack**: hand-edit `config.toml` so a Profile has `translation_chapter` but no `translation_pack`, then restart the app. The config is refused with a message that names the Profile.
