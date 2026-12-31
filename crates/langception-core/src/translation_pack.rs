//! Translation Packs (CONTEXT.md; translation-packs tickets 01 and 02,
//! ADR-0009): pre-translated screen lines for one game, answered by the
//! text a read produced instead of the Translate Engine. The folder format
//! is owned by the `build-translation-pack` skill in the pack repository
//! ([intception-app/translation-packs](https://github.com/intception-app/translation-packs),
//! `.zcode/skills/build-translation-pack/SKILL.md`) and
//! `translation_packs/README.md`; this module only reads it.
//!
//! A pack is `translation_packs/<id>/` beside the config: `pack.json` (the
//! manifest), an optional `glossary.json` (the Pack Glossary, the Glossary
//! JSON export shape), and one `<chapter>.jsonl` per chapter holding one
//! `{ "en", "th" }` pair per screen line in story order.
//! [`TranslationPack::load`] reads a pack, whole or narrowed to one
//! chapter, into an index; [`TranslationPack::lookup`] answers a captured
//! block with the pack's own Thai — exactly as written — or `None`, which
//! sends the block on to the Translate Engine exactly as before.
//! [`discover`] lists what a Profile can bind to.
//!
//! Matching is by a normalized body plus a final-punctuation class, and
//! both sides run through the same two functions ([`body`] and
//! [`final_punct`]) — so layout noise never matters: case, spacing, line
//! breaks, quotes and dashes all vanish, and a line only misses when its
//! letters differ. A captured line whose class differs from the pack's can
//! still match by relaxing the class within a budget that shrinks with the
//! line ([`relax_budget`], [`relax_cost`]); a question or exclamation mark
//! is never relaxed away. The rules and thresholds are the prototype's,
//! reproduced here rather than derived — spec.md: 3,591 of 3,615 lines
//! matched under simulated layout noise and all 22 real OCR captures
//! matched, the misses being a dropped `?`/`!` or a two-letter line, both
//! deliberate — and should change only with a new measurement.

use crate::glossary::Glossary;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The pack manifest, `pack.json`. `source_lang` guards a Profile bound to
/// another Source Language and `chapters` titles the chapter picker; `exe`,
/// `cast`, `style` and `source` are the format's own fields, none of which
/// the app reads yet. Unknown keys are ignored, so a newer `schema` still
/// loads.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PackManifest {
    #[serde(default)]
    pub schema: u32,
    /// Equals the folder name (checked on load — see [`PackError::IdMismatch`]).
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// The game's executable file name, as a Profile's `exe` spells it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exe: Option<String>,
    /// The pack's source language code (`"en"`); absent = unstated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_lang: Option<String>,
    /// The pack's target language code. Langception translates into Thai
    /// only, so a stated other target is refused on load
    /// ([`PackError::TargetLanguage`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_lang: Option<String>,
    /// Where the script was taken from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default)]
    pub style: PackStyle,
    /// Speaker → `"m"` | `"f"`, for the speakers whose gender is known.
    #[serde(default)]
    pub cast: BTreeMap<String, String>,
    #[serde(default)]
    pub chapters: BTreeMap<String, PackChapter>,
}

/// The manifest's `style` object.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PackStyle {
    /// Whether the pack's lines were written genderless, to match the
    /// app's Genderless Mode.
    #[serde(default)]
    pub genderless: bool,
}

/// One manifest chapter entry: what the chapter picker shows for a chapter
/// file. Every field is optional.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PackChapter {
    pub title_en: Option<String>,
    pub title_th: Option<String>,
    pub subtitle_en: Option<String>,
    pub subtitle_th: Option<String>,
    pub game_version: Option<String>,
    pub source: Option<String>,
}

/// What a Profile binds to (translation-packs ticket 02): one pack by its
/// folder id, optionally narrowed to one chapter — a `<chapter>.jsonl`
/// file stem. The shell resolves it against the packs folder when the loop
/// starts; a selection that is not on disk is reported there, never a
/// config error, so a pack can be added or removed while its binding stays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackSelection {
    /// The pack's folder name under the packs root.
    pub pack: String,
    /// The one chapter file to load; `None` loads the whole pack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapter: Option<String>,
}

