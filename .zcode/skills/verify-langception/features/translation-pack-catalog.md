# Translation Packs: the catalog tab

Settings → **Translation Packs** lists every pack the repository's catalog
offers, each with its state on this device, and downloads, updates or
re-downloads one on click. The nav button is `[data-tab="packs"]`, right
after Profiles. The page is `#tab-packs`: `#packs-refresh` (the glyph `↻`),
`#packs-folder`, `#packs-note` (the reading line or the catalog error),
`#packs-list` (one `li.pack-row` per pack) and `#packs-empty`.

## Sub-features

- `catalog-read` - the first click on the tab invokes `get_translation_pack_catalog` once. Launch and every later click read nothing. `#packs-refresh` reads again, and so does `#packs-folder` after it opens the folder.
- `states` - each row shows the name, a `v<version>` tag, the size in KB or MB, the exe as a tag, a state pill and one action. `not-installed` is "Not installed" with Download. `update` is "Update available" on `pill warn` with Update. `current` is "Installed" on `pill ok` with Re-download. `local` is "On this device" with no action and the hand-copied note.
- `download` - a click invokes `download_translation_pack` with `{ id }` and nothing else. While it is awaited the row's button reads "Downloading…" and is disabled, and an indeterminate bar sits between the tags and the pill. Other rows keep their buttons. The answer replaces every row, a toast names the pack and its version, and `list_translation_packs` runs again when the Profiles tab has loaded its list once.
- `failure` - a rejected download shows the message under the row with a Retry action and an error toast. The row's state does not change.
- `catalog-error` - when the answer carries `catalogError`, `#packs-note` shows the localized lead-in and the raw message, and the rows are the packs on disk.
- `empty` - no rows and no error shows `#packs-empty`. It waits for the first answer.

## How to get to it (user POV)

Tray menu → Settings → Translation Packs.

## Driving it with the browser harness

Preconditions: harness on `settings`. The stub answers the two commands
with an empty catalog, so seed functions before the first click on the tab.
A function seed can hold its answer so the in-flight render is observed:

```
window.__QA.respond.get_translation_pack_catalog = () => ({ catalogError: null, packs: ROWS });
window.__QA.respond.download_translation_pack = (args) =>
  args.id === "reverse-1999" ? Promise.reject("the source answered HTTP 404")
                             : Promise.resolve({ catalogError: null, packs: INSTALLED });
```

A row is `TranslationPackRowDto` on the wire: `{ id, name, version, exe,
sizeBytes, state, error }`, with `state` one of `not-installed`, `update`,
`current`, `local`.

- First click: read `__QA.invoked` for `get_translation_pack_catalog` before and after clicking `[data-tab="packs"]`. Zero, then one, with args `null`.
- States: read `#packs-list > li.pack-row` in order. `.pill` is the state, `.pack-actions button` the action, `.pack-tag` the tags, `:scope > .hint` the lines under the row.
- In flight: hold the download's promise, click the row's button, read the row before you release.
- Failure: make the download reject, read the hint and the Retry button, then click Retry with the rejection removed.
- Catalog error: answer `{ catalogError: "…", packs: [the local rows] }` and click `#packs-refresh`.
- Thai: General → `#general-ui-language` = `th` → `#save-all`, then click the tab. The rows re-bake with no new read.

`.scratch/verify/translation-pack-catalog/drive.js` is a complete scripted
run of these steps, with its `proof.md` beside it.

## Gotchas

- The page does not sort. Rows render in the answer's order, which the shell sorts by name.
- A hint line's order under a row is fixed: a failed download's message, then the row's `error`, then the hand-copied note.
- The size tag goes through the page's `mbText`. Assert its shape (`(300 KB)`, `(1.2 MB)`), not one number.
- The in-app browser may draw no frames. Measured on 2026-12-28: 0 frames in 2 seconds with `document.visibilityState` equal to `visible`. A Playwright `click()` then times out on its actionability check, and a `screenshot()` hangs for 30 seconds. Drive with the DOM's own events (`locator.evaluate((el) => el.click())`, a value change with `change` dispatched), wait with a task turn and not rAF, and skip screenshots. `.scratch/verify/translation-pack-catalog/tools/adapt-drive.cjs` makes such a copy of any older drive.
- A stale read lands nowhere. A catalog read that resolves after a download answered is dropped, so do not expect its rows.
- A failed-download mark lives until the next answer. A read that lands clears every mark, so after a failure and a `↻` the row shows its state alone. A read that is dropped or rejected clears nothing.
