# Translation Pack catalog

How the app learns which Translation Packs exist, and how you publish one. **Decision (maintainer, 2026-12-28):** the catalog and the pack zips are files in their own public GitHub repository, [intception-app/translation-packs](https://github.com/intception-app/translation-packs), on `main`, and the app reads them through their raw URLs. This is the route `latest.json` uses. See [update-check-endpoint.md](update-check-endpoint.md). ADR-0011 in `docs/adr/` holds the reasons for the design.

## The catalog file

The client contract is one file:

```
https://raw.githubusercontent.com/intception-app/translation-packs/main/translation-pack-releases/catalog.json
```

A `GET` over HTTPS returns `200` with `content-type: application/json`, with no authentication:

```json
{
  "schema": 1,
  "packs": [
    {
      "id": "reverse-1999",
      "name": "Reverse: 1999",
      "version": "1.0.0",
      "exe": "reverse1999.exe",
      "source_lang": "en",
      "url": "https://raw.githubusercontent.com/intception-app/translation-packs/main/translation-pack-releases/reverse-1999-1.0.0.zip",
      "size_bytes": 299604,
      "files": [
        { "name": "ch-14.jsonl", "sha256": "ad159a141953dc145fa8558926140265696310b29da69d088ae70f62d453d2a5", "size": 956693 },
        { "name": "ch-14sp.jsonl", "sha256": "4cb07284d5cf2971811e320562e8e3ce14c1f341328bbfaf71c12fddb529e030", "size": 248019 },
        { "name": "glossary.json", "sha256": "65ad367082d8fe6a2d9decaa89de78c381ba923ccc70f6091d4d48d47eb23972", "size": 5943 },
        { "name": "pack.json", "sha256": "0837f9d192609636ea3b3a803dff90d109bd6bda799fd5bb4941e56284ce9a69", "size": 1507 }
      ]
    }
  ]
}
```

The example is the committed file with its layout collapsed. `publish_pack.mjs` writes each `files` item over four lines.

| Field | Meaning | What the app does with it |
| --- | --- | --- |
| `schema` | The format number. It is `1`. | Any other value is an error that tells the player to update Langception. |
| `packs` | The published packs. The list may be empty. | One row for each pack on the Translation Packs tab. |
| `id` | The pack's folder name. It has lowercase letters, digits, and single hyphens, and it is not a name Windows reserves for devices, such as `con` or `nul`. | The pack installs to `translation_packs/<id>/`. Two packs never share an id. |
| `name` | The game's name. | The tab shows it. |
| `version` | The pack's version, written `X.Y.Z`. | The tab shows it. The app never compares versions. |
| `exe` | The game's executable file name. Optional. | The tab shows it as a tag. |
| `source_lang` | The pack's source language code. Optional. | The tab does not read it. The loop reads the language from the pack's own `pack.json`. |
| `url` | The zip's absolute HTTPS URL. | The app downloads it on click. |
| `size_bytes` | The size of the zip. | The tab shows it. |
| `files` | Every file in the zip. Each has a `name`, a `sha256`, and a `size`. | The install checks every file against these values before it writes to the packs folder. |

The catalog holds these rules:

- Unknown fields are rejected at every level. To add a field, raise `schema` and release an app that reads it.
- `files` includes `pack.json`. Every file name is one plain name with no path separator.
- The entries are sorted by `id` in the file. The tab sorts them by name.
- Raw files are cached for about five minutes. A read that follows a push by less than that may return the previous catalog.

## What the tab shows for a pack

| On the device | Pill on the tab | Button |
| --- | --- | --- |
| No `translation_packs/<id>/pack.json` | Not installed | Download |
| Every file in `files` is present with its size and hash | Installed | Re-download |
| `pack.json` is present, and a file in `files` is absent or different | Update available | Update |
| A pack folder that the catalog does not list | On this device | none |

When the catalog cannot be read, the tab says so and lists the packs on the device.

## Publish a pack

You need a pack folder that passes `validate_pack.mjs`, with a `version` in its `pack.json`. The `build-translation-pack` skill in the packs repository (`.zcode/skills/build-translation-pack/`) builds and validates a pack. The pack publishes into a clone of [intception-app/translation-packs](https://github.com/intception-app/translation-packs), so the pack folder must live inside that clone. The working copy in the app repository's `translation_packs/` is not where a publish runs.

1. Run the publish script from the clone's root, with the pack folder as its argument:

   ```
   node .zcode/skills/build-translation-pack/scripts/publish_pack.mjs <pack-folder-in-the-packs-clone>
   ```

   Add `--dry-run` to see the report without writing anything.

2. Read the report. It lists the id, the version, the file count, the sizes, and the SHA-256 of the zip.

3. Commit and push in the packs repository. The script prints the commands with the id and the version filled in:

   ```
   git -C "<packs-clone>" add translation-pack-releases && git -C "<packs-clone>" commit -m "translation-pack-releases: <id> <version>"
   git -C "<packs-clone>" push
   ```

4. Wait five minutes for the raw cache, then open Settings → **Translation Packs** and click the **↻** button.

The script does this work:

- It writes `translation-pack-releases/<id>-<version>.zip`. The zip is flat, sorted by file name, and built with a fixed timestamp, so the same files give the same bytes on the same Node version.
- It excludes `proof.json`, the proof server's working notes inside the pack folder, from the zip and its file pins. Every other file in the folder is pinned.
- It writes or replaces the pack's entry in `translation-pack-releases/catalog.json`.
- It deletes the pack's older zips, and keeps the new zip and the one with the highest version before it. A cached catalog still finds the previous zip.
- It writes each file through a temporary name and a rename, so a run that stops midway leaves the previous whole file in place.

The script refuses the pack when any of these is true:

- `validate_pack.mjs` reports an error.
- `id`, `name`, or `version` is missing, `id` differs from the folder name, `id` is a name Windows reserves, or `version` is not `X.Y.Z`.
- The folder holds a subfolder, a dotfile, a file name with a path separator, or no file named `pack.json`.
- The version is lower than the one already in the catalog.
- The version is already in the catalog with different file hashes. Raise the version.
- The pack folder is not inside a git repository, or the repository it is in is the Langception app repository. A pack publishes into a clone of the packs repository.

## Verify a publish

1. Check that the catalog is served:

   ```
   curl -sI https://raw.githubusercontent.com/intception-app/translation-packs/main/translation-pack-releases/catalog.json
   ```

   The status is `200`.

2. Run the real round trip. The test reads the catalog over HTTP, downloads every pack it lists, installs each into a temporary folder through the app's installer, and loads each. A missing catalog, a broken zip, or a byte that differs from a pin fails it, and the message names the pack:

   ```
   CARGO_TARGET_DIR=target-qa-packs LANGCEPTION_CATALOG_URL=https://raw.githubusercontent.com/intception-app/translation-packs/main/translation-pack-releases/catalog.json cargo test -p langception-core real_catalog_round_trip -- --ignored --nocapture
   ```

3. To run the round trip before the push, serve `translation-pack-releases/` on localhost and set `LANGCEPTION_CATALOG_URL` to that catalog and `LANGCEPTION_ARCHIVE_BASE_URL` to the same base URL. The test writes nothing to the packs folder beside `config.toml`.

## Move the hosting

To serve the catalog from another place, change one constant, `DEFAULT_CATALOG_URL` in `crates/langception-core/src/translation_pack_catalog.rs`, and the URL prefix in `publish_pack.mjs`. Then publish every pack again.