/// One entry of [`discover`]: what the Settings page lists. A broken pack
/// still lists, with `error` saying why it cannot load, so a binding that
/// stops working is visible rather than silently missing from the list.
#[derive(Debug, Clone, Serialize)]
pub struct PackListing {
    /// The folder name — exactly what a [`PackSelection`] names.
    pub id: String,
    pub name: String,
    pub exe: Option<String>,
    pub chapters: Vec<PackChapterListing>,
    /// Why the pack cannot be loaded, when it cannot; `None` for a healthy
    /// pack.
    pub error: Option<String>,
}

/// One chapter of a [`PackListing`].
#[derive(Debug, Clone, Serialize)]
pub struct PackChapterListing {
    /// The `<chapter>.jsonl` file stem — what [`PackSelection::chapter`]
    /// names.
    pub id: String,
    /// `title_th`, else `title_en`, else the id.
    pub title: String,
}

/// A line's final punctuation class: the only punctuation that survives
/// normalization, kept apart from the body because it tells lines apart
/// ("Lilya." / "Lilya!" / "Lilya ...") and yet is exactly what OCR layout
/// noise drops or blurs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FinalPunct {
    None,
    FullStop,
    Question,
    Exclaim,
    Ellipsis,
}

/// Every class; [`TranslationPack::lookup`] scans them for a relaxed match.
const FINAL_PUNCTS: [FinalPunct; 5] = [
    FinalPunct::None,
    FinalPunct::FullStop,
    FinalPunct::Question,
    FinalPunct::Exclaim,
    FinalPunct::Ellipsis,
];

/// A loaded pack: its lines indexed for [`Self::lookup`], plus its
/// manifest and Pack Glossary for the shell. The lines are immutable once
/// loaded — the shell loads one per loop start and shares it behind an
/// `Arc` — the one exception being the consumption position below,
/// advanced through interior mutability the call sites never see.
#[derive(Debug)]
pub struct TranslationPack {
    manifest: PackManifest,
    /// The Pack Glossary (`glossary.json`).
    glossary: Glossary,
    /// Every loaded line's Thai exactly as written, in load order: chapter
    /// files in sorted order, lines in file order. Indexed by `index`.
    thai: Vec<String>,
    /// `(body, final-punctuation class)` → every line holding them, in
    /// file order. One English line may hold several Thai answers, and
    /// [`Self::lookup`] walks each key's lines in sequence instead of
    /// pinning the first (`.scratch/pack-duplicate-sequence/spec.md`),
    /// so a later translation is reachable too.
    index: HashMap<(String, FinalPunct), Vec<usize>>,
    /// The next line each key answers: `(body, class)` → a position into
    /// its `index` vector, absent meaning the first. [`Self::lookup`]
    /// advances a key only when that key's line answers, wrapping past
    /// the last line to the first. The map sits behind a `Mutex` because
    /// everything holding the pack's `Arc` — the main loop and the
    /// One-shot orchestrator — reads the same playthrough in real time,
    /// so they share one sequence, and a fresh [`Self::load`] (a loop
    /// start, a chapter change) resets it without extra code. Each
    /// [`Self::lookup`] resolves and advances under one lock
    /// acquisition, so the two readers can never both answer the same
    /// duplicate; the guard holds only this map, never the returned
    /// [`PackHit`], which borrows `thai`.
    positions: Mutex<HashMap<(String, FinalPunct), usize>>,
    selection: PackSelection,
}

/// Which rule answered a [`TranslationPack::lookup`]. `Exact` is the same
/// body with the same final-punctuation class; `Relaxed` let the class
/// differ within the line's budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PackTier {
    Exact,
    Relaxed,
}

