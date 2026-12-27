# Translation Packs are downloaded from a catalog kept in the repository

ADR-0009 added the Translation Pack and left one step to the player: find the pack and copy it into `translation_packs` by hand. We decided to publish packs from the repository and to let the app list and download them. A catalog file, `translation-pack-releases/catalog.json`, names every published pack with its version, its zip, and a size and SHA-256 for every file in the zip. A new tab in Settings reads the catalog, shows each pack's state on this device, and downloads, updates, or re-downloads a pack on click. The app reads the catalog and the zips through `raw.githubusercontent.com`, the route the Update Check already uses for `latest.json`. Publishing a pack is one script, one commit, and one push. No app release is needed. This amends the last consequence of ADR-0009, "Game text stays out of the app repository". `docs/translation-pack-catalog.md` holds the catalog contract and the publishing steps. `.scratch/translation-pack-catalog/spec.md` holds the feature spec.

## Considered options

- **GitHub Releases assets.** Each pack update would need a release or a token-driven upload. Each app release would have to carry the current assets forward. A pack changes with every game chapter, so the friction was too high.
- **Pack folders committed as text, downloaded file by file.** Smaller history and no zip. The app would make one request per file and need a second download routine. Deferred until repository size matters.
- **A manifest shipped in the bundle, as ADR-0008 does for Model Packs.** A release must test the models it ships. A Translation Pack is data the app only reads, and players need new packs between app releases.
- **The download lifecycle of `PackDownloader`, generalized over a pack-source trait.** It gives progress events and Cancel. A pack is about 300 KB zipped, and the change would touch a verified module. Deferred until a pack needs it.
- **A receipt file holding the archive hash.** It cannot detect a local edit, and a deleted receipt reads as unknown. Hashing the installed files against the catalog reads the truth from disk and keeps no state.

## Consequences

- The catalog is read at runtime, on the first click of the tab and on its refresh button. Launch makes no request.
- The install verifies every pinned file before anything lands, through the same installer Model Packs use. An archive that fails a pin leaves the packs folder as it was.
- A pack's state on the device is computed by hashing its files. An edited pack shows an update, and Re-download repairs it.
- The tab has no progress by bytes and no Cancel. A download shows an indeterminate bar and ends in one command call.
- The version in `pack.json` is display only. The app never compares versions. An update is any difference between the files on disk and the catalog's pins.
- A published pack contains the game's script. The repository is public, so publishing a pack shows that script to anyone who looks. Publishing is the maintainer's decision for each game.
- The repository history keeps every published version. The publish script keeps the current zip and the one before it in the tree.
- `translation_packs` beside `config.toml` is still where packs live on a device. Copying a folder there by hand still works, and the tab lists such a pack as "On this device".
