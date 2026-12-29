# Profiles: Translation Pack and Chapter

A Profile can bind to a Translation Pack and narrow it to one chapter. On
the Profiles page the binding is two selects under the System prompt preset
row: `#profile-translation-pack` (None plus every pack under the packs
folder) and `#profile-translation-chapter` (All chapters plus the chosen
pack's chapters, disabled with no pack). `#profile-packs-folder` reveals the
packs folder and reloads the list. `#profile-packs-refresh` is the `↻`
between the pack select and that button. It reads the folder again, because
the list loads once per Settings page and the window is hidden, not closed.

## Sub-features

- `pack-list` - the first Profiles-tab click invokes `list_translation_packs`; a broken pack still lists, with its `error` as the option's tooltip.
- `refresh` - `#profile-packs-refresh` (the glyph `↻`, words in its tooltip) invokes `list_translation_packs` again and re-renders both selects, then toasts `Packs refreshed`. It saves nothing and never overwrites an unsaved choice.
- `binding` - the selects show the Profile's saved `translationPack` and `translationChapter`; saving sends both in the `update_profile` payload, with `translationChapter: null` whenever no pack is chosen.
- `not-found` - a saved pack or chapter that is no longer listed stays selected as `{name} (not found)`, so saving an unrelated change keeps the binding.
- `chapter-reset` - changing the pack resets the chapter to All chapters; clearing the pack disables the chapter select.
- `discard` - Discard restores the pack first, rebuilds the chapter options around it, then restores the chapter.

## How to get to it (user POV)

Tray menu → Settings → Profiles. Choose a Profile from the top select; the
editor shows its binding at the bottom of the form, above the Glossary
layer.

## Driving it with the browser harness

Preconditions: harness on `settings`. Seed BEFORE the first Profiles-tab
click, because that click loads the pack list:

```
window.__QA.respond.list_translation_packs = [
  { id: "reverse-1999", name: "Reverse: 1999", exe: "reverse1999.exe", error: null,
    chapters: [{ id: "ch-14", title: "Revelation of the Sand" }] },
  { id: "broken", name: "Broken", exe: null, chapters: [], error: "pack.json: expected value" },
];
```

Also seed `get_status` with profiles that carry `translationPack` and
`translationChapter`, `list_running_apps: []` and
`list_profile_glossary: []`, then deliver the status with
`__QA.emit("engine-state", status)`.

- List: click `[data-tab="profiles"]` → the pack select's option values are `["", "reverse-1999", "broken"]`.
- Binding: select a bound profile in `#profile-select` → `#profile-translation-pack.value` and `#profile-translation-chapter.value` equal the saved values.
- Save: change a select → `__state().saveFooterVisible === true`. Click `#save-all` → the last `update_profile` in `__QA.invoked` carries `profile.translationPack` and `profile.translationChapter`.
- Not found: show a profile whose `translationPack` names no listed pack → the select keeps that value and its option text ends with `(not found)`.
- Chapter reset: `selectOption({ value: "" })` on the pack select → the chapter select is `disabled` with value `""` and one option.
- Discard: edit both selects, click `#save-discard` → both return to the saved values and the save bar hides.
- Thai: General → `#general-ui-language` = `th` → `#save-all`, then click Profiles → the dynamic options re-bake (`ไม่ใช้`, `ทุกตอน`, `{name} (ไม่พบ)`).

`.scratch/verify/translation-packs-ui/drive.js` is a complete scripted run of
these steps, with `proof.md` beside it recording the asserted values.

- Refresh: seed `list_translation_packs` as a function that answers `[]` on
  its first call and the packs afterwards, before the tab click. The first
  read shows the bound pack as `reverse-1999 (not found)`. Click
  `#profile-packs-refresh` → a second `list_translation_packs` in
  `__QA.invoked`, the options become `["", "reverse-1999", "broken"]`, the
  chapter select fills, the toast reads `Packs refreshed`, and
  `__state().saveFooterVisible` stays false. A failed read (the function
  throws) shows the message as an error toast and changes no option.

`.scratch/verify/translation-packs-refresh/drive.js` is a complete scripted
run of the refresh, with its `proof.md` beside it.

## Gotchas

- The editor opens on the first profile by itself. With an empty list the
  pack select therefore reads `["", "reverse-1999"]`, where the second
  option is the bound pack as not found. Only a profile without a pack
  reads `[""]`.
- The row's control column is 306px wide at 740 × 640. Keep the refresh a
  glyph: with a text label the row grew a second line in English as soon as
  the pack was listed (61px against 29px). In Thai the folder label is 167px
  wide, so the folder button sits on a second line and the `↻` stays with
  the select.
- A dirty Chapter select is not written by `renderProfileChapterOptions()`: that renderer follows the stored binding only while the field is clean. Any restore path must assign the saved value itself, after the pack is back.
- The stub resets on reload. Re-seed after every reload.
- `window.__QA.respond.get_status` can be a function. Make it re-answer with whatever the page last sent in `update_profile`, so reopening a profile shows the saved binding the way the real backend does.
- The broken pack's tooltip is the loader's English message. It is a diagnostic, and it does not localize.