/// A pack line answering a lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackHit<'a> {
    /// The line's Thai, exactly as the pack wrote it.
    pub thai: &'a str,
    pub tier: PackTier,
}

/// Why a pack could not be loaded. Every message names the file, and the
/// line for a per-line fault, so the status warning and the app log point
/// at what to fix.
#[derive(Debug, thiserror::Error)]
pub enum PackError {
    /// No `pack.json` at `path`: the pack id names no pack on disk.
    #[error("translation pack not found: {path}")]
    NotFound { path: PathBuf },
    /// The file is there but cannot be read (permissions, a disk fault).
    #[error("cannot read {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// A JSON file that does not parse. `line` is 0 for a whole-file
    /// failure with no position to name (the Glossary parser's errors).
    #[error("{path}{}: invalid JSON: {message}", line_suffix(*line))]
    Json {
        path: PathBuf,
        line: usize,
        message: String,
    },
    /// A chapter line that parsed but cannot be used (a missing field, an
    /// empty `th`), or did not parse at all.
    #[error("{path}{}: {reason}", line_suffix(*line))]
    Malformed {
        path: PathBuf,
        line: usize,
        reason: String,
    },
    /// The manifest's `id` differs from the folder it sits in: the folder
    /// is what the Profile binds to, so a mismatch means the pack was
    /// renamed or copied wrongly.
    #[error("{path}: pack id \"{id}\" does not match its folder \"{folder}\"")]
    IdMismatch {
        path: PathBuf,
        folder: String,
        id: String,
    },
    /// The pack translates into something other than Thai.
    #[error(
        "{path}: target_lang \"{target}\" is not \"th\" — Langception translates into Thai only"
    )]
    TargetLanguage { path: PathBuf, target: String },
    /// The selected chapter has no `<chapter>.jsonl` in the pack.
    #[error("chapter file not found: {path}")]
    MissingChapter { path: PathBuf },
}

fn line_suffix(line: usize) -> String {
    if line == 0 {
        String::new()
    } else {
        format!(":{line}")
    }
}

impl PackError {
    /// A JSON parse failure at `path`: the line it failed on, and
    /// serde_json's message without the "at line N column M" suffix that
    /// repeats inside a single chapter line.
    fn json(path: &Path, error: serde_json::Error) -> Self {
        let shown = error.to_string();
        let message = if error.line() == 0 {
            shown
        } else {
            shown
                .rsplit_once(" at line ")
                .map_or(shown.as_str(), |(message, _)| message)
                .to_string()
        };
        PackError::Json {
            path: path.to_path_buf(),
            line: error.line(),
            message,
        }
    }
}

/// The file names a pack is made of.
pub(crate) const MANIFEST_FILE: &str = "pack.json";
const GLOSSARY_FILE: &str = "glossary.json";

/// One line of a chapter file. `speaker`, `type` and `part` serve the
/// pack's own build tools and are ignored here (serde skips unknown keys).
#[derive(Deserialize)]
struct PackLine {
    en: String,
    th: String,
}

impl TranslationPack {
    /// Loads the pack `selection` names under `root` (the packs folder
    /// beside the config): the manifest, the Pack Glossary, and every
    /// chapter file — or only the selected chapter's — indexed for
    /// [`Self::lookup`]. The whole load is fallible up front: one bad line
    /// fails the pack rather than half-loading it, because a silently
    /// partial pack would send lines the user pre-translated to the engine.
    pub fn load(root: &Path, selection: &PackSelection) -> Result<Self, PackError> {
        let dir = root.join(&selection.pack);
        let manifest_path = dir.join(MANIFEST_FILE);
        let manifest: PackManifest = serde_json::from_str(&read_text(&manifest_path)?)
            .map_err(|e| PackError::json(&manifest_path, e))?;
        if !manifest.id.is_empty() && manifest.id != selection.pack {
            return Err(PackError::IdMismatch {
                path: manifest_path,
                folder: selection.pack.clone(),
                id: manifest.id,
            });
        }
        if let Some(target) = manifest
            .target_lang
            .as_deref()
            .map(str::trim)
            .filter(|target| !target.eq_ignore_ascii_case("th"))
        {
            return Err(PackError::TargetLanguage {
                path: manifest_path,
                target: target.to_string(),
            });
        }
        let glossary = load_glossary(&dir)?;
        let mut pack = Self {
            manifest,
            glossary,
            thai: Vec::new(),
            index: HashMap::new(),
            positions: Mutex::new(HashMap::new()),
            selection: selection.clone(),
        };
        for path in chapter_files(&dir, selection.chapter.as_deref())? {
            pack.add_chapter(&path)?;
        }
        Ok(pack)
    }

