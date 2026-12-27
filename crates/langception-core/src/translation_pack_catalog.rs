//! Translation Pack catalog: the list of packs this repo publishes, and
//! the download that lands one of them in the packs folder.
//!
//! A Translation Pack is data the app only reads, and a pack changes with
//! every game chapter, so the list is not shipped with the app the way the
//! Model Pack manifest is (ADR-0008: a release must test the models it
//! ships). It is fetched when the user opens the Translation Packs tab,
//! from this repo's `main` branch over raw.githubusercontent.com, the route
//! the update check already reads. Publishing a pack is a commit and a
//! push; no app release is involved.
//!
//! The pieces and their contracts:
//!
//! - **The catalog file** ([`Catalog::parse`]): one entry per published
//!   pack — its `id` (which becomes its folder under the packs root), its
//!   display name and version, the archive's URL and size, and a pin for
//!   every file in the archive (name, SHA-256, size). Every rule the format
//!   has lives in that parse and nowhere else: an unknown field is rejected
//!   at every level, an id must be a safe folder name, a URL must be
//!   absolute `https`, a hash must be 64 lowercase hex digits, a file name
//!   must be one plain flat component, and `pack.json` must be among the
//!   files. Each broken rule is a named [`CatalogError`] whose message names
//!   the pack. The parsed entries are sorted by id whatever order the file
//!   lists them in.
//! - **Installed state** ([`installed_state`]): read from disk by hashing,
//!   never from a receipt, so an edited file reads as outdated and there is
//!   no state file to lose. The version is display only; an update is any
//!   difference between the files on disk and the entry's pins.
//! - **Fetch** ([`fetch_catalog`], [`download_pack`]): one GET each over the
//!   Model Pack downloader's transport ([`PackTransport`]), under a time
//!   limit and a byte cap. A pack is about 300 KB zipped, so there is no
//!   download lifecycle to speak of — no progress events, no cancel, no
//!   downloader state; the caller awaits and gets an answer.
//! - **Install** ([`install_pack`]): the shared installer
//!   ([`install_pinned_archive`]) verifies every pinned file in a staging
//!   directory beside the packs root before anything lands in the pack's
//!   folder, so [`crate::translation_pack::discover`] never lists a
//!   half-installed pack and a rejected archive changes nothing.

use crate::model_packs::{file_state, install_pinned_archive, validate_entry_name, FileState, PackError, PackFile};
use crate::pack_downloader::{PackBody, PackTransport};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Duration;

/// Where the published packs are listed: this repo's `main` branch over
/// raw.githubusercontent.com, the route the update check reads
/// `latest.json` from.
pub const DEFAULT_CATALOG_URL: &str =
    "https://raw.githubusercontent.com/intception-app/langception/main/translation-pack-releases/catalog.json";

/// The catalog format this build understands (the file's `schema`). A file
/// written for another number is a catalog this build must not guess at;
/// the answer is [`CatalogError::Schema`], which tells the user to update
/// the app.
pub const CATALOG_SCHEMA: u32 = 1;

/// The most the catalog may weigh. An entry pins its files in a few hundred
/// bytes each; a megabyte leaves room for hundreds of packs.
pub const MAX_CATALOG_BYTES: u64 = 1024 * 1024;

/// The most one pack's archive may weigh. A pack is about 300 KB zipped
/// today; the cap bounds what a broken or hijacked source can stream to
/// disk, and is not a size the feature expects to see.
pub const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;

/// How long the catalog fetch may take, connect to last byte. The list is
/// a few KB, so past this the source is not answering; the tab shows the
/// packs on disk instead of waiting.
const CATALOG_TIMEOUT: Duration = Duration::from_secs(30);

/// How long one archive's download may take, connect to last byte. Nothing
/// cancels a Translation Pack download (there is no download lifecycle), so
/// a stalled source needs a time limit to end the wait. Ten minutes is
/// thousands of times a 300 KB pack on a slow line.
const ARCHIVE_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// The one file every pack is made of, and the catalog must pin.
const PACK_MANIFEST_FILE: &str = "pack.json";

/// One published pack as the catalog lists it. `files` pins every file of
/// the pack's archive; `version` is display only and never compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    /// The pack's folder name under the packs root.
    pub id: String,
    pub name: String,
    pub version: String,
    /// The game's executable, as a Profile's `exe` spells it.
    pub exe: Option<String>,
    pub source_lang: Option<String>,
    /// Where the pack's zip is downloaded from.
    pub url: String,
    /// The archive's size in bytes.
    pub size_bytes: u64,
    pub files: Vec<PackFile>,
}

/// A parsed, fully validated catalog.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    /// Sorted by id.
    packs: Vec<CatalogEntry>,
}

impl Catalog {
    /// Parses the catalog text. Every rule the format has is enforced here
    /// and nowhere else, so a malformed catalog is a named
    /// [`CatalogError`] and never a guess: a pack whose id could not be a
    /// folder name, a file that is not one plain flat component, a hash
    /// that is not 64 lowercase hex digits, a field this build does not
    /// know. The catalog is written by a script, so a broken rule means the
    /// publish step is wrong and must say so.
    pub fn parse(text: &str) -> Result<Self, CatalogError> {
        // A catalog written for another format may carry fields this build
        // does not know, so when the strict parse fails the format number
        // is read on its own: the answer then is "update Langception", not
        // a list of unknown fields.
        let raw: RawCatalog = match serde_json::from_str(text) {
            Ok(raw) => raw,
            Err(error) => {
                return Err(another_format(text)
                    .unwrap_or_else(|| CatalogError::Parse(error.to_string())));
            }
        };
        if raw.schema != CATALOG_SCHEMA {
            return Err(CatalogError::Schema {
                found: raw.schema,
                supported: CATALOG_SCHEMA,
            });
        }
        let mut packs = Vec::with_capacity(raw.packs.len());
        for raw in raw.packs {
            packs.push(CatalogEntry::parse(raw)?);
        }
        packs.sort_by(|a, b| a.id.cmp(&b.id));
        if let Some([first, ..]) = packs.windows(2).find(|pair| pair[0].id == pair[1].id) {
            return Err(CatalogError::Invalid(format!(
                "pack {:?} is listed twice",
                first.id
            )));
        }
        Ok(Self { packs })
    }

    /// Every published pack, sorted by id.
    pub fn packs(&self) -> &[CatalogEntry] {
        &self.packs
    }

    /// The pack with this id.
    pub fn get(&self, id: &str) -> Option<&CatalogEntry> {
        self.packs
            .binary_search_by(|entry| entry.id.as_str().cmp(id))
            .ok()
            .map(|index| &self.packs[index])
    }
}

