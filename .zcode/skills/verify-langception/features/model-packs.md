# Model packs

The OCR Model Pack panel inside Settings → Engines & OCR: pack download
lifecycle (start, progress, finish, fail, retry, cancel), the effective
selection rules, Delete unused packs, the resync ping, and the panel
visibility noise rule. The generic harness stubs `get_pack_states` as
"nothing on disk" — pack lifecycle needs you to seed pack state and push
pack events, exactly the way core would.

## Sub-features

- `panel-visibility` — panel shows when the effective selection uses PP-OCRv6 (with the bundled-tiny note); hidden under Windows OCR + nothing on disk; cache-clear row stays outside it.
- `download-lifecycle` — missing pack renders a Download affordance; start → downloading pill (indeterminate until a total is known); progress events update pill/bar/option label; terminal event flips to ready/failed from re-queried disk truth.
- `retry-cancel` — Retry fires `pack_start_download`; Cancel fires `pack_cancel_download` and resets to a neutral not-downloaded row.
- `effective-selection` — ja + tiny substitutes to small; ko pulls the korean recognizer (plus tier pack); these rules decide which rows show and which downloads a tier save starts.
- `delete-unused` — confirm names the unused packs; fires `pack_delete_unused` once; a mid-download pack is not deletable.
- `resync` — the lagged-channel `pack-resync` ping forces exactly one re-query.

## How to get to it (user POV)

- Settings → Engines & OCR → OCR Model Packs panel (visible per
  `panel-visibility`). Rows show name/size, a state pill, progress bar, and
  actions. The OCR engine select and pack option labels also carry state
  suffixes ("· not downloaded" / "· ready").

## Driving it with the browser harness

Preconditions: harness on `settings`. Seed pack state via
`__QA.respond.get_pack_states = { managed: <bool>, packs: [...] }` with
entries shaped `{ pack: "small", disk: "missing"|"ready",
download: { state: "not-downloading"|"downloading"|"failed", receivedBytes,
totalBytes } }`, then click `[data-tab="engines"]`. The panel renders ONLY
when `managed: true` (no-manifest builds hide it entirely) — the stub
default is `managed: false`. The stub resets on every reload: seed AFTER
any reload, BEFORE the tab click (the click is the query).

- Row for a required-missing tier: seed `managed: true` + a
  `small`/`missing` pack, select `pp-ocrv6-small` in `#engines-ocr`, click
  `#save-all` → `set_engines` fires with the new tier and the row appears
  NEUTRAL: pill "not downloaded", Download button (required pack), no
  percent. (Core, not the shell, starts downloads on a tier save; the
  generic stub does not reproduce that consequence — see next bullet.)
- Download lifecycle via UI: click the row's Download control →
  `pack_start_download` fires; then update the seeded states to
  `downloading` AND `__QA.emit("pack-event", { event: "started", pack:
  "small", totalBytes: null })`, then `__QA.emit("pack-resync", {})` (or
  re-enter the tab) so the shell re-queries → pill "downloading…",
  indeterminate bar while `totalBytes` is null, Cancel present.
- Progress: `__QA.emit("pack-event", { event: "progress", pack: "small",
  receivedBytes: 12500000, totalBytes: 25000000 })` → pill "downloading
  50%", bar width 50%, option label follows.
- Reopen mid-download (deterministic alternative): seed states with
  `download: { state: "downloading", receivedBytes: 12500000, totalBytes:
  25000000 }` AFTER a reload, then tab click → the true state renders
  (no fake state, no replay).
- Finish: emit `{ event: "completed", pack: "small", ... }` AND flip the
  seeded disk truth to `ready` → the terminal path re-queries
  `get_pack_states` (a second `get_pack_states` entry appears in
  `__QA.invoked`) and renders pill "ready" from disk truth, not from the
  event alone.
- Fail + retry: emit `{ event: "failed", pack: "small", message: "boom" }`
  with disk truth `failed` → pill "download failed" + Retry control; click
  Retry → `pack_start_download` fires; a fresh `started` event resets the
  row to downloading from zero.
- Cancel: while downloading, click Cancel → `pack_cancel_download` fires;
  after the `canceled` event the pill reads neutral "not downloaded" with a
  Download button and no percent anywhere.
- Effective selection: seed `__QA.config.language = "ja"` with tiny selected
  → the `small` row shows while the dropdown reads tiny; seed
  `language = "ko"` → `korean` row appears too (tiny→small+korean,
  small→small+korean, medium→medium+korean).
- Delete unused: seed two `ready` packs not required by the selection,
  `askAnswer = true`, click `#engines-pack-delete` → the confirm resolves,
  `pack_delete_unused` fires once; the note reports "Deleted 2 file(s)";
  states refresh from the re-query.
- Resync: `__QA.emit("pack-resync", {})` → exactly one new
  `get_pack_states` in `__QA.invoked`.
- Noise rule: seed Windows OCR (whatever the select's windows option value
  is) + no packs on disk → panel hidden entirely; seed Windows OCR + a
  `ready` pack on disk → panel visible (the delete button must stay
  reachable).

## Gotchas

- Seed BEFORE the tab click AND after any reload — the stub regenerates on
  every request, so a seed is wiped by reload and invisible to a tab already
  open until you re-enter it.
- The panel needs `managed: true` even when packs exist on disk; with the
  stub default it stays hidden and every row assertion fails vacuously.
- The Windows OCR option value in `#engines-ocr` is `windows`.
- A terminal pack event alone proves nothing: the UI re-queries disk truth
  and renders THAT (no replay, no fabricated state). Flip your seeded
  `get_pack_states` together with emitting the event.
- Indeterminate ≠ 0%: with `totalBytes: null` the bar animates
  (indeterminate class) and the pill has no percent — never assert a width.
- ja + tiny silently substitutes to small (with a log warning only); don't
  expect a visible banner.
- Live Thai switch re-composes pill/button strings
  ("กำลังดาวน์โหลด 25%", "ยกเลิก") — after a language switch, re-read text
  rather than reusing English assertions.
- A pack with a download in flight is NOT deletable even when unused; the
  confirm must not offer it.