    /// Answers the pack line whose normalized text equals `text`'s — the
    /// captured block's own text, as the read produced it. `None` when no
    /// line does, which is the loop's signal to go on to the Translate
    /// Engine.
    ///
    /// A key the pack holds several lines for is answered by its
    /// consumption position (`.scratch/pack-duplicate-sequence/spec.md`):
    /// the first hit takes the key's first line in file order, each
    /// further hit the next, past the last wrapping to the first. Both
    /// tiers resolve through that one rule.
    ///
    /// In order:
    ///
    /// 1. Same body, same class → the key's next line, [`PackTier::Exact`];
    ///    the key's position advances.
    /// 2. Same body, a class the pack holds a line in AND the captured
    ///    line's budget allows ([`relax_cost`]): the cheapest such class,
    ///    and when several tie, the next line of each. If those disagree
    ///    on the Thai — and the relaxation cost more than the full-stop
    ///    step, or the line is under 4 words — there is no telling which
    ///    line was meant, so `None`; otherwise the lowest line index,
    ///    [`PackTier::Relaxed`]. (With today's cost table a tie is always
    ///    the ellipsis case: from an ellipsis, a full-stop line and a bare
    ///    line cost the same 2.) A cheaper class with no line in the pack
    ///    does not shadow a reachable costlier one: a full stop still
    ///    answers an ellipsis line when that is the only line the pack
    ///    has. Candidate classes are only peeked — a class whose line
    ///    does not answer consumes nothing.
    /// 3. An empty body (a bare `...` line) matches on class equality only,
    ///    never relaxed — there are no letters to vouch for it.
    pub fn lookup(&self, text: &str) -> Option<PackHit<'_>> {
        let (body, class) = normalize(text);
        if let Some(lines) = self.index.get(&(body.clone(), class)) {
            let mut pos = self.positions.lock().expect("pack position lock");
            let line = Self::peek(&mut pos, &body, class, lines);
            Self::advance(&mut pos, &body, class);
            return Some(self.hit(line, PackTier::Exact));
        }
        let budget = relax_budget(&body);
        if budget == 0 {
            return None; // an empty body lands here too: under 3 letters
        }
        // Every pack line sharing the body whose class the budget reaches,
        // as (cost, class, the class's lines). Resolved to lines only
        // after the cheapest cost wins, so a losing candidate never
        // consumes.
        let mut candidates: Vec<(u8, FinalPunct, &Vec<usize>)> = FINAL_PUNCTS
            .iter()
            .filter_map(|&other| {
                Some((
                    relax_cost(class, other).filter(|&cost| cost <= budget)?,
                    other,
                    self.index.get(&(body.clone(), other))?,
                ))
            })
            .collect();
        let best_cost = candidates.iter().map(|&(cost, _, _)| cost).min()?;
        candidates.retain(|&(cost, _, _)| cost == best_cost);
        // The next line of each tied class, without consuming it yet.
        // One lock covers resolution through the winner's advance, so a
        // second reader sharing the pack's `Arc` cannot answer the same
        // line.
        let mut pos = self.positions.lock().expect("pack position lock");
        let mut resolved: Vec<(usize, FinalPunct)> = candidates
            .iter()
            .map(|&(_, other, lines)| (Self::peek(&mut pos, &body, other, lines), other))
            .collect();
        resolved.sort_by_key(|&(line, _)| line);
        let answers: HashSet<&str> = resolved
            .iter()
            .map(|&(line, _)| self.thai[line].as_str())
            .collect();
        let words = body.split(' ').count();
        if answers.len() > 1 && (best_cost > 1 || words < 4) {
            return None;
        }
        let (line, answered) = resolved[0];
        Self::advance(&mut pos, &body, answered);
        Some(self.hit(line, PackTier::Relaxed))
    }

    /// How many lines the pack holds — the launch summary's `lines=` and
    /// nothing else: a pack with a chapter filter counts that chapter only.
    pub fn len(&self) -> usize {
        self.thai.len()
    }

    /// Whether the pack holds no line (a pack folder with no chapter file
    /// loads, and answers nothing).
    pub fn is_empty(&self) -> bool {
        self.thai.is_empty()
    }

    /// The selection this pack was loaded for.
    pub fn selection(&self) -> &PackSelection {
        &self.selection
    }

    /// The manifest as read.
    pub fn manifest(&self) -> &PackManifest {
        &self.manifest
    }

    /// The Pack Glossary: merged under the Glossary in force by the shell
    /// (the app's own entry wins on conflict), it feeds prompts in both
    /// Reading Modes.
    pub fn glossary(&self) -> &Glossary {
        &self.glossary
    }

    fn hit(&self, line: usize, tier: PackTier) -> PackHit<'_> {
        PackHit {
            thai: &self.thai[line],
            tier,
        }
    }

    /// The line the key `(body, class)` answers next, read from `pos`
    /// without consuming it: its position into `lines`, absent meaning
    /// the first, wrapped past the last to the first. The caller holds
    /// the lock from here through the matching [`Self::advance`], so
    /// resolving and consuming a line is one lock acquisition.
    fn peek(
        pos: &mut HashMap<(String, FinalPunct), usize>,
        body: &str,
        class: FinalPunct,
        lines: &[usize],
    ) -> usize {
        let next = pos
            .get(&(body.to_string(), class))
            .copied()
            .unwrap_or(0);
        lines[next % lines.len()]
    }

    /// Consumes the line [`Self::peek`] answered: the key's next lookup
    /// takes the following line, wrapping past the last to the first.
    fn advance(pos: &mut HashMap<(String, FinalPunct), usize>, body: &str, class: FinalPunct) {
        pos.entry((body.to_string(), class))
            .and_modify(|next| *next += 1)
            .or_insert(1);
    }

    /// Indexes one chapter file's lines, appending them to `thai`.
    fn add_chapter(&mut self, path: &Path) -> Result<(), PackError> {
        let text = read_text(path)?;
        for (index, line) in text.lines().enumerate() {
            // Blank lines are layout, not data: skipped, but still counted,
            // so a reported line number is the one a text editor shows.
            if line.trim().is_empty() {
                continue;
            }
            let line_number = index + 1;
            let parsed: PackLine = serde_json::from_str(line).map_err(|e| {
                let shown = e.to_string();
                let reason = shown
                    .rsplit_once(" at line ")
                    .map_or(shown.as_str(), |(reason, _)| reason)
                    .to_string();
                PackError::Malformed {
                    path: path.to_path_buf(),
                    line: line_number,
                    reason,
                }
            })?;
            if parsed.th.trim().is_empty() {
                return Err(PackError::Malformed {
                    path: path.to_path_buf(),
                    line: line_number,
                    reason: "empty \"th\"".to_string(),
                });
            }
            let (body, class) = normalize(&parsed.en);
            self.index
                .entry((body, class))
                .or_default()
                .push(self.thai.len());
            self.thai.push(parsed.th);
        }
        Ok(())
    }
}