impl CatalogEntry {
    /// Validates one pack's entry against every rule a pack has. The id
    /// is checked first because every later message quotes it.
    fn parse(raw: RawEntry) -> Result<Self, CatalogError> {
        let RawEntry {
            id,
            name,
            version,
            exe,
            source_lang,
            url,
            size_bytes,
            files,
        } = raw;
        let invalid = |what: &str| CatalogError::Invalid(format!("pack {id:?} {what}"));

        if !is_folder_id(&id) {
            return Err(invalid(
                "has an id that is not lowercase letters and digits joined by single dashes",
            ));
        }
        if name.trim().is_empty() {
            return Err(invalid("has an empty name"));
        }
        if version.trim().is_empty() {
            return Err(invalid("has an empty version"));
        }
        if !is_https_url(&url) {
            return Err(invalid(&format!(
                "has a url that is not an absolute https address: {url:?}"
            )));
        }
        if size_bytes == 0 {
            return Err(invalid("has a size_bytes of 0"));
        }
        if files.is_empty() {
            return Err(invalid("lists no files"));
        }

        let mut names = BTreeSet::new();
        let mut pinned = Vec::with_capacity(files.len());
        for file in files {
            if !is_flat_name(&file.name) {
                return Err(invalid(&format!(
                    "names a file that is not a plain flat name: {:?}",
                    file.name
                )));
            }
            if !names.insert(file.name.clone()) {
                return Err(invalid(&format!("lists file {:?} twice", file.name)));
            }
            if !is_lowercase_hex_64(&file.sha256) {
                return Err(invalid(&format!(
                    "pins a SHA-256 for {:?} that is not 64 lowercase hex digits: {:?}",
                    file.name, file.sha256
                )));
            }
            pinned.push(PackFile {
                name: file.name,
                sha256: file.sha256,
                size: file.size,
            });
        }
        if !names.contains(PACK_MANIFEST_FILE) {
            return Err(invalid("lists no pack.json"));
        }

        Ok(Self {
            id,
            name,
            version,
            exe,
            source_lang,
            url,
            size_bytes,
            files: pinned,
        })
    }
}

// ---- the raw catalog shape (strict: an unknown field is a catalog this
// build does not understand, and drift must be a named error, never
// silently ignored — the same rule as the Model Pack manifest) ----

