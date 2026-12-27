# Translation Packs are matched by normalized text ahead of the Translate Engine

A captured line is translated live by the selected Translate Engine, with one line of context. Small local models mistranslate idioms and spell names differently from one line to the next. For a story game the script is known ahead of time, so a line can be translated once, offline, with the whole scene as context and a locked name table. We decided to add a **Translation Pack**: a folder of pre-translated screen lines for one game, built outside the app. A Profile binds to one pack and, optionally, to one chapter of it. A captured block whose text equals a pack line is shown from the pack, before any engine call. Every other block goes to the engine as before. The pack folder format is owned by the `build-translation-pack` skill in `.agents/skills/`, and `.scratch/translation-packs/spec.md` holds the feature spec.

## Considered options

- **Import pack lines into the Glossary at load time.** No new lookup code, but `Glossary::lookup` matches trimmed text only, so a line break or a missing full stop would miss. `relevant_entries` would scan thousands of sentence-length entries per block, and fused reading injects every Glossary entry into the prompt. Rejected.
- **A TranslateEngine decorator that answers from the pack first.** No orchestrator change, but the one-shot pass batches several blocks into one request, and the fused path never calls the engine. Both would skip the pack. Rejected.
- **A peer of the Glossary inside the orchestrator.** The three places that already consult `Glossary::lookup` before the engine also consult the pack, and the existing `Via` and trace path carries the provenance. Chosen.
- **Fuzzy matching for OCR letter errors.** The prototype recovered 97 to 100 percent of eligible lines at 1 to 3 letter errors with zero wrong matches, but none of the 22 real captures had a letter error. Deferred to ticket 04 until real traces show the need.

## Consequences

- Lookup normalizes both sides: lower case, look-alike letters folded to Latin, and only a-z, 0-9, and a final punctuation class kept. Spacing, line breaks, quotes, and dashes never matter.
- A line may relax its final punctuation by size. A line under 3 letters never relaxes. A line under 3 words or 15 letters only trades a full stop for nothing. A question mark or exclamation mark is never relaxed away, so a dropped `?` sends the line to the engine.
- Priority is fixed: a Glossary whole-block pin, then a Translation Pack line, then the Translate Engine with its Translation Cache. A pack hit never reaches the engine or the cache.
- The Pack Glossary merges under the Glossary in force (pack, then global, then Profile). An app entry wins on conflict, and the merged Glossary feeds prompts in both Reading Modes.
- A pack line skips the engine, so it keeps the pack's own name spellings and gendered wording, whatever the app's Genderless Mode says. The validator in the skill guarantees that a pack line containing a Pack Glossary term carries that term's Thai, which lets a later change re-spell lines from the app's Glossary (ticket 04).
- A Profile's `translation_chapter` without `translation_pack` is a config error. A pack that is missing, fails to load, or was built for another Source Language is not: the loop start pushes a status warning, writes a log line, and translates without the pack.
- Packs live in `translation_packs` beside `config.toml`. Game text stays out of the app repository.
- The Translation Cache entry in `CONTEXT.md` now says it sits below the Translation Pack too.