/// Lists every pack under `root` — each direct subfolder holding a
/// `pack.json` — sorted by id, for the Settings page's pack and chapter
/// pickers. Never fails: a root that is missing or unreadable lists
/// nothing, and a pack whose manifest cannot be read or parsed still lists
/// (under its folder name) with `error` set. Only the manifest is read
/// here: whether a pack LOADS (its id, its target language, its lines) is
/// [`TranslationPack::load`]'s to say at loop start.
pub fn discover(root: &Path) -> Vec<PackListing> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut listings: Vec<PackListing> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .filter_map(|dir| {
            let id = dir.file_name()?.to_str()?.to_string();
            let manifest_path = dir.join(MANIFEST_FILE);
            if !manifest_path.exists() {
                return None;
            }
            Some(list_pack(&dir, &id, &manifest_path))
        })
        .collect();
    listings.sort_by(|a, b| a.id.cmp(&b.id));
    listings
}

/// One pack's listing: the manifest's name and exe (the folder name stands
/// in for a missing name), or the read/parse failure with no chapters.
fn list_pack(dir: &Path, id: &str, manifest_path: &Path) -> PackListing {
    let manifest = read_text(manifest_path).and_then(|text| {
        serde_json::from_str::<PackManifest>(&text).map_err(|e| PackError::json(manifest_path, e))
    });
    match manifest {
        Ok(manifest) => {
            let chapters = list_chapters(dir, &manifest);
            PackListing {
                id: id.to_string(),
                name: if manifest.name.trim().is_empty() {
                    id.to_string()
                } else {
                    manifest.name
                },
                exe: manifest.exe,
                chapters,
                error: None,
            }
        }
        Err(error) => PackListing {
            id: id.to_string(),
            name: id.to_string(),
            exe: None,
            chapters: Vec::new(),
            error: Some(error.to_string()),
        },
    }
}

