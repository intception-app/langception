# Results window

The always-on-top Results window (`ui/index.html` + `main.js`): the
translation history list fed by `loop-event`, the error banner, click-to-
copy with toast, the empty state, language/mode/capture controls, and the
footer identity. Backend state arrives only via events and `get_status` —
the window has no settings of its own.

## Sub-features

- `entries` — a `translated` loop-event appends one entry (zone/one-shot badge, timestamp, source text, Thai translation); the empty state hides and the log toolbar/count appear.
- `error-banner` — an `error` loop-event shows the banner (stage + message); the next successful entry clears it.
- `copy` — clicking an entry copies the translation to the clipboard and flashes the copied toast briefly.
- `controls` — start/stop translation, capture mode (zones/full-screen), source language menu, always-on-top toggle fire their `set_*`/`start_translation`/`stop_translation` commands.
- `footer` — footer shows app version and current engine identity.
- `adjust-placement` — `#adjust-btn` sits in the config bar's action group (`.config-actions`), after `#exclude-area-btn`, at the small size. The row reads New Zone, Adjust, Hide in zones mode and Exclude Area, Adjust, Hide in full-screen. Below about 670px wide the action group wraps under the mode group.

## How to get to it (user POV)

- Tray left-click shows this window; it is the surface users read
  translations in when not using the in-place overlay. In the harness the
  page loads directly into the empty state.

## Driving it with the browser harness

Preconditions: harness on `index` (default seeds suffice: `get_status`
fresh-config, not running).

- Entry arrives: `__QA.emit("loop-event", { type: "translated", block:
  { text: "Hello world" }, translation: "สวัสดี", origin: { name: "Zone 1"
  }, at_ms: Date.now() })` → `__state().rows` grows by one with
  `source: "Hello world"`, `thai: "สวัสดี"`, badge "Zone 1";
  `emptyHidden === true`; `logCount` reads the new history count.
- One-shot badge: same event with `origin: { kind: "one_shot" }` → badge
  renders the one-shot label instead of a zone name.
- Error: `__QA.emit("loop-event", { type: "error", stage: "translate",
  message: "boom" })` → `errorBanner.hidden === false`, text contains
  stage+message. Then emit a `translated` event → banner clears (a success
  dismisses lastError).
- Copy: click an entry's `.copy-btn` (or the entry) → `copiedToastVisible`
  flashes true then false (~900ms window — sample promptly);
  `li.copied` class appears during the flash. Clipboard itself is a browser
  permission — assert the toast and class, not the system clipboard.
- Controls: click the start control → `start_translation` in
  `__QA.invoked`; stop → `stop_translation`; switch capture mode to
  full-screen → `set_capture_mode` with the mode arg; open the language
  menu and pick a source language → `set_source_language` with the code.
- Footer: `footerVersion` shows the seeded `get_status.appVersion`
  ("0.0.0-verify").
- Adjust place: `#adjust-btn.parentElement.className === "config-actions"`,
  `.header-actions #adjust-btn === null`, and `.config-actions > *` ids read
  `new-zone-btn, exclude-area-btn, adjust-btn, config-toggle-btn`. At
  780 × 540 (the window's `inner_size`) the row is New Zone, Adjust, Hide:
  `adjust.left - newZone.right === 8`, both 25px tall, on one baseline.
  Click `#adjust-btn` → `toggle_adjust_mode`, then `get_status`.
- Mode switch: seed `set_capture_mode` to record `args.mode` and make
  `get_status` a function that answers that mode, then click
  `label.mode-row:has(#mode-fullscreen)`. With the static seed the page
  asks for the mode and re-renders straight back to zones.
- UI language: `__QA.emit("engine-state", { ...status, uiLanguage: "th" })`
  → `#adjust-btn span` reads `ปรับแต่ง`.

`.scratch/verify/results-adjust-button/drive.js` is a complete scripted run
of the Adjust place, row, wrapped bar, click, mode and language steps, with
`proof.md` beside it recording the asserted values.

## Gotchas

- The page boots only when the stub carries `__TAURI__.clipboardManager`:
  `main.js` destructures `writeText` from it at its top level, and without
  it the script throws before any listener is registered. The tell is
  `__QA.invoked` staying empty and both mode radios unchecked.
- Wait for the boot before reading mode-dependent state: `__QA.invoked`
  holds `get_status` and `#mode-zones` is checked.
- `setViewportSize` rejects a height under 320. The window's 520 × 300
  minimum cannot be reproduced exactly; 520 × 320 shows the same wrap.
- The loop is stopped in the default seed, but `translated` events still
  land — One-shot Capture legitimately delivers while stopped; there is no
  `running` guard on entries.
- The clipboard write needs browser clipboard permission; if it rejects, the
  error path routes to the banner (`stage: "clipboard"`), which is itself a
  valid sub-proof.
- Copy toast timing is ~900ms — a slow screenshot can miss it; sample
  `__state()` immediately after the click, and capture the screenshot in the
  same tick.
- `get_status` is read on load; re-seeding it after load does nothing until
  reload. Status-driven chrome (footer, banners state) re-renders on
  `engine-state` events too — use `__QA.emit("engine-state", payload)` for
  live status changes.
- UI-language switches broadcast on `engine-state`; after one, re-read all
  rendered strings.