/// The format number alone, read when the strict parse fails.
#[derive(Deserialize)]
struct RawFormat {
    schema: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCatalog {
    schema: u32,
    packs: Vec<RawEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEntry {
    id: String,
    name: String,
    version: String,
    exe: Option<String>,
    source_lang: Option<String>,
    url: String,
    size_bytes: u64,
    files: Vec<RawFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    name: String,
    sha256: String,
    size: u64,
}

/// Whether `text` names a format this build does not read. Only the number
/// is looked at, so it answers even when the rest of the file is not
/// something this build understands.
fn another_format(text: &str) -> Option<CatalogError> {
    let format: RawFormat = serde_json::from_str(text).ok()?;
    (format.schema != CATALOG_SCHEMA).then_some(CatalogError::Schema {
        found: format.schema,
        supported: CATALOG_SCHEMA,
    })
}

/// Whether `id` matches `^[a-z0-9]+(-[a-z0-9]+)*$` — the spelling that is
/// safe as a folder name under the packs root.
fn is_folder_id(id: &str) -> bool {
    !id.is_empty()
        && id.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// Whether `url` is absolute with the scheme `https`. It is judged by the
/// parser the transport hands it to, so what passes here is exactly what a
/// GET can take.
fn is_https_url(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|parsed| parsed.scheme() == "https")
}

/// Whether a pinned file's name is one plain component: no separator of
/// either kind, no colon, not a dotfile. The installer extracts each file
/// to `staging.join(name)` without creating a parent, so a name with a
/// separator could never extract.
fn is_flat_name(name: &str) -> bool {
    validate_entry_name(name).is_ok() && !name.contains('/')
}

fn is_lowercase_hex_64(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

// ---- what is on disk ----

/// How the pack's folder under the packs root stands against the catalog's
/// pins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstalledState {
    /// No `pack.json` under `<packs_root>/<id>/`.
    NotInstalled,
    /// Every pinned file is present with its size and hash.
    Current,
    /// A `pack.json` is there and at least one pinned file is absent or differs.
    Update,
}

/// Reads the pack's folder against the entry's pins, from disk alone. No
/// `pack.json` in the folder is [`InstalledState::NotInstalled`] whatever
/// else is there — the same test [`crate::translation_pack::discover`] makes
/// before it lists a pack, so a pack the Profiles tab can bind to never
/// reads as not installed. Hashing every pinned file is what makes an
/// edited pack read as [`InstalledState::Update`] with no state file.
pub fn installed_state(entry: &CatalogEntry, packs_root: &Path) -> InstalledState {
    let dir = packs_root.join(&entry.id);
    if !dir.join(PACK_MANIFEST_FILE).is_file() {
        return InstalledState::NotInstalled;
    }
    let every_pin_matches = entry
        .files
        .iter()
        .all(|file| file_state(&dir, file) == FileState::Ready);
    if every_pin_matches {
        InstalledState::Current
    } else {
        InstalledState::Update
    }
}

// ---- errors ----

/// The catalog's named errors, each diagnosable from its message alone.
#[derive(Debug, thiserror::Error)]
pub enum CatalogError {
    /// The list could not be reached or read whole: DNS, refused, TLS, a
    /// connection that failed mid-transfer, or no answer within the time
    /// limit. The string is the reason.
    #[error("cannot reach the pack list: {0}")]
    Fetch(String),
    /// The source answered with a status outside 2xx, for the list or for
    /// an archive.
    #[error("the source answered HTTP {0}")]
    Status(u16),
    /// A body streamed past its cap; `what` names the body.
    #[error("the {what} is larger than the {limit}-byte limit")]
    TooLarge { what: &'static str, limit: u64 },
    /// The text is not JSON, a field is missing, or a field is one this
    /// build does not know. The string is serde's message.
    #[error("the pack list is not valid: {0}")]
    Parse(String),
    /// The catalog was written for another format than this build reads,
    /// so the app is older than the catalog.
    #[error("the pack list is format {found} and this Langception reads format {supported}. Update Langception to see the latest packs.")]
    Schema { found: u32, supported: u32 },
    /// A pack broke a rule of the format. The string names the pack and
    /// the rule.
    #[error("the pack list is not valid: {0}")]
    Invalid(String),
    /// The archive could not be fetched, read whole, or written to the
    /// file the caller named. The string is the reason.
    #[error("the download failed: {0}")]
    Download(String),
    /// The archive failed its pins or could not be landed; the installer's
    /// own message shows through.
    #[error(transparent)]
    Install(#[from] PackError),
}

// ---- the transport side: read the list, download one archive ----

/// The catalog at `url`: one GET, a 30 second timeout, a size cap, a
/// parse. The time limit covers the whole exchange, connect to last byte.
pub async fn fetch_catalog(
    transport: &dyn PackTransport,
    url: &str,
) -> Result<Catalog, CatalogError> {
    fetch_catalog_within(transport, url, CATALOG_TIMEOUT).await
}

/// [`fetch_catalog`] with the time limit as a parameter, so a test can
/// drive a stall in milliseconds instead of half a minute.
async fn fetch_catalog_within(
    transport: &dyn PackTransport,
    url: &str,
    timeout: Duration,
) -> Result<Catalog, CatalogError> {
    let fetched = async {
        let mut response = transport
            .fetch(url)
            .await
            .map_err(|error| CatalogError::Fetch(error.detail))?;
        if !is_success(response.status) {
            return Err(CatalogError::Status(response.status));
        }
        let mut bytes = Vec::new();
        read_capped(response.body.as_mut(), MAX_CATALOG_BYTES, &mut |chunk| {
            bytes.extend_from_slice(chunk);
            Ok(())
        })
        .await
        .map_err(catalog_body_error)?;
        Ok::<_, CatalogError>(bytes)
    };
    let bytes = tokio::time::timeout(timeout, fetched)
        .await
        .map_err(|_| CatalogError::Fetch(format!("no whole answer within {timeout:?}")))?;
    let text = String::from_utf8(bytes?)
        .map_err(|e| CatalogError::Parse(format!("the text is not UTF-8: {e}")))?;
    Catalog::parse(&text)
}

/// Streams the entry's archive into `archive` (created or truncated). The
/// caller names the path and removes the file on every exit path: a body
/// that stops short leaves a partial file behind, which says nothing about
/// the pack. A status outside 2xx is [`CatalogError::Status`]; a body over
/// [`MAX_ARCHIVE_BYTES`] is cut off at the first chunk past the cap.
pub async fn download_pack(
    transport: &dyn PackTransport,
    entry: &CatalogEntry,
    archive: &Path,
) -> Result<(), CatalogError> {
    download_pack_within(
        transport,
        entry,
        archive,
        MAX_ARCHIVE_BYTES,
        ARCHIVE_TIMEOUT,
    )
    .await
}

/// [`download_pack`] with the cap and the time limit as parameters, so a
/// test can drive both with small numbers.
async fn download_pack_within(
    transport: &dyn PackTransport,
    entry: &CatalogEntry,
    archive: &Path,
    limit: u64,
    timeout: Duration,
) -> Result<(), CatalogError> {
    let downloaded = async {
        let mut response = transport
            .fetch(&entry.url)
            .await
            .map_err(|error| CatalogError::Download(error.to_string()))?;
        if !is_success(response.status) {
            return Err(CatalogError::Status(response.status));
        }
        let file = fs::File::create(archive)
            .map_err(|e| CatalogError::Download(format!("{}: {e}", archive.display())))?;
        let mut writer = BufWriter::new(file);
        read_capped(response.body.as_mut(), limit, &mut |chunk| writer.write_all(chunk))
            .await
            .map_err(|fault| archive_body_error(fault, limit))?;
        writer
            .flush()
            .map_err(BodyFault::Io)
            .map_err(|fault| archive_body_error(fault, limit))?;
        Ok::<_, CatalogError>(())
    };
    tokio::time::timeout(timeout, downloaded)
        .await
        .map_err(|_| CatalogError::Download(format!("no whole archive within {timeout:?}")))?
}

/// Verifies and lands the archive at `<packs_root>/<id>/`: every pinned
/// file's size and hash is checked in a staging directory beside
/// `packs_root` before anything moves into the pack's folder. A rejected
/// archive leaves the packs root and its siblings as they were.
pub fn install_pack(
    entry: &CatalogEntry,
    archive: &Path,
    packs_root: &Path,
) -> Result<(), CatalogError> {
    install_pinned_archive(
        archive,
        &entry.id,
        &entry.files,
        &packs_root.join(&entry.id),
        packs_root,
    )?;
    Ok(())
}

/// Why a body stopped before its end while being read.
enum BodyFault {
    /// More bytes arrived than the caller allows.
    TooLarge,
    /// The source connection failed mid-transfer, or the sink could not
    /// take the bytes.
    Io(std::io::Error),
}

/// Streams one body into `sink` chunk by chunk. A body that streams past
/// `limit` is cut off at the first chunk over it, so the cap bounds what
/// reaches the sink, not only what is kept.
async fn read_capped(
    body: &mut dyn PackBody,
    limit: u64,
    sink: &mut (dyn FnMut(&[u8]) -> std::io::Result<()> + Send),
) -> Result<(), BodyFault> {
    let mut taken = 0u64;
    while let Some(chunk) = body.next_chunk().await.map_err(BodyFault::Io)? {
        taken += chunk.len() as u64;
        if taken > limit {
            return Err(BodyFault::TooLarge);
        }
        sink(&chunk).map_err(BodyFault::Io)?;
    }
    Ok(())
}

fn is_success(status: u16) -> bool {
    status / 100 == 2
}

fn catalog_body_error(fault: BodyFault) -> CatalogError {
    match fault {
        BodyFault::TooLarge => CatalogError::TooLarge {
            what: "pack list",
            limit: MAX_CATALOG_BYTES,
        },
        BodyFault::Io(error) => CatalogError::Fetch(format!(
            "the connection failed mid-transfer: {error}"
        )),
    }
}

fn archive_body_error(fault: BodyFault, limit: u64) -> CatalogError {
    match fault {
        BodyFault::TooLarge => CatalogError::TooLarge {
            what: "pack archive",
            limit,
        },
        BodyFault::Io(error) => CatalogError::Download(format!(
            "the transfer failed mid-stream: {error}"
        )),
    }
}

#[cfg(test)]
mod tests {
    //! The catalog end to end against a scripted transport, no network:
    //! every parse rule, the three installed states read from a temp packs
    //! root, the two fetches under their caps, and the install that
    //! [`crate::translation_pack::discover`] then lists. The archives are
    //! built in memory over a two-file pack, the way the Model Pack tests
    //! build theirs.

    use super::*;
    use crate::model_packs::{residue_dir_sibling, sweep_residue};
    use crate::pack_downloader::{HttpPackTransport, PackFetchError, PackResponse};
    use crate::translation_pack::{discover, PackSelection, TranslationPack};
    use async_trait::async_trait;
    use sha2::{Digest, Sha256};
    use serde_json::{json, Value};
    use std::collections::VecDeque;
    use std::io::Cursor;
    use std::sync::Mutex;
    use tokio::time::{timeout, Duration};

    const CATALOG_URL: &str = "https://raw.githubusercontent.com/intception-app/langception/catalog.json";

    const HEX_A: &str = "1111111111111111111111111111111111111111111111111111111111111111";
    /// 64 hex digits with letters in it, so an uppercase copy differs.
    const HEX_AB: &str = "abababababababababababababababababababababababababababababababab";

    const AWAIT: Duration = Duration::from_secs(5);

    /// A unique temp directory per test, removed on drop.
    struct Scratch {
        path: std::path::PathBuf,
    }

    impl Scratch {
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir().join(format!("pack-catalog-{}-{tag}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    // ---- the scripted transport ----

    /// One scripted answer to a fetch.
    enum Reply {
        /// The source cannot be reached.
        Unreachable(&'static str),
        /// An HTTP answer with this status and an empty body.
        Status(u16),
        /// A success answer streaming these chunks.
        Body(Vec<Vec<u8>>),
        /// A success answer whose body never yields a chunk and never ends.
        HangingBody,
        /// The fetch itself never answers.
        Silent,
    }

    /// Answers each fetch with the next scripted reply, and records every
    /// URL it was asked for.
    struct Scripted {
        replies: Mutex<VecDeque<Reply>>,
        contacted: Mutex<Vec<String>>,
    }

    impl Scripted {
        fn new(replies: Vec<Reply>) -> Self {
            Self {
                replies: Mutex::new(replies.into()),
                contacted: Mutex::new(Vec::new()),
            }
        }

        fn contacted(&self) -> Vec<String> {
            self.contacted.lock().unwrap().clone()
        }

        fn response(status: u16, body: ScriptedBody) -> PackResponse {
            PackResponse {
                status,
                content_length: None,
                body: Box::new(body),
            }
        }
    }

    #[async_trait]
    impl PackTransport for Scripted {
        async fn fetch(&self, url: &str) -> Result<PackResponse, PackFetchError> {
            self.contacted.lock().unwrap().push(url.to_string());
            let reply = self
                .replies
                .lock()
                .unwrap()
                .pop_front()
                .expect("every fetch is scripted");
            match reply {
                Reply::Unreachable(detail) => Err(PackFetchError {
                    url: url.to_string(),
                    detail: detail.to_string(),
                }),
                Reply::Status(status) => Ok(Self::response(
                    status,
                    ScriptedBody::Chunks(VecDeque::new()),
                )),
                Reply::Body(chunks) => Ok(Self::response(
                    200,
                    ScriptedBody::Chunks(chunks.into()),
                )),
                Reply::HangingBody => Ok(Self::response(200, ScriptedBody::Hanging)),
                Reply::Silent => std::future::pending().await,
            }
        }
    }

    enum ScriptedBody {
        Chunks(VecDeque<Vec<u8>>),
        Hanging,
    }

    #[async_trait]
    impl PackBody for ScriptedBody {
        async fn next_chunk(&mut self) -> std::io::Result<Option<Vec<u8>>> {
            match self {
                Self::Chunks(chunks) => Ok(chunks.pop_front()),
                Self::Hanging => std::future::pending().await,
            }
        }
    }

    // ---- catalog text, built structurally ----

    fn json_file(name: &str, sha256: &str, size: u64) -> Value {
        json!({ "name": name, "sha256": sha256, "size": size })
    }

    /// A valid entry for pack `id`, with neither optional field present
    /// and a zero-size file among the pins.
    fn valid_entry(id: &str) -> Value {
        json!({
            "id": id,
            "name": "Reverse: 1999",
            "version": "1.0.0",
            "url": format!("https://raw.githubusercontent.com/intception-app/langception/main/translation-pack-releases/{id}-1.0.0.zip"),
            "size_bytes": 319_488,
            "files": [
                json_file("pack.json", HEX_A, 1_485),
                json_file("ch-1.jsonl", HEX_AB, 0),
            ]
        })
    }

    /// The catalog text listing `entries` in the order given.
    fn catalog_text(schema: u32, packs: &[Value]) -> String {
        format!(
            "{{\"schema\": {schema}, \"packs\": {}}}",
            serde_json::to_string(packs).unwrap()
        )
    }

    // ---- a pack's files, pins and archives ----

    fn sha256(bytes: &[u8]) -> String {
        let digest = Sha256::digest(bytes);
        let mut out = String::with_capacity(64);
        for byte in digest {
            out.push_str(&format!("{byte:02x}"));
        }
        out
    }

    /// A two-file pack as a publishable folder holds it: the manifest and
    /// one chapter of two lines.
    fn pack_files(id: &str) -> Vec<(String, Vec<u8>)> {
        let manifest = format!(
            r#"{{"id": "{id}", "name": "Game", "source_lang": "en", "target_lang": "th", "version": "1.0.0"}}"#
        );
        let chapter = "{\"en\": \"Hello there.\", \"th\": \"สวัสดี\"}\n{\"en\": \"Goodbye.\", \"th\": \"ลาก่อน\"}\n";
        vec![
            ("pack.json".to_string(), manifest.into_bytes()),
            ("ch-1.jsonl".to_string(), chapter.as_bytes().to_vec()),
        ]
    }

    /// A catalog entry pinning exactly these files.
    fn entry_pinning(id: &str, files: &[(String, Vec<u8>)]) -> CatalogEntry {
        CatalogEntry {
            id: id.to_string(),
            name: "Game".to_string(),
            version: "1.0.0".to_string(),
            exe: Some("game.exe".to_string()),
            source_lang: Some("en".to_string()),
            url: format!("https://example.com/{id}-1.0.0.zip"),
            size_bytes: 319_488,
            files: files
                .iter()
                .map(|(name, bytes)| PackFile {
                    name: name.clone(),
                    sha256: sha256(bytes),
                    size: bytes.len() as u64,
                })
                .collect(),
        }
    }

    /// A zip of (name, bytes) entries, deflated the way a published pack
    /// archive is written.
    fn zip_bytes<N: AsRef<str>, B: AsRef<[u8]>>(entries: &[(N, B)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, bytes) in entries {
            zip.start_file(name.as_ref(), options).unwrap();
            zip.write_all(bytes.as_ref()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn as_entries(files: &[(String, Vec<u8>)]) -> Vec<(&str, &[u8])> {
        files
            .iter()
            .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
            .collect()
    }

    fn write_files(dir: &Path, files: &[(String, Vec<u8>)]) {
        fs::create_dir_all(dir).unwrap();
        for (name, bytes) in files {
            fs::write(dir.join(name), bytes).unwrap();
        }
    }

    /// Every path under `dir`, relative and sorted — what a rejected
    /// install is compared before and after.
    fn tree(dir: &Path) -> Vec<String> {
        fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
            let Ok(entries) = fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let path = format!("{prefix}{name}");
                if entry.path().is_dir() {
                    out.push(format!("{path}/"));
                    walk(&entry.path(), &format!("{path}/"), out);
                } else {
                    out.push(path);
                }
            }
        }
        let mut out = Vec::new();
        walk(dir, "", &mut out);
        out.sort();
        out
    }

    fn the_pack_id() -> &'static str {
        "reverse-1999"
    }

    // ---- parse ----

    #[test]
    fn a_minimum_catalog_parses_into_its_entry() {
        let text = catalog_text(CATALOG_SCHEMA, &[valid_entry(the_pack_id())]);
        let catalog = Catalog::parse(&text).unwrap();
        let expected = CatalogEntry {
            id: the_pack_id().to_string(),
            name: "Reverse: 1999".to_string(),
            version: "1.0.0".to_string(),
            exe: None,
            source_lang: None,
            url: "https://raw.githubusercontent.com/intception-app/langception/main/translation-pack-releases/reverse-1999-1.0.0.zip".to_string(),
            size_bytes: 319_488,
            files: vec![
                PackFile { name: "pack.json".to_string(), sha256: HEX_A.to_string(), size: 1_485 },
                PackFile { name: "ch-1.jsonl".to_string(), sha256: HEX_AB.to_string(), size: 0 },
            ],
        };
        assert_eq!(catalog.packs(), std::slice::from_ref(&expected));
        assert_eq!(catalog.get(the_pack_id()), Some(&expected));
        assert_eq!(catalog.get("other"), None);
    }

    #[test]
    fn exe_and_source_lang_are_carried_when_present() {
        let mut entry = valid_entry(the_pack_id());
        entry["exe"] = json!("reverse1999.exe");
        entry["source_lang"] = json!("en");
        let catalog = Catalog::parse(&catalog_text(CATALOG_SCHEMA, &[entry])).unwrap();
        assert_eq!(catalog.packs()[0].exe.as_deref(), Some("reverse1999.exe"));
        assert_eq!(catalog.packs()[0].source_lang.as_deref(), Some("en"));
    }

    #[test]
    fn an_empty_pack_list_parses() {
        let catalog = Catalog::parse(r#"{"schema": 1, "packs": []}"#).unwrap();
        assert!(catalog.packs().is_empty());
        assert_eq!(catalog, Catalog::default());
    }

    #[test]
    fn entries_sort_by_id_whatever_the_file_order() {
        let listed = ["zeta-game", "alpha", "mid", "alpha-2"].map(valid_entry);
        let catalog = Catalog::parse(&catalog_text(CATALOG_SCHEMA, &listed)).unwrap();
        let ids: Vec<&str> = catalog.packs().iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids, ["alpha", "alpha-2", "mid", "zeta-game"]);
    }

    #[test]
    fn get_finds_every_pack_however_many_the_list_holds() {
        let listed = ["alpha-2", "mid", "zeta-game", "a", "zz", "m"].map(valid_entry);
        let catalog = Catalog::parse(&catalog_text(CATALOG_SCHEMA, &listed)).unwrap();
        for entry in catalog.packs() {
            assert_eq!(catalog.get(&entry.id), Some(entry), "{} finds itself", entry.id);
        }
        // An id that sorts between listed ones is absent, not a neighbor's.
        for absent in ["alpha", "alpha-1", "b", "mi", "n", "zzz"] {
            assert_eq!(catalog.get(absent), None, "{absent} is not in the list");
        }
    }

    #[test]
    fn a_pack_listed_twice_is_a_named_error() {
        let listed = [valid_entry("one"), valid_entry("two"), valid_entry("one")];
        let error = Catalog::parse(&catalog_text(CATALOG_SCHEMA, &listed)).unwrap_err();
        match error {
            CatalogError::Invalid(message) => {
                assert!(message.contains(r#""one""#), "{message}");
            }
            other => panic!("expected Invalid, got {other:?}"),
        }
    }

    /// One way to break one rule of an otherwise valid entry.
    type RuleBreak = fn(&mut Value);

    /// Each case breaks one rule of one pack, and nothing else, so only
    /// that pack's rule can be the one that fires.
    #[test]
    fn a_broken_pack_rule_is_an_invalid_error_naming_the_pack() {
        let cases: &[(&str, RuleBreak)] = &[
            ("an uppercase id", |entry| entry["id"] = json!("Reverse-1999")),
            ("an id with an underscore", |entry| entry["id"] = json!("reverse_1999")),
            ("an id with a doubled dash", |entry| entry["id"] = json!("reverse--1999")),
            ("an id that starts with a dash", |entry| entry["id"] = json!("-reverse")),
            ("an id that ends with a dash", |entry| entry["id"] = json!("reverse-")),
            ("an id with a slash", |entry| entry["id"] = json!("reverse/1999")),
            ("an empty id", |entry| entry["id"] = json!("")),
            ("a blank name", |entry| entry["name"] = json!("  \t")),
            ("a blank version", |entry| entry["version"] = json!("")),
            ("an http url", |entry| entry["url"] = json!("http://example.com/a.zip")),
            ("a relative url", |entry| entry["url"] = json!("translation-pack-releases/a.zip")),
            ("an ftp url", |entry| entry["url"] = json!("ftp://example.com/a.zip")),
            ("a bare scheme", |entry| entry["url"] = json!("https://")),
            ("a zero size_bytes", |entry| entry["size_bytes"] = json!(0)),
            ("no files", |entry| entry["files"] = json!([])),
            ("no pack.json among the files", |entry| {
                entry["files"] = json!([json_file("ch-1.jsonl", HEX_AB, 1)])
            }),
            ("a file listed twice", |entry| {
                entry["files"] = json!([json_file("pack.json", HEX_A, 1), json_file("pack.json", HEX_A, 1)])
            }),
            ("a file under a folder", |entry| entry["files"][1]["name"] = json!("ch/ch-1.jsonl")),
            ("a file behind a backslash", |entry| entry["files"][1]["name"] = json!(r"ch\ch-1.jsonl")),
            ("a dotfile", |entry| entry["files"][1]["name"] = json!(".hidden")),
            ("a parent reference", |entry| entry["files"][1]["name"] = json!("..")),
            ("a drive or alternate-stream colon", |entry| entry["files"][1]["name"] = json!("C:pack.json")),
            ("an empty file name", |entry| entry["files"][1]["name"] = json!("")),
            ("a short hash", |entry| entry["files"][1]["sha256"] = json!(&HEX_AB[..63])),
            ("an uppercase hash", |entry| entry["files"][1]["sha256"] = json!(HEX_AB.to_uppercase())),
            ("a hash that is not hex", |entry| entry["files"][1]["sha256"] = json!("g".repeat(64))),
        ];
        for (case, break_rule) in cases {
            let mut entry = valid_entry(the_pack_id());
            break_rule(&mut entry);
            let error = Catalog::parse(&catalog_text(CATALOG_SCHEMA, &[entry.clone()])).unwrap_err();
            let CatalogError::Invalid(message) = &error else {
                panic!("{case}: expected Invalid, got {error:?}");
            };
            let id = entry["id"].as_str().unwrap();
            assert!(
                message.contains(id),
                "{case}: the message must name the pack {id:?}: {message}"
            );
        }
    }

    #[test]
    fn an_unknown_or_missing_field_is_a_parse_error() {
        let cases: &[(&str, String)] = &[
            ("an unknown field on the catalog", r#"{"schema": 1, "packs": [], "note": "x"}"#.to_string()),
            ("a field the catalog lacks", r#"{"schema": 1}"#.to_string()),
            ("an unknown field on a pack", {
                let mut entry = valid_entry(the_pack_id());
                entry["note"] = json!("x");
                catalog_text(CATALOG_SCHEMA, &[entry])
            }),
            ("a field a pack lacks", {
                let mut entry = valid_entry(the_pack_id());
                entry.as_object_mut().unwrap().remove("url");
                catalog_text(CATALOG_SCHEMA, &[entry])
            }),
            ("an unknown field on a file", {
                let mut entry = valid_entry(the_pack_id());
                entry["files"][0]["note"] = json!("x");
                catalog_text(CATALOG_SCHEMA, &[entry])
            }),
            ("a negative size_bytes", {
                let mut entry = valid_entry(the_pack_id());
                entry["size_bytes"] = json!(-1);
                catalog_text(CATALOG_SCHEMA, &[entry])
            }),
            ("a size_bytes in quotes", {
                let mut entry = valid_entry(the_pack_id());
                entry["size_bytes"] = json!("319488");
                catalog_text(CATALOG_SCHEMA, &[entry])
            }),
        ];
        for (case, text) in cases {
            let error = Catalog::parse(text).unwrap_err();
            assert!(
                matches!(error, CatalogError::Parse(_)),
                "{case}: expected Parse, got {error:?}"
            );
        }
    }

    #[test]
    fn text_that_is_not_json_is_a_parse_error() {
        let error = Catalog::parse(r#"{"schema": 1, "packs": [{"id": "a""#).unwrap_err();
        assert!(matches!(error, CatalogError::Parse(_)), "{error:?}");
        let error = Catalog::parse("<html>Not found</html>").unwrap_err();
        assert!(matches!(error, CatalogError::Parse(_)), "{error:?}");
    }

    #[test]
    fn another_format_number_is_the_schema_error_whatever_else_is_wrong() {
        let cases = [
            (0, catalog_text(0, &[])),
            (2, catalog_text(2, &[valid_entry(the_pack_id())])),
            (
                7,
                r#"{"schema": 7, "packs": [], "a_field_this_build_does_not_know": 1}"#.to_string(),
            ),
        ];
        for (found, text) in cases {
            let error = Catalog::parse(&text).unwrap_err();
            assert_eq!(
                error.to_string(),
                format!(
                    "the pack list is format {found} and this Langception reads format 1. Update Langception to see the latest packs."
                )
            );
            assert!(
                matches!(error, CatalogError::Schema { found: actual, supported: 1 } if actual == found),
                "{error:?}"
            );
        }
    }

    #[test]
    fn a_format_number_that_is_not_a_number_is_a_parse_error() {
        let text = r#"{"schema": "1", "packs": []}"#;
        let error = Catalog::parse(text).unwrap_err();
        assert!(matches!(error, CatalogError::Parse(_)), "{error:?}");
    }

    // ---- installed state ----

    #[test]
    fn no_pack_json_under_the_pack_folder_reads_not_installed() {
        let scratch = Scratch::new("state-not-installed");
        let files = pack_files(the_pack_id());
        let entry = entry_pinning(the_pack_id(), &files);
        let packs_root = scratch.path.join("translation_packs");

        // A root that does not exist yet, a root without the pack, and a
        // pack folder that holds a chapter but no manifest.
        assert_eq!(installed_state(&entry, &packs_root), InstalledState::NotInstalled);
        fs::create_dir_all(&packs_root).unwrap();
        assert_eq!(installed_state(&entry, &packs_root), InstalledState::NotInstalled);
        let dir = packs_root.join(the_pack_id());
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("ch-1.jsonl"), &files[1].1).unwrap();
        assert_eq!(installed_state(&entry, &packs_root), InstalledState::NotInstalled);
    }

    #[test]
    fn every_pinned_file_verifying_reads_current() {
        let scratch = Scratch::new("state-current");
        let files = pack_files(the_pack_id());
        let entry = entry_pinning(the_pack_id(), &files);
        let packs_root = scratch.path.join("translation_packs");
        write_files(&packs_root.join(the_pack_id()), &files);
        assert_eq!(installed_state(&entry, &packs_root), InstalledState::Current);
    }

    #[test]
    fn an_edited_or_missing_pinned_file_reads_update() {
        let scratch = Scratch::new("state-update");
        let files = pack_files(the_pack_id());
        let entry = entry_pinning(the_pack_id(), &files);
        let packs_root = scratch.path.join("translation_packs");
        let dir = packs_root.join(the_pack_id());
        write_files(&dir, &files);

        // An edited chapter, the same length so only the hash can tell.
        let mut edited = files[1].1.clone();
        let last = edited.len() - 1;
        edited[last] = b'\n';
        edited[last - 1] = b'.';
        fs::write(dir.join("ch-1.jsonl"), &edited).unwrap();
        assert_eq!(installed_state(&entry, &packs_root), InstalledState::Update);

        // A chapter that grew.
        fs::write(dir.join("ch-1.jsonl"), [&files[1].1[..], b"{}\n"].concat()).unwrap();
        assert_eq!(installed_state(&entry, &packs_root), InstalledState::Update);

        // A chapter that is gone.
        fs::write(dir.join("ch-1.jsonl"), &files[1].1).unwrap();
        fs::remove_file(dir.join("ch-1.jsonl")).unwrap();
        assert_eq!(installed_state(&entry, &packs_root), InstalledState::Update);

        // The manifest itself differs from the catalog's.
        write_files(&dir, &files);
        fs::write(dir.join("pack.json"), "{}").unwrap();
        assert_eq!(installed_state(&entry, &packs_root), InstalledState::Update);
    }

    // ---- fetch_catalog ----

    fn catalog_body() -> Vec<Vec<u8>> {
        let text = catalog_text(CATALOG_SCHEMA, &[valid_entry(the_pack_id())]);
        // Three unequal chunks: the body is assembled, not read whole.
        let (a, rest) = text.split_at(17);
        let (b, c) = rest.split_at(40);
        vec![
            a.as_bytes().to_vec(),
            b.as_bytes().to_vec(),
            c.as_bytes().to_vec(),
        ]
    }

    #[tokio::test]
    async fn the_catalog_is_fetched_from_its_url_and_parsed() {
        let transport = Scripted::new(vec![Reply::Body(catalog_body())]);
        let catalog = fetch_catalog(&transport, CATALOG_URL).await.unwrap();
        assert_eq!(catalog.packs().len(), 1);
        assert_eq!(catalog.packs()[0].id, the_pack_id());
        assert_eq!(transport.contacted(), [CATALOG_URL]);
    }

    #[tokio::test]
    async fn an_error_status_answering_the_catalog_is_reported_as_the_status() {
        let transport = Scripted::new(vec![Reply::Status(404)]);
        let error = fetch_catalog(&transport, CATALOG_URL).await.unwrap_err();
        assert!(matches!(error, CatalogError::Status(404)), "{error:?}");
    }

    #[tokio::test]
    async fn a_catalog_body_over_the_cap_is_refused() {
        let over_the_cap = MAX_CATALOG_BYTES + 1;
        let mut chunks: Vec<Vec<u8>> = vec![vec![0u8; 256 * 1024]; 4];
        chunks.push(vec![0u8; (over_the_cap - 4 * 256 * 1024) as usize]);
        let transport = Scripted::new(vec![Reply::Body(chunks)]);
        let error = fetch_catalog(&transport, CATALOG_URL).await.unwrap_err();
        assert_eq!(
            error.to_string(),
            format!(
                "the pack list is larger than the {MAX_CATALOG_BYTES}-byte limit"
            )
        );
        assert!(
            matches!(error, CatalogError::TooLarge { what: "pack list", limit } if limit == MAX_CATALOG_BYTES),
            "{error:?}"
        );
    }

    #[tokio::test]
    async fn a_catalog_body_that_does_not_parse_is_a_parse_error() {
        let transport = Scripted::new(vec![Reply::Body(vec![b"{\"schema\": ".to_vec()])]);
        let error = fetch_catalog(&transport, CATALOG_URL).await.unwrap_err();
        assert!(matches!(error, CatalogError::Parse(_)), "{error:?}");
    }

    #[tokio::test]
    async fn an_unreachable_or_dropped_catalog_source_is_a_fetch_error() {
        let transport = Scripted::new(vec![Reply::Unreachable("dns error")]);
        let error = fetch_catalog(&transport, CATALOG_URL).await.unwrap_err();
        assert!(
            matches!(error, CatalogError::Fetch(ref reason) if reason == "dns error"),
            "{error:?}"
        );
        assert_eq!(
            error.to_string(),
            "cannot reach the pack list: dns error"
        );

        let transport = Scripted::new(vec![Reply::Body(catalog_body())]);
        let transport = DroppedBody { inner: transport };
        let error = fetch_catalog(&transport, CATALOG_URL).await.unwrap_err();
        assert!(matches!(error, CatalogError::Fetch(_)), "{error:?}");
    }

    /// A transport whose body yields one chunk and then fails, the way a
    /// connection drops mid-transfer.
    struct DroppedBody {
        inner: Scripted,
    }

    #[async_trait]
    impl PackTransport for DroppedBody {
        async fn fetch(&self, url: &str) -> Result<PackResponse, PackFetchError> {
            let mut response = self.inner.fetch(url).await?;
            response.body = Box::new(ChunksThenError {
                chunks: vec![b"{\"schema\"".to_vec()].into(),
            });
            Ok(response)
        }
    }

    struct ChunksThenError {
        chunks: VecDeque<Vec<u8>>,
    }

    #[async_trait]
    impl PackBody for ChunksThenError {
        async fn next_chunk(&mut self) -> std::io::Result<Option<Vec<u8>>> {
            match self.chunks.pop_front() {
                Some(chunk) => Ok(Some(chunk)),
                None => Err(std::io::Error::other("connection reset")),
            }
        }
    }

    #[tokio::test]
    async fn a_catalog_source_that_stalls_is_abandoned_at_the_time_limit() {
        let stalled = [
            Scripted::new(vec![Reply::HangingBody]),
            Scripted::new(vec![Reply::Silent]),
        ];
        for transport in stalled {
            let attempt = fetch_catalog_within(&transport, CATALOG_URL, Duration::from_millis(100));
            let error = timeout(AWAIT, attempt)
                .await
                .expect("the time limit must end the wait")
                .unwrap_err();
            assert!(matches!(error, CatalogError::Fetch(_)), "{error:?}");
        }
    }

    // ---- download_pack ----

    fn the_entry() -> CatalogEntry {
        entry_pinning(the_pack_id(), &pack_files(the_pack_id()))
    }

    #[tokio::test]
    async fn the_archive_lands_as_sent_and_replaces_what_was_there() {
        let scratch = Scratch::new("download-lands");
        let archive = scratch.path.join("download.zip");
        fs::write(&archive, b"an earlier attempt's bytes").unwrap();
        let sent: Vec<u8> = (0..=255u8).cycle().take(70_000).collect();
        let chunks: Vec<Vec<u8>> = vec![sent[..10].to_vec(), sent[10..65_536].to_vec(), sent[65_536..].to_vec()];

        let transport = Scripted::new(vec![Reply::Body(chunks)]);
        download_pack(&transport, &the_entry(), &archive).await.unwrap();

        assert_eq!(fs::read(&archive).unwrap(), sent);
        assert_eq!(transport.contacted(), [the_entry().url]);
    }

    #[tokio::test]
    async fn an_error_status_answering_the_archive_is_reported_as_the_status() {
        let scratch = Scratch::new("download-status");
        let archive = scratch.path.join("download.zip");
        let transport = Scripted::new(vec![Reply::Status(404)]);
        let error = download_pack(&transport, &the_entry(), &archive).await.unwrap_err();
        assert!(matches!(error, CatalogError::Status(404)), "{error:?}");
        assert_eq!(error.to_string(), "the source answered HTTP 404");
    }

    #[tokio::test]
    async fn an_archive_over_its_cap_is_refused_and_the_file_stays_under_the_cap() {
        let scratch = Scratch::new("download-cap");
        let archive = scratch.path.join("download.zip");
        let transport = Scripted::new(vec![Reply::Body(vec![b"01234".to_vec(), b"56789".to_vec()])]);
        let error = download_pack_within(&transport, &the_entry(), &archive, 8, AWAIT)
            .await
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "the pack archive is larger than the 8-byte limit"
        );
        assert!(
            fs::metadata(&archive).map(|meta| meta.len()).unwrap() <= 8,
            "nothing past the cap reaches the file"
        );
    }

    #[tokio::test]
    async fn an_unreachable_or_dropped_archive_source_is_a_download_error() {
        let scratch = Scratch::new("download-unreachable");
        let archive = scratch.path.join("download.zip");

        let transport = Scripted::new(vec![Reply::Unreachable("connection refused")]);
        let error = download_pack(&transport, &the_entry(), &archive).await.unwrap_err();
        assert!(
            matches!(error, CatalogError::Download(ref reason) if reason.contains("connection refused")),
            "{error:?}"
        );
        assert!(
            error.to_string().starts_with("the download failed: "),
            "{error}"
        );

        let transport = Scripted::new(vec![Reply::Body(vec![b"PK".to_vec()])]);
        let transport = DroppedBody { inner: transport };
        let error = download_pack(&transport, &the_entry(), &archive).await.unwrap_err();
        assert!(matches!(error, CatalogError::Download(_)), "{error:?}");
    }

    #[tokio::test]
    async fn an_archive_source_that_stalls_is_abandoned_at_the_time_limit() {
        let scratch = Scratch::new("download-stall");
        let archive = scratch.path.join("download.zip");
        let stalled = [
            Scripted::new(vec![Reply::HangingBody]),
            Scripted::new(vec![Reply::Silent]),
        ];
        for transport in stalled {
            let entry = the_entry();
            let attempt = download_pack_within(
                &transport,
                &entry,
                &archive,
                MAX_ARCHIVE_BYTES,
                Duration::from_millis(100),
            );
            let error = timeout(AWAIT, attempt)
                .await
                .expect("the time limit must end the wait")
                .unwrap_err();
            assert!(matches!(error, CatalogError::Download(_)), "{error:?}");
        }
    }

    #[tokio::test]
    async fn an_archive_path_that_cannot_be_written_is_a_download_error() {
        let scratch = Scratch::new("download-unwritable");
        let archive = scratch.path.join("no-such-folder").join("download.zip");
        let transport = Scripted::new(vec![Reply::Body(vec![b"PK".to_vec()])]);
        let error = download_pack(&transport, &the_entry(), &archive).await.unwrap_err();
        assert!(matches!(error, CatalogError::Download(_)), "{error:?}");
    }

    // ---- install_pack ----

    #[test]
    fn a_fresh_install_lands_a_pack_that_discover_lists_and_reads_current() {
        let scratch = Scratch::new("install-fresh");
        let files = pack_files(the_pack_id());
        let entry = entry_pinning(the_pack_id(), &files);
        let packs_root = scratch.path.join("translation_packs");
        let archive = scratch.path.join("reverse-1999-1.0.0.zip");
        fs::write(&archive, zip_bytes(&as_entries(&files))).unwrap();

        install_pack(&entry, &archive, &packs_root).unwrap();

        let listings = discover(&packs_root);
        assert_eq!(listings.len(), 1);
        assert_eq!(listings[0].id, the_pack_id());
        assert_eq!(listings[0].error, None, "the Profiles tab lists it without a warning");
        assert_eq!(listings[0].name, "Game");
        assert_eq!(installed_state(&entry, &packs_root), InstalledState::Current);
        let pack = TranslationPack::load(
            &packs_root,
            &PackSelection { pack: the_pack_id().to_string(), chapter: None },
        )
        .unwrap();
        assert_eq!(pack.len(), 2);
        assert_eq!(tree(&packs_root), ["reverse-1999/", "reverse-1999/ch-1.jsonl", "reverse-1999/pack.json"]);
        assert!(tree(&scratch.path).iter().all(|path| !path.contains(".langception-")), "no residue: {:?}", tree(&scratch.path));
    }

    #[test]
    fn an_install_replaces_a_changed_file_and_reads_current_again() {
        let scratch = Scratch::new("install-update");
        let files = pack_files(the_pack_id());
        let entry = entry_pinning(the_pack_id(), &files);
        let packs_root = scratch.path.join("translation_packs");
        let dir = packs_root.join(the_pack_id());
        write_files(&dir, &files);
        fs::write(dir.join("ch-1.jsonl"), "{}\n").unwrap();
        fs::write(dir.join("my-notes.txt"), "kept: the catalog does not pin it").unwrap();
        assert_eq!(installed_state(&entry, &packs_root), InstalledState::Update);
        let archive = scratch.path.join("reverse-1999-1.0.0.zip");
        fs::write(&archive, zip_bytes(&as_entries(&files))).unwrap();

        install_pack(&entry, &archive, &packs_root).unwrap();

        assert_eq!(fs::read(dir.join("ch-1.jsonl")).unwrap(), files[1].1);
        assert_eq!(installed_state(&entry, &packs_root), InstalledState::Current);
        assert_eq!(
            fs::read_to_string(dir.join("my-notes.txt")).unwrap(),
            "kept: the catalog does not pin it",
            "a file the catalog does not pin is not the install's to touch"
        );
    }

    /// Seeds an older copy of the pack on disk, so a rejection has
    /// something to leave untouched, plus a file beside the packs root, so
    /// the siblings are covered too.
    fn older_pack_root(scratch: &Scratch) -> std::path::PathBuf {
        let packs_root = scratch.path.join("translation_packs");
        let dir = packs_root.join(the_pack_id());
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("pack.json"), r#"{"id": "reverse-1999", "name": "Game"}"#).unwrap();
        fs::write(dir.join("ch-0.jsonl"), "{\"en\": \"Old.\", \"th\": \"เก่า\"}\n").unwrap();
        fs::write(scratch.path.join("beside-the-packs.txt"), "a sibling of the packs root\n").unwrap();
        packs_root
    }

    #[test]
    fn an_archive_missing_a_pinned_file_is_rejected_and_changes_nothing() {
        let scratch = Scratch::new("install-missing");
        let files = pack_files(the_pack_id());
        let entry = entry_pinning(the_pack_id(), &files);
        let packs_root = older_pack_root(&scratch);
        let archive = scratch.path.join("incomplete.zip");
        fs::write(&archive, zip_bytes(&as_entries(&files)[..1])).unwrap();
        let before = tree(&scratch.path);

        let error = install_pack(&entry, &archive, &packs_root).unwrap_err();

        assert!(
            matches!(
                error,
                CatalogError::Install(PackError::EntryMissing { ref file }) if file == "ch-1.jsonl"
            ),
            "{error}"
        );
        assert_eq!(tree(&scratch.path), before, "a rejected archive changes nothing");
    }

    #[test]
    fn an_archive_with_a_wrong_hash_is_rejected_and_changes_nothing() {
        let scratch = Scratch::new("install-wrong-hash");
        let files = pack_files(the_pack_id());
        let entry = entry_pinning(the_pack_id(), &files);
        let packs_root = older_pack_root(&scratch);
        // The chapter's last byte changed: the size pin still passes, so
        // the hash is what rejects.
        let mut tampered = files.clone();
        let last = tampered[1].1.len() - 1;
        tampered[1].1[last] = b' ';
        let archive = scratch.path.join("tampered.zip");
        fs::write(&archive, zip_bytes(&as_entries(&tampered))).unwrap();
        let before = tree(&scratch.path);

        let error = install_pack(&entry, &archive, &packs_root).unwrap_err();

        assert!(
            matches!(
                error,
                CatalogError::Install(PackError::HashMismatch { ref file, .. }) if file == "ch-1.jsonl"
            ),
            "{error}"
        );
        assert_eq!(tree(&scratch.path), before, "a rejected archive changes nothing");
    }

    #[test]
    fn an_archive_under_one_top_level_directory_installs_the_same() {
        let scratch = Scratch::new("install-top-level-dir");
        let files = pack_files(the_pack_id());
        let entry = entry_pinning(the_pack_id(), &files);
        let packs_root = scratch.path.join("translation_packs");
        let archive = scratch.path.join("folder.zip");
        let nested: Vec<(String, &[u8])> = files
            .iter()
            .map(|(name, bytes)| (format!("{}/{name}", the_pack_id()), bytes.as_slice()))
            .collect();
        fs::write(&archive, zip_bytes(&nested)).unwrap();

        install_pack(&entry, &archive, &packs_root).unwrap();

        assert_eq!(installed_state(&entry, &packs_root), InstalledState::Current);
        assert_eq!(tree(&packs_root), ["reverse-1999/", "reverse-1999/ch-1.jsonl", "reverse-1999/pack.json"]);
    }

    #[test]
    fn an_unsafe_entry_name_is_rejected_and_changes_nothing() {
        let scratch = Scratch::new("install-unsafe");
        let files = pack_files(the_pack_id());
        let entry = entry_pinning(the_pack_id(), &files);
        let packs_root = older_pack_root(&scratch);
        let mut entries = as_entries(&files);
        entries.push(("../escape.txt", b"evil".as_slice()));
        let archive = scratch.path.join("escape.zip");
        fs::write(&archive, zip_bytes(&entries)).unwrap();
        let before = tree(&scratch.path);

        let error = install_pack(&entry, &archive, &packs_root).unwrap_err();

        assert!(
            matches!(error, CatalogError::Install(PackError::UnsafeEntry { .. })),
            "{error}"
        );
        assert!(!scratch.path.join("escape.txt").exists());
        assert_eq!(tree(&scratch.path), before, "a rejected archive changes nothing");
    }

    /// An archive that is not a zip at all.
    #[test]
    fn an_unreadable_archive_is_rejected() {
        let scratch = Scratch::new("install-not-a-zip");
        let entry = the_entry();
        let packs_root = older_pack_root(&scratch);
        let archive = scratch.path.join("not-a-zip.bin");
        fs::write(&archive, b"this is not an archive").unwrap();
        let before = tree(&scratch.path);

        let error = install_pack(&entry, &archive, &packs_root).unwrap_err();

        assert!(
            matches!(error, CatalogError::Install(PackError::Archive { .. })),
            "{error}"
        );
        assert_eq!(tree(&scratch.path), before);
    }

    // ---- the sweep a download runs first ----

    /// Residue beside the packs root is a directory (staging) or a file
    /// (a download's temp), and either is this process's or a crashed
    /// run's. The sweep removes a crashed run's and keeps this process's.
    #[test]
    fn the_sweep_removes_a_crashed_runs_sibling_file_and_keeps_this_process_s() {
        let scratch = Scratch::new("sweep-sibling-file");
        let packs_root = scratch.path.join("translation_packs");
        fs::create_dir_all(&packs_root).unwrap();
        let crashed_pid = std::process::id().wrapping_add(1);
        let crashed = |name: &str| {
            scratch
                .path
                .join(format!(".langception-{name}-{crashed_pid}"))
        };
        let crashed_file = crashed("pack-game-download-1");
        let crashed_dir = crashed("pack-game-staging");
        let ours_file = residue_dir_sibling(&packs_root, "pack-game-download-2");
        let ours_dir = residue_dir_sibling(&packs_root, "pack-game-staging");
        let neighbor = scratch.path.join("translation-cache.json");
        fs::write(&crashed_file, "half an archive").unwrap();
        fs::create_dir_all(&crashed_dir).unwrap();
        fs::write(crashed_dir.join("pack.json"), "half a pack").unwrap();
        fs::write(&ours_file, "an archive in flight").unwrap();
        fs::create_dir_all(&ours_dir).unwrap();
        fs::write(ours_dir.join("pack.json"), "a pack being verified").unwrap();
        fs::write(&neighbor, "{}").unwrap();

        sweep_residue(&packs_root);

        assert!(!crashed_file.exists(), "a crashed run's download temp goes");
        assert!(!crashed_dir.exists(), "a crashed run's staging directory goes");
        assert!(
            ours_file.is_file() && ours_dir.join("pack.json").is_file(),
            "this process's own residue stays: it may be in flight"
        );
        assert!(neighbor.is_file(), "nothing without the residue prefix is touched");
    }

    // ---- the real network, by hand ----

    /// The round trip against a real catalog: fetch it, download its first
    /// pack, install it into a temp packs root, and load it as the loop
    /// would. Needs the network, so it is ignored by default. Run it with
    /// `cargo test -p langception-core -- --ignored real_catalog_round_trip`.
    ///
    /// Two environment variables:
    ///
    /// - `LANGCEPTION_CATALOG_URL` (required) is the catalog's URL; the
    ///   test skips silently when it is unset. It may be a local
    ///   `http://127.0.0.1:<port>/catalog.json` address: the parse rule that
    ///   a pack's `url` be `https` stays, but `fetch_catalog` itself does
    ///   not look at the scheme.
    /// - `LANGCEPTION_ARCHIVE_BASE_URL` (optional) re-homes the archives.
    ///   When set, every entry's parsed `url` keeps only its last path
    ///   segment and reads `<base>/<segment>` instead — for a catalog whose
    ///   zips are not yet where their URLs point. When unset, each entry's
    ///   `url` is used as parsed.
    #[tokio::test]
    #[ignore = "needs the network; run with --ignored and LANGCEPTION_CATALOG_URL set"]
    async fn real_catalog_round_trip() {
        let Ok(catalog_url) = std::env::var("LANGCEPTION_CATALOG_URL") else {
            return;
        };
        let transport = HttpPackTransport::new().expect("the HTTP transport builds");
        let mut catalog = fetch_catalog(&transport, &catalog_url).await.unwrap();
        if let Ok(base) = std::env::var("LANGCEPTION_ARCHIVE_BASE_URL") {
            let base = base.trim_end_matches('/');
            for entry in &mut catalog.packs {
                let segment = entry.url.rsplit('/').next().unwrap_or_default();
                entry.url = format!("{base}/{segment}");
            }
        }
        let entry = catalog.packs().first().expect("the catalog lists no pack").clone();

        let scratch = Scratch::new("real-catalog-round-trip");
        let packs_root = scratch.path.join("translation_packs");
        let archive = scratch.path.join("download.zip");
        download_pack(&transport, &entry, &archive).await.unwrap();
        install_pack(&entry, &archive, &packs_root).unwrap();

        let pack = TranslationPack::load(
            &packs_root,
            &PackSelection { pack: entry.id.clone(), chapter: None },
        )
        .unwrap();
        assert!(!pack.is_empty(), "the installed pack holds lines");
        assert_eq!(installed_state(&entry, &packs_root), InstalledState::Current);
    }
}