/// A pack's chapters: the union of the manifest's `chapters` keys and the
/// `*.jsonl` file stems, sorted — a chapter still being written (listed,
/// no file yet) and one added without its entry (a file, no title) both
/// show.
fn list_chapters(dir: &Path, manifest: &PackManifest) -> Vec<PackChapterListing> {
    let mut ids: BTreeSet<String> = manifest.chapters.keys().cloned().collect();
    if let Ok(entries) = fs::read_dir(dir) {
        ids.extend(
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.is_file() && is_chapter_file(path))
                .filter_map(|path| {
                    path.file_stem()
                        .and_then(|stem| stem.to_str())
                        .map(str::to_string)
                }),
        );
    }
    ids.into_iter()
        .map(|id| {
            let title = manifest
                .chapters
                .get(&id)
                .and_then(|chapter| {
                    [&chapter.title_th, &chapter.title_en]
                        .into_iter()
                        .flatten()
                        .map(|title| title.trim())
                        .find(|title| !title.is_empty())
                        .map(str::to_string)
                })
                .unwrap_or_else(|| id.clone());
            PackChapterListing { id, title }
        })
        .collect()
}

/// Whether `path` is a chapter file: a `*.jsonl` file (the extension
/// case-insensitive, as Windows file names are).
fn is_chapter_file(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        extension
            .to_str()
            .is_some_and(|e| e.eq_ignore_ascii_case("jsonl"))
    })
}

