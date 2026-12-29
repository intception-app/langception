# Langception verification map

This directory is the maintained source for verifying the user-facing behavior
of Langception's `ui/` surfaces. Read the index before driving the app, then
use the matching feature file as the recipe.

## Baseline preconditions

- Start the harness for the page under test:
  `node .zcode/skills/verify-langception/tools/harness.js <settings|index> <port>`
  and record the printed pid.
- Defaults are a fresh-config app: OCR engine `pp-ocrv6-tiny`, source `en`,
  target Thai, UI language `en`, Google default engine, no packs on disk,
  no zones, not running. Seed deviations with `window.__QA.respond` /
  `window.__QA.config` BEFORE the page action that reads them (most reads
  fire when a tab opens or on load — seed first, then act). The stub
  regenerates on every reload: re-seed AFTER reloading, BEFORE acting.
- Every instance is disposable: the stub holds all state in memory; a reload
  is a fresh config. Nothing touches `%APPDATA%\langception`.
- Never drive a real installed/dev Langception instance from this map.

## Driving conventions

- One harness port per run; concurrent runs take different ports.
- Prefer ids and `data-tab` attributes over coordinates or tab order.
- Assert on `window.__state()` and `window.__QA.invoked`, not on impressions;
  a claimed side effect must show its fired command and args.
- Drive user paths (clicks, typing). Backend events arrive via
  `window.__QA.emit(event, payload)` — that is the production boundary, not a
  shortcut around the UI.
- Switching UI language re-bakes rendered strings; re-read state after the
  switch instead of reusing pre-switch text.

## Proof and skip reporting

- Capture the user action and the resulting state, not only the final screen.
- UI proof: screenshot + the `__state()` output quoted in proof.md.
- Side-effect proof: the `__QA.invoked` entry (command + args) quoted.
- Record feature ID, page, port, and pid with every artifact in
  `.scratch/verify/<run-id>/`.
- Report an unreachable path with the attempted action and the unmet
  precondition. Do not report a skipped entry point as verified through a
  different path.

## Features

- [Settings shell](./settings-shell.md) — tab navigation, save bar dirty/save/discard, UI-language switch.
- [Profiles: Translation Pack and Chapter](./profiles-translation-pack.md) — pack list, the binding selects, the not-found option, chapter reset, discard, the ↻ that re-reads the folder.
- [Translation Packs: the catalog tab](./translation-pack-catalog.md) — the catalog read on first click, the four states, download, Retry, the catalog error, the empty state.
- [Engines & OCR](./engines-ocr.md) — translation pipeline selects, active pill, provider fields, test connection, cache clear.
- [Model packs](./model-packs.md) — OCR model pack download lifecycle and the pack panel rules.
- [Results window](./results-window.md) — translation entries, error banner, copy, empty state, footer, the Adjust button's place in the config bar.
