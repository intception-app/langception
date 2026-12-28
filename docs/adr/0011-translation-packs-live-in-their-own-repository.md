# Translation Packs live in their own repository

ADR-0010 put the pack catalog and the pack zips in the app repository. Game scripts then sat in the app's history, every pack publish was a commit and a push to the same history the app releases from, and a viewer of the app repository found packs where they expected source. We decided the catalog moves to its own public repository, `intception-app/translation-packs`, and the app reads it there. `DEFAULT_CATALOG_URL` names the new raw URL, and `publish_pack.mjs` publishes into the clone that holds the pack folder. This amends ADR-0010.

## Considered options

- **Keep the catalog in the app repository, as ADR-0010 decided.** It works, and one repository to look after is simpler. But the app repository carries game scripts it does not need, and a pack publish has no reason to touch the app's history.
- **GitHub Releases assets in the packs repository.** Each pack update would need a release or a token-driven upload, and each app release would have to carry the assets forward. The friction that rejected this in ADR-0010 stays.

## Consequences

- The app repository's history stops growing with pack bytes. A pack's zips and their history live in the packs repository.
- The catalog is served from `https://raw.githubusercontent.com/intception-app/translation-packs/main/translation-pack-releases/catalog.json`. `DEFAULT_CATALOG_URL` in `crates/langception-core/src/translation_pack_catalog.rs` is the one constant that names it, and the URL prefix in `publish_pack.mjs` is the other place a URL is written.
- Publishing is: put the pack folder in a clone of the packs repository and run `publish_pack.mjs` with it. The script refuses the app repository, so a pack cannot land in a catalog the app never reads by mistake.
- The packs repository holds its own README. `docs/translation-pack-catalog.md` still holds the contract the app reads.
- The offline test that installed every committed pack leaves with the committed catalog. The real round trip, over every pack in a live catalog, is what a publish is verified with.
- Publishing a pack still shows the game's script to anyone who looks. The packs repository is public on purpose, and publishing is the maintainer's decision for each game.