/// The chapter files to load: only `<chapter>.jsonl` when a chapter is
/// selected ([`PackError::MissingChapter`] when the pack has none), else
/// every `*.jsonl` in the folder in sorted file-name order — the file
/// order a key's line sequence ([`Self::lookup`]) runs in spans files.
fn chapter_files(dir: &Path, chapter: Option<&str>) -> Result<Vec<PathBuf>, PackError> {
    if let Some(chapter) = chapter {
        let path = dir.join(format!("{chapter}.jsonl"));
        return if path.is_file() {
            Ok(vec![path])
        } else {
            Err(PackError::MissingChapter { path })
        };
    }
    let mut names: Vec<OsString> = Vec::new();
    for entry in fs::read_dir(dir).map_err(|source| PackError::Io {
        path: dir.to_path_buf(),
        source,
    })? {
        let entry = entry.map_err(|source| PackError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if is_chapter_file(&path) && path.is_file() {
            names.push(entry.file_name());
        }
    }
    names.sort();
    Ok(names.into_iter().map(|name| dir.join(name)).collect())
}

/// The Pack Glossary: `glossary.json` parsed through the Glossary's own
/// import (the two share one JSON format, ticket 33). No file is an empty
/// Glossary — only the pack builder ever writes one, and a pack without
/// terms is ordinary.
fn load_glossary(dir: &Path) -> Result<Glossary, PackError> {
    let path = dir.join(GLOSSARY_FILE);
    let text = match read_text(&path) {
        Ok(text) => text,
        Err(PackError::NotFound { .. }) => return Ok(Glossary::default()),
        Err(error) => return Err(error),
    };
    Glossary::parse_json_str(&text).map_err(|message| PackError::Json {
        path,
        line: 0,
        message,
    })
}

/// A file's text; a missing file reads as [`PackError::NotFound`].
fn read_text(path: &Path) -> Result<String, PackError> {
    fs::read_to_string(path).map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            PackError::NotFound {
                path: path.to_path_buf(),
            }
        } else {
            PackError::Io {
                path: path.to_path_buf(),
                source,
            }
        }
    })
}

/// The one normalization both sides of a comparison go through, so neither
/// can be normalized better than the other.
fn normalize(text: &str) -> (String, FinalPunct) {
    (body(text), final_punct(text))
}

/// The comparable body of a line: NFKD with the Latin diacritical marks
/// stripped and lowercased (`crate::glossary::fold` — the OCR reads ŵ as
/// w, so a mark the screen carried and the capture dropped cannot hide a
/// match), look-alikes folded to Latin ([`fold_lookalike`]), and every run
/// of characters outside `a-z` and `0-9` collapsed to one space, trimmed.
/// Spacing, line breaks, quotes, dashes and every other mark vanish here,
/// which is what makes an OCR'd line equal the pack's clean one; the NFKD
/// still lands full-width letters and ligatures (`ﬁ`) on their ASCII
/// spelling.
fn body(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pending_space = false;
    for ch in crate::glossary::fold(text).chars() {
        let ch = fold_lookalike(ch);
        if ch.is_ascii_alphanumeric() {
            if pending_space && !out.is_empty() {
                out.push(' ');
            }
            pending_space = false;
            out.push(ch);
        } else {
            pending_space = true;
        }
    }
    out
}

/// Folds a Cyrillic or Greek look-alike onto the Latin letter it is read
/// as (lowercase: the body lowercases first). The pack's source transcripts
/// hide words behind these — the Reverse: 1999 wiki writes `Su-02ве` for
/// `Su-02Be` — and OCR reads either spelling, so both fold to one body.
/// Only the letters that are drawn identically are listed; a genuinely
/// Cyrillic word keeps a body of its own.
fn fold_lookalike(ch: char) -> char {
    match ch {
        '\u{430}' => 'a', // Cyrillic а
        '\u{435}' => 'e', // Cyrillic е
        '\u{43e}' => 'o', // Cyrillic о
        '\u{440}' => 'p', // Cyrillic р
        '\u{441}' => 'c', // Cyrillic с
        '\u{445}' => 'x', // Cyrillic х
        '\u{443}' => 'y', // Cyrillic у
        '\u{43a}' => 'k', // Cyrillic к
        '\u{43c}' => 'm', // Cyrillic м
        '\u{442}' => 't', // Cyrillic т
        '\u{432}' => 'b', // Cyrillic в
        '\u{456}' => 'i', // Cyrillic і
        '\u{455}' => 's', // Cyrillic ѕ
        '\u{458}' => 'j', // Cyrillic ј
        '\u{3bf}' => 'o', // Greek ο
        other => other,
    }
}

/// How many trailing non-mark, non-closer characters the class reads past:
/// OCR appends cursor bars and box edges to a line (`What the hell?|`).
const MAX_TRAILING_JUNK: usize = 3;

