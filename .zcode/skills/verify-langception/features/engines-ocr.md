# Engines & OCR

The Settings → Engines & OCR page: the translation pipeline selects (default
engine, OCR engine, reading mode), the live "Active" pipeline pill, the
per-provider configuration cards (Azure, Gemini, OpenAI-compatible, LM
Studio) with their key/model/temperature fields, the engine Test button, and
translation-cache maintenance. Model-pack UI has its own map file.

## Sub-features

- `pipeline` — the three pipeline selects render from `get_engines`; a save fires `set_engines` with the full engines payload.
- `active-pill` — the emerald "Active: {ocr} + {engine}" pill reflects the SAVED snapshot (not unsaved selects), including data-short OCR names.
- `provider-cards` — each provider card opens/closes (accordion), shows its fields; Google renders as the always-open keyless default card.
- `test-engine` — the Test button fires `test_engine` and renders the result or error as a toast/note.
- `cache-clear` — "clear saved translations" asks for confirmation (`dialog.ask`), fires `clear_translation_cache` when confirmed, and does nothing when declined.

## How to get to it (user POV)

- Settings window → sidebar → Engines & OCR. That is the only entry point.

## Driving it with the browser harness

Preconditions: harness on `settings`; click `[data-tab="engines"]` to load
page data (`get_engines` fires at tab open).

- Pipeline render: `__state().ocrValue === "pp-ocrv6-tiny"` and
  `enginesPill` reads the saved pair (default seed: "pp-ocrv6-tiny + google").
- Pill vs save bar: change `#engines-ocr` to another option WITHOUT saving →
  pill unchanged (still the saved pair), save bar visible. Save → pill
  updates to the new pair. This asymmetry is required behavior.
- Provider accordion: click a provider card header → its fields become
  visible and the card gets the open styling; only the clicked card is open
  (Google's default card stays open and has no toggle).
- Fill a provider: type into `#engines-gemini-key`, pick a model, Save all →
  `__QA.invoked` contains `set_engines` whose args carry
  `engines.gemini.apiKey`/`model` — quote them in the proof.
- Test: click the Gemini card's test control with `test_engine` seeded to
  resolve → success note renders; seed it to reject → error note/toast.
- Cache clear: seed `__QA.askAnswer = false`, click the cache-clear control
  → NO `clear_translation_cache` in `__QA.invoked`. Seed
  `__QA.askAnswer = true`, click again → command fires once.

## Gotchas

- Tab click IS the query: seed `respond.get_engines` before opening the tab;
  after changing the seed, reload or re-enter the tab.
- `test_engine` is a real command capture — the default stub resolves it to
  `null`; seed a meaningful value or you are proving only that the button
  fires.
- The pill never parses option label prose — it uses `data-short`
  attributes; if you seed custom engines, keep labels distinct from shorts.
- The pack panel below the pipeline select is `model-packs.md` territory;
  its visibility depends on the OCR engine + disk state + `managed` flag in
  `get_pack_states` (Windows OCR + nothing on disk, or `managed: false`
  no-manifest builds, hide the whole panel — the cache-clear row stays
  outside it and reachable either way).
