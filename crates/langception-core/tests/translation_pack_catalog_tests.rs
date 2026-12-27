//! The committed pack catalog, checked against what it ships. Every pack
//! that `translation-pack-releases/catalog.json` lists must install from the
//! zip beside it and load the way the app loads a pack. The catalog and the
//! zips are committed, so this runs on every `cargo test --workspace` with no
//! network, and a publish step that wrote a catalog the app cannot install
//! from fails the build. Every claim goes through the public surface:
//! `Catalog::parse`, `install_pack`, `installed_state` and
//! `TranslationPack::load`.

use langception_core::translation_pack::{PackSelection, TranslationPack};
use langception_core::translation_pack_catalog::{
    install_pack, installed_state, Catalog, InstalledState,
};
use std::path::{Path, PathBuf};

/// A temp directory per test (`<temp>/langception-committed-catalog-<pid>-<tag>`),
/// removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "langception-committed-catalog-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The folder holding the committed catalog and zips, found from the
/// crate's own location. The working directory a test runs from is not
/// relied on.
fn releases_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../translation-pack-releases")
}

/// The names in a folder, sorted, for a before and after comparison.
fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn every_pack_in_the_committed_catalog_installs_and_loads() {
    let releases = releases_dir();
    let catalog_path = releases.join("catalog.json");
    let text = std::fs::read_to_string(&catalog_path).unwrap_or_else(|error| {
        panic!(
            "no committed catalog to check: cannot read {}: {error}",
            catalog_path.display()
        )
    });
    let catalog = Catalog::parse(&text).unwrap_or_else(|error| {
        panic!(
            "the committed catalog at {} does not pass Catalog::parse: {error}",
            catalog_path.display()
        )
    });

    // An empty `packs` list passes: there is nothing to check.
    let scratch = Scratch::new("install");
    let packs_root = scratch.join("translation_packs");
    let releases_before = names_in(&releases);
    for entry in catalog.packs() {
        // The catalog names each zip by the last segment of its url, and
        // the committed zip sits beside the catalog under that name.
        let segment = entry.url.rsplit('/').next().unwrap_or_default();
        let zip = releases.join(segment);
        assert!(
            zip.is_file(),
            "pack {:?}: the catalog names the zip {:?}, and no such file is in {}",
            entry.id,
            segment,
            releases.display()
        );
        install_pack(entry, &zip, &packs_root).unwrap_or_else(|error| {
            panic!(
                "pack {:?}: the zip {} does not install: {error}",
                entry.id,
                zip.display()
            )
        });
        assert_eq!(
            installed_state(entry, &packs_root),
            InstalledState::Current,
            "pack {:?}: installed, but not every pinned file reads back",
            entry.id
        );
        let pack = TranslationPack::load(
            &packs_root,
            &PackSelection {
                pack: entry.id.clone(),
                chapter: None,
            },
        )
        .unwrap_or_else(|error| {
            panic!(
                "pack {:?}: it installs, but the app cannot load it: {error}",
                entry.id
            )
        });
        assert!(
            !pack.is_empty(),
            "pack {:?}: it loads, but it holds no line",
            entry.id
        );
    }
    assert_eq!(
        names_in(&releases),
        releases_before,
        "the check must leave the committed folder as it found it"
    );
}