/// The line's final-punctuation class, read from the raw line after
/// trimming trailing junk: up to [`MAX_TRAILING_JUNK`] trailing characters
/// that are neither a mark nor a closing quote or bracket, then any closing
/// quotes/brackets (`" ' ” ’ ) ] »`), then the trailing run of `.!?…`:
/// contains `?` → Question; `!` → Exclaim; `…` or `..` → Ellipsis; `.` →
/// FullStop; nothing → None. A `?` outranks the rest because a line that
/// asks, asks however it ends (`"Really?!"`).
fn final_punct(text: &str) -> FinalPunct {
    let chars: Vec<char> = text.trim().chars().collect();
    let mut end = chars.len();
    let mut junk = 0;
    while junk < MAX_TRAILING_JUNK && end > 0 && is_junk(chars[end - 1]) {
        end -= 1;
        junk += 1;
    }
    while end > 0 && is_closer(chars[end - 1]) {
        end -= 1;
    }
    let mut start = end;
    while start > 0 && is_mark(chars[start - 1]) {
        start -= 1;
    }
    let run = &chars[start..end];
    if run.contains(&'?') {
        FinalPunct::Question
    } else if run.contains(&'!') {
        FinalPunct::Exclaim
    } else if run.contains(&'…') || run.windows(2).any(|pair| pair == ['.', '.']) {
        FinalPunct::Ellipsis
    } else if run.contains(&'.') {
        FinalPunct::FullStop
    } else {
        FinalPunct::None
    }
}

fn is_mark(ch: char) -> bool {
    matches!(ch, '.' | '!' | '?' | '…')
}

fn is_closer(ch: char) -> bool {
    matches!(ch, '"' | '\'' | '”' | '’' | ')' | ']' | '»')
}

fn is_junk(ch: char) -> bool {
    !is_mark(ch) && !is_closer(ch)
}

/// How far a captured line may relax its final-punctuation class, in
/// [`relax_cost`] units: under 3 letters never; under 3 words or under 15
/// letters one step (a full stop dropped or added); longer lines two (an
/// ellipsis blurred into either). The budget shrinks with the line because
/// the mark is a larger share of a short line's identity — `Lilya.` and
/// `Lilya!` are two lines, a sentence's missing full stop is layout noise.
/// Both thresholds are the prototype's measured ones (the module doc).
fn relax_budget(body: &str) -> u8 {
    let letters = body
        .bytes()
        .filter(|byte| byte.is_ascii_alphanumeric())
        .count();
    let words = body.split(' ').count();
    if letters < 3 {
        0
    } else if words < 3 || letters < 15 {
        1
    } else {
        2
    }
}

/// What it costs to answer a captured line of class `from` with a pack
/// line of class `to` (the same either way). A full stop against nothing
/// is the cheap, common blur (a clipped last glyph); an ellipsis against
/// either costs more. Every other pair is never allowed — the same class
/// is not a relaxation, and a question or exclamation mark is never
/// relaxed away or into.
fn relax_cost(from: FinalPunct, to: FinalPunct) -> Option<u8> {
    match (from, to) {
        (FinalPunct::FullStop, FinalPunct::None) | (FinalPunct::None, FinalPunct::FullStop) => {
            Some(1)
        }
        (FinalPunct::Ellipsis, FinalPunct::FullStop)
        | (FinalPunct::FullStop, FinalPunct::Ellipsis)
        | (FinalPunct::Ellipsis, FinalPunct::None)
        | (FinalPunct::None, FinalPunct::Ellipsis) => Some(2),
        (FinalPunct::Question, _)
        | (_, FinalPunct::Question)
        | (FinalPunct::Exclaim, _)
        | (_, FinalPunct::Exclaim) => None,
        (FinalPunct::None, FinalPunct::None)
        | (FinalPunct::FullStop, FinalPunct::FullStop)
        | (FinalPunct::Ellipsis, FinalPunct::Ellipsis) => None,
    }
}
