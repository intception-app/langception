# Settings shell

The Settings window's chrome-level behavior: the seven-page sidebar
navigation, the unsaved-changes save bar (Save all / Discard), and the live
UI-language switch that re-bakes rendered strings. Every settings page rides
on this behavior, so prove it before proving anything page-specific.

## Sub-features

- `nav` — clicking a sidebar row (`[data-tab]`) opens that page and marks the row active.
- `save-bar` — editing a field shows the save bar; Save all persists via a `set_*` command; Discard restores the loaded snapshot and hides the bar.
- `ui-language` — switching UI language (General page) and saving re-renders ledes, labels, and pills in the other language (en ⇄ th), across pages already rendered.
- `toasts` — transient confirmations render as bottom-right toasts and disappear.

## How to get to it (user POV)

- Tray menu → Settings; Results window footer/settings entry; Setup Wizard
  (first run) opens inside this window. In the harness, the page loads
  directly on the General page.
- Sidebar rows: General, Engines & OCR, Profiles, Glossary, Text Style,
  Hotkeys, About.

## Driving it with the browser harness

Preconditions: harness on `settings` (default seeds suffice).

- Open a page: click `[data-tab="engines"]` → `__state().activeTab === "engines"`.
- Dirty + save: change a General field (e.g. pick a different value in
  `#general-ui-language`) → `__state().saveFooterVisible === true`. Click
  `#save-all` → `__QA.invoked` gains the matching `set_*` command with the
  edited value in its args, and the save bar hides.
- Discard: make another edit (save bar shows) → click `#save-discard` → the
  field re-renders with the seeded value, save bar hides, and NO `set_*`
  command fired (`__QA.invoked` unchanged in its `set_*` entries).
- Live language switch: seed nothing; set `#general-ui-language` to `th` and
  click `#save-all` → ledes/labels re-render in Thai (spot-check the Engines
  lede or pack-note text), sidebar and titlebar included. Switch back to
  `en` the same way and confirm re-bake.
- Toast: any action that toasts (e.g. a failed `test_engine` after seeding
  `__QA.respond.test_engine = Promise.reject(new Error("boom"))` — note
  `respond` values may be functions/promises) shows the toast container
  bottom-right, then auto-dismisses.

## Gotchas

- The dirty signal belongs to the save bar; derived chrome (the Engines
  "Active:" pill) deliberately reads the SAVED snapshot, not the live
  selects — an unsaved edit must not flip it. Don't "fix" that asymmetry.
- Seed before the read: a tab click is what queries `get_engines` /
  `get_pack_states`. Seeding after opening the tab changes nothing until you
  reload or re-click.
- After a language switch, previously captured label text is stale — re-read
  `__state()` and DOM text.
- `#save-discard` restoring values is a snapshot restore, not a revert-to-
  defaults; if you seeded non-default values, discard returns to THOSE.
- Page controls live on their page: `#general-ui-language` is on the General
  page — click `[data-tab="general"]` first; a hidden select is not
  actionable and selectOption will time out.
- The stub resets on reload — anything seeded before a reload is gone;
  re-seed after, before the action that reads it.
