---
name: verify-langception
description: Drive the real Langception UI through a stubbed-Tauri browser harness to prove user-facing behavior — launch, doctor check, per-feature recipes under features/, evidence capture, and cleanup. Use before claiming any ui/ behavior (settings pages, results window) works, for regression proofs on those surfaces, and whenever an agent must show a change works the way a user would see it.
---

# Verify Langception

What this verifies: the real static pages in `ui/` (`settings.html`, `index.html`,
`picker.html`, `overlay.html`) driven in a normal browser with `__TAURI__` stubbed
out. The Tauri IPC boundary is a real production boundary, so stubbing it is the
only mock in play — everything behind it (i18n, DOM state machines, save flow,
event handling) is the genuine shipped code, re-read from disk on every request.

The real desktop app (`cargo tauri dev`) is NOT this skill's path: it needs a
display, registers global hotkeys, runs a tray shell, and reads the user's real
`%APPDATA%\langception\config.toml`. Never drive an installed or dev instance
alongside the user's own running app — refusing to double-drive beats corrupting
their config. Use `cargo tauri dev` only for manual smoke by a human.

## Launch

```
node .zcode/skills/verify-langception/tools/harness.js settings 8645
```

- First arg is the ui page (`settings`, `index`, `picker`, `overlay`); second is
  the port (default 8645). The server prints `[pid <pid>] verify harness on http://localhost:<port>/__qa/harness.html`.
- **Record that pid** — cleanup kills exactly it.
- Ready when the URL answers AND the body contains `window.__TAURI__` (the
  stub is injected before the real scripts). "Ready" is not just a 200: the
  page must render its chrome (titlebar, sidebar) before you drive tabs.
- Concurrent runs must each take their own port. Two harness instances of the
  same page on one port is the one shared-resource mistake this setup allows —
  the port is the isolation unit.
- No build step: `ui/` is static, the server is dependency-free Node. There is
  no data dir, no migrations, no seed data; all state lives in the stub.

## Doctor

Run first whenever anything looks off (blank page, weird state, stale values):

1. `GET http://localhost:<port>/__qa/harness.html` returns 200 and contains
   `window.__TAURI__` and `<script src="/__qa/settings.js">` (stub + rewritten
   scripts present — otherwise you are hitting a stale non-harness server).
2. `GET http://localhost:<port>/ui/settings.js` returns the repo's file (the
   harness serves the real checkout — a 404 here means wrong repo or the
   server was started from a moved checkout).
3. In the browser: `window.__QA` exists and `window.__QA.invoked` is an array
   (the stub loaded before the page scripts — if `__QA` is undefined, scripts
   ran un-stubbed; reload, don't drive).
4. Port owned by us: the pid you recorded answers the port; if something else
   does, kill nothing you didn't start — pick another port.

## Drive

Browser automation (CDP/browser tools) clicks the real page; reads come from
the page's own test surface, not from guessing internals:

- Stable handles: sidebar tabs are `[data-tab="engines"]`-style rows
  (`about | engines | general | glossary | hotkeys | profiles | text-style`);
  everything else has real element ids (`#save-all`, `#save-discard`,
  `#save-footer`, `#engines-ocr`, `#engines-active-pill-text`,
  `#engines-pack-rows`, `#general-ui-language`, `#about-check-updates`,
  `#about-update-result`; results window: `#rows li.entry`, `#empty-state`,
  `#error-banner`, `#copied-toast`, `#log-count-label`, `#footer-version`).
- `window.__state()` — one call returns the page's user-visible state
  (active tab, save bar, pack rows, entry list, banners). Assert on it.
- `window.__QA.invoked` — every Tauri command the page fired, with args. This
  is the side-effect record: a save "worked" only if `set_engines` (or
  whatever the user path implies) actually fired with the expected payload.
- `window.__QA.emit(event, payload)` — deliver backend events the way Tauri
  would, e.g. `__QA.emit("loop-event", { type: "translated", block: { text:
  "Hello" }, translation: "สวัสดี", origin: { name: "Zone 1" }, at_ms:
  Date.now() })` or `{ type: "error", stage: "translate", message: "boom" }`.
- `window.__QA.respond.<command> = <value>` — seed any command response
  before the page action that triggers it (defaults already cover boot:
  `get_status`, `get_engines`, `get_about`, `get_ui_language`, `list_fonts`,
  and for settings `get_pack_states`, `get_ocr_pack_status`, prompts).
  `window.__QA.askAnswer` sets what a confirm dialog resolves.
- Exercise the real user path — clicks, typing, tab switches. Never call
  internal JS functions to force a state you could have clicked into; a proof
  that bypasses the click proves nothing about the click.

## Evidence

Capture to `.scratch/verify/<run-id>/` (create it; survives cleanup):

- A screenshot of the action and of the resulting state (not only the final
  screen), with enough chrome visible to identify the page.
- A `proof.md` recording: run id, page + port + pid, each step (user action →
  exact drive command → `__state()`/`__QA.invoked` output that proves it),
  and any precondition that was unmet (a skipped path is reported, never
  claimed verified through a different path).
- Assert on captured values, not on "looked fine": quote the `__state()`
  output or the invoked command list in proof.md.

## Cleanup

- Kill the exact server process you launched, by the recorded pid — never by
  process name, never another harness on a shared port.
- Close/clear the browser tab the run opened.
- Cleanup removes processes and scratch state, never evidence: after teardown,
  confirm `.scratch/verify/<run-id>/` still holds the screenshots and proof.md.

## Helpers

`tools/harness.js` — dependency-free Node static server, one page per
instance:

```
node .zcode/skills/verify-langception/tools/harness.js settings 8645   # settings window
node .zcode/skills/verify-langception/tools/harness.js index 8646      # results window
```

Per-feature recipes live in this directory:

- [features/README.md](features/README.md) — index, baseline, conventions
- [features/settings-shell.md](features/settings-shell.md) — tabs, save bar, i18n switch
- [features/engines-ocr.md](features/engines-ocr.md) — pipeline, provider fields, test/cache
- [features/model-packs.md](features/model-packs.md) — OCR pack download lifecycle
- [features/results-window.md](features/results-window.md) — entries, errors, copy, footer
