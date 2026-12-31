//! Translation Pack seam tests (translation-packs ticket 01). Every claim
//! goes through the public surface — `TranslationPack::load`, `lookup` and
//! `discover` — against a pack folder written into a temp directory per
//! test, so what is pinned here is exactly what the loop and the shell
//! see. No private normalization helper is exercised directly: each
//! classification rule is asserted as "this captured text answers this
//! Thai, at this tier, and that near-miss answers nothing".

use langception_core::translation_pack::{
    discover, PackError, PackHit, PackSelection, PackTier, TranslationPack,
};
use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};

/// A temp directory per test (`<temp>/langception-pack-<pid>-<tag>`),
/// removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("langception-pack-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Writes `<root>/<id>/` as a pack folder: the manifest text plus
/// `(file name, contents)` pairs beside it.
fn write_pack(root: &Path, id: &str, manifest: &str, files: &[(&str, &str)]) {
    let dir = root.join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("pack.json"), manifest).unwrap();
    for (name, text) in files {
        fs::write(dir.join(name), text).unwrap();
    }
}

/// A minimal valid manifest for folder `id` (Thai target, no chapters).
fn manifest(id: &str) -> String {
    format!(r#"{{ "schema": 1, "id": "{id}", "name": "Test Pack", "target_lang": "th" }}"#)
}

/// A chapter file: one `{ "en", "th" }` JSON object per line, in order.
fn chapter(lines: &[(&str, &str)]) -> String {
    lines
        .iter()
        .map(|(en, th)| format!("{}\n", serde_json::json!({ "en": en, "th": th })))
        .collect()
}

/// The pack `<root>/<id>/ch-1.jsonl` written from `lines`, loaded whole.
fn pack_of(root: &Path, id: &str, lines: &[(&str, &str)]) -> TranslationPack {
    write_pack(root, id, &manifest(id), &[("ch-1.jsonl", &chapter(lines))]);
    TranslationPack::load(root, &selection(id)).unwrap()
}

/// The whole pack `pack` (every chapter file).
fn selection(pack: &str) -> PackSelection {
    PackSelection {
        pack: pack.to_string(),
        chapter: None,
    }
}

/// What `lookup` returns for an exact hit on a line answering `thai`.
fn exact(thai: &str) -> Option<PackHit<'_>> {
    Some(PackHit {
        thai,
        tier: PackTier::Exact,
    })
}

/// What `lookup` returns for a relaxed final-punctuation hit on a line
/// answering `thai`.
fn relaxed(thai: &str) -> Option<PackHit<'_>> {
    Some(PackHit {
        thai,
        tier: PackTier::Relaxed,
    })
}

/// The tests sit in a named module so that
/// `cargo test -p langception-core translation_pack` — the ticket's check,
/// which filters by test NAME — selects them: an integration test's names
/// carry no file prefix of their own.
mod translation_pack_tests {
    use super::*;

    // ---- Lookup: the body (exact tier) ----

    #[test]
    fn a_hit_survives_case_spacing_a_line_break_curly_quotes_and_a_dash() {
        let root = Scratch::new("normalization");
        let pack = pack_of(
            &root,
            "game",
            &[(
                "“Wait — someone's there,” she said.",
                "รอสิ มีใครอยู่ตรงนั้น เธอพูด",
            )],
        );

        // Layout noise only: the words are the pack line's.
        for captured in [
            // Case, and a run of spaces for one.
            "WAIT —   SOMEONE'S THERE,” SHE SAID.",
            // A hyphen for the dash, and a line break mid-sentence.
            "Wait - someone's there,”\nshe said.",
            // Straight quotes for curly ones and a curly apostrophe for a
            // straight one, plus a closing quote after the full stop.
            "\"Wait — someone’s there,\" she said.\"",
            // Surrounding whitespace.
            "  “Wait — someone’s there,” she said.  ",
        ] {
            assert_eq!(
                pack.lookup(captured),
                exact("รอสิ มีใครอยู่ตรงนั้น เธอพูด"),
                "{captured:?}"
            );
        }

        // One word different is a different line.
        assert_eq!(pack.lookup("Wait — someone's here,” she said."), None);
    }

    #[test]
    fn a_hit_survives_a_dropped_circumflex() {
        let root = Scratch::new("circumflex");
        let pack = pack_of(
            &root,
            "game",
            &[
                ("Glyndŵr", "กลินดอร์"),
                ("Glyndŵr steps out of the shadow", "กลินดอร์ก้าวออกจากเงา"),
            ],
        );

        // OCR reads the circumflexed letter as its base letter, so the
        // capture says "GlyndWr" where the pack line is "Glyndŵr".
        assert_eq!(pack.lookup("GlyndWr"), exact("กลินดอร์"));
        // A decomposing OCR keeps the mark as a character of its own.
        assert_eq!(pack.lookup("Glyndw\u{302}r"), exact("กลินดอร์"));
        assert_eq!(
            pack.lookup("GlyndWr steps out of the shadow"),
            exact("กลินดอร์ก้าวออกจากเงา")
        );

        // A different base letter is still a different word.
        assert_eq!(pack.lookup("Glyndur"), None);
    }

    // ---- Lookup: the final-punctuation budget ----

    #[test]
    fn a_missing_full_stop_still_hits_but_a_missing_question_or_exclamation_does_not() {
        let root = Scratch::new("marks");
        let pack = pack_of(
            &root,
            "game",
            &[
                (
                    "The castle is wreathed in a thick and unending mist.",
                    "ปราสาทถูกห่อหุ้มด้วยหมอกหนา",
                ),
                ("Are you sure about this?", "แน่ใจนะ"),
                ("Get out of my way!", "ออกไปได้แล้ว"),
                (
                    "No, \"intact\" is putting it mildly",
                    "ไม่สิ คำว่าสมบูรณ์ก็ยังน้อยไป",
                ),
                ("I would not do that if I were you", "ถ้าเป็นฉันจะไม่ทำ"),
            ],
        );

        // A dropped full stop is the one mark a missing mark can be, whichever
        // side of the lookup it is on.
        assert_eq!(
            pack.lookup("The castle is wreathed in a thick and unending mist"),
            relaxed("ปราสาทถูกห่อหุ้มด้วยหมอกหนา")
        );
        assert_eq!(
            pack.lookup("No, \"intact\" is putting it mildly."),
            relaxed("ไม่สิ คำว่าสมบูรณ์ก็ยังน้อยไป")
        );

        // A question or exclamation mark is never relaxed away, in either
        // direction.
        assert_eq!(pack.lookup("Are you sure about this"), None);
        assert_eq!(pack.lookup("Get out of my way"), None);
        assert_eq!(pack.lookup("No, \"intact\" is putting it mildly?"), None);
        assert_eq!(pack.lookup("No, \"intact\" is putting it mildly!"), None);
        assert_eq!(pack.lookup("I would not do that if I were you?"), None);

        // The control: with its mark, each line answers.
        assert_eq!(pack.lookup("Are you sure about this?"), exact("แน่ใจนะ"));
        assert_eq!(pack.lookup("Get out of my way!"), exact("ออกไปได้แล้ว"));
    }

    #[test]
    fn a_two_letter_line_never_relaxes() {
        let root = Scratch::new("two-letters");
        let pack = pack_of(
            &root,
            "game",
            &[("Ok.", "ตกลง"), ("Go", "ไป"), ("Yes.", "ได้")],
        );

        // Two letters: no budget, whichever side the full stop is on.
        assert_eq!(pack.lookup("Ok"), None);
        assert_eq!(pack.lookup("Go."), None);
        assert_eq!(pack.lookup("Ok."), exact("ตกลง"));
        assert_eq!(pack.lookup("Go"), exact("ไป"));

        // Three letters already buy the full-stop step.
        assert_eq!(pack.lookup("Yes"), relaxed("ได้"));
    }

    #[test]
    fn a_short_line_relaxes_only_full_stop_versus_none() {
        let root = Scratch::new("short-lines");
        let pack = pack_of(
            &root,
            "game",
            &[
                // 2 words, 11 letters.
                ("Good morning.", "อรุณสวัสดิ์"),
                // 3 words, 12 letters.
                ("Wait, someone's ...", "เดี๋ยว มีใคร..."),
                // 4 words, 10 letters.
                ("I am not sure.", "ฉันไม่แน่ใจ"),
            ],
        );

        // Full stop versus nothing costs 1: inside a short line's budget.
        assert_eq!(pack.lookup("Good morning"), relaxed("อรุณสวัสดิ์"));
        assert_eq!(pack.lookup("I am not sure"), relaxed("ฉันไม่แน่ใจ"));

        // An ellipsis costs 2: outside it, whichever side each class is on and
        // however the ellipsis is spelled.
        assert_eq!(pack.lookup("Good morning..."), None);
        assert_eq!(pack.lookup("Good morning…"), None);
        assert_eq!(pack.lookup("Wait, someone's."), None);
        assert_eq!(pack.lookup("Wait, someone's"), None);
        assert_eq!(pack.lookup("I am not sure..."), None);
    }

    #[test]
    fn a_long_line_also_relaxes_ellipsis_versus_full_stop() {
        let root = Scratch::new("long-lines");
        let pack = pack_of(
            &root,
            "game",
            &[
                (
                    "The castle is wreathed in a thick and unending mist.",
                    "ปราสาทถูกห่อหุ้มด้วยหมอกหนา",
                ),
                (
                    "She looked at the horizon and said nothing ...",
                    "เธอมองขอบฟ้าแล้วเงียบไป",
                ),
                // 5 words, 14 letters.
                ("do not go in there.", "อย่าเข้าไปตรงนั้น"),
                // 5 words, 15 letters.
                ("do not run in there.", "อย่าวิ่งเข้าไปตรงนั้น"),
            ],
        );

        assert_eq!(
            pack.lookup("The castle is wreathed in a thick and unending mist..."),
            relaxed("ปราสาทถูกห่อหุ้มด้วยหมอกหนา")
        );
        assert_eq!(
            pack.lookup("She looked at the horizon and said nothing."),
            relaxed("เธอมองขอบฟ้าแล้วเงียบไป")
        );
        assert_eq!(
            pack.lookup("She looked at the horizon and said nothing"),
            relaxed("เธอมองขอบฟ้าแล้วเงียบไป")
        );

        // The 15-letter edge: one letter short keeps the budget at 1.
        assert_eq!(pack.lookup("do not go in there..."), None);
        assert_eq!(
            pack.lookup("do not run in there..."),
            relaxed("อย่าวิ่งเข้าไปตรงนั้น")
        );
    }

    #[test]
    fn lilya_lines_each_answer_their_own_thai_and_two_dots_read_as_an_ellipsis() {
        let root = Scratch::new("lilya");
        let pack = pack_of(
            &root,
            "game",
            &[
                ("Lilya.", "ลิลย่า."),
                ("Lilya!", "ลิลย่า!"),
                ("Lilya ...", "ลิลย่า ..."),
            ],
        );

        assert_eq!(pack.lookup("Lilya."), exact("ลิลย่า."));
        assert_eq!(pack.lookup("Lilya!"), exact("ลิลย่า!"));
        assert_eq!(pack.lookup("Lilya ..."), exact("ลิลย่า ..."));

        // ".." is an ellipsis to the classifier, so it finds the ellipsis line
        // exactly — it is not a relaxed full stop.
        assert_eq!(pack.lookup("Lilya.."), exact("ลิลย่า ..."));

        // A bare name is one word: only the full stop relaxes, so the
        // full-stop line answers.
        assert_eq!(pack.lookup("Lilya"), relaxed("ลิลย่า."));
    }

    #[test]
    fn an_ambiguous_ellipsis_relaxation_declines_unless_every_candidate_agrees() {
        let root = Scratch::new("ambiguous");
        let pack = pack_of(
            &root,
            "game",
            &[
                ("She looked the other way.", "มองไปทางอื่น."),
                ("She looked the other way", "เธอมองข้ามไป"),
                ("He nodded very slowly.", "พยักหน้าช้า ๆ"),
                ("He nodded very slowly", "พยักหน้าช้า ๆ"),
            ],
        );

        // From an ellipsis, the full-stop line and the bare line tie at cost 2.
        // Two different answers: no hit, rather than a coin flip.
        assert_eq!(pack.lookup("She looked the other way ..."), None);

        // The same answer on both: the first in file order.
        assert_eq!(
            pack.lookup("He nodded very slowly ..."),
            relaxed("พยักหน้าช้า ๆ")
        );
    }

    // ---- Lookup: reading the final punctuation class ----

    #[test]
    fn trailing_junk_and_quotes_still_classify_as_a_question() {
        let root = Scratch::new("trailing-junk");
        let pack = pack_of(
            &root,
            "game",
            &[
                ("What the hell?", "นี่มันบ้าอะไรกันแน่"),
                ("Ready?", "พร้อมไหม"),
                ("...", "…"),
            ],
        );

        assert_eq!(pack.lookup("What the hell?|"), exact("นี่มันบ้าอะไรกันแน่"));
        assert_eq!(pack.lookup("\"Ready?\""), exact("พร้อมไหม"));

        // The control: without its mark the same words answer nothing (a
        // question is never relaxed), so the hits above came from reading the
        // mark behind the junk.
        assert_eq!(pack.lookup("What the hell"), None);

        // Exactly three junk characters are stripped; a fourth hides the mark.
        assert_eq!(pack.lookup("What the hell?||||"), None);

        // A bare ellipsis line has an empty body: it matches its own class
        // only, never a relaxed one.
        assert_eq!(pack.lookup("…"), exact("…"));
        assert_eq!(pack.lookup(".."), exact("…"));
        assert_eq!(pack.lookup("."), None);
    }

    #[test]
    fn a_cyrillic_look_alike_in_the_captured_text_matches_the_latin_pack_line() {
        // Cyrillic ве (U+0432 U+0435) reads as Latin "be": the wiki this
        // feature's first pack was built from hides words behind such
        // look-alikes, so the CAPTURE can carry them where the pack is clean.
        let root = Scratch::new("homoglyphs");
        let pack = pack_of(
            &root,
            "game",
            &[("Su-02Be is not responding.", "Su-02Be ไม่ตอบสนอง")],
        );

        assert_eq!(
            pack.lookup("Su-02\u{432}\u{435} is not responding."),
            exact("Su-02Be ไม่ตอบสนอง")
        );
        // Upper case first: В Е (U+0412 U+0415) lowercases into the same fold.
        assert_eq!(
            pack.lookup("SU-02\u{412}\u{415} IS NOT RESPONDING."),
            exact("Su-02Be ไม่ตอบสนอง")
        );

        // The same fold on the pack side: a Greek omicron (U+03BF) in the pack
        // line meets a Latin "o" on screen.
        let pack = pack_of(&root, "omicron", &[("Hell\u{3BF} there.", "สวัสดี")]);
        assert_eq!(pack.lookup("Hello there."), exact("สวัสดี"));

        // One look-alike letter swapped is still a different body: с (U+0441)
        // folds to "c", so "...се..." is "...ce...", not "...be...".
        let pack = pack_of(
            &root,
            "ce",
            &[("Su-02Be is not responding.", "Su-02Be ไม่ตอบสนอง")],
        );
        assert_eq!(pack.lookup("Su-02\u{441}\u{435} is not responding."), None);
    }

    // ---- Load: lines, files, chapters ----

    #[test]
    fn one_english_line_with_three_thai_answers_them_in_sequence_then_wraps() {
        let root = Scratch::new("duplicate-sequence");
        let repeated = "No, \"intact\" is putting it mildly.";
        // The same English twice in one file, and once more in a later one.
        write_pack(
            &root,
            "game",
            &manifest("game"),
            &[
                ("b.jsonl", &chapter(&[(repeated, "ไม่สิ จากไฟล์ b")])),
                (
                    "a.jsonl",
                    &chapter(&[
                        (repeated, "ไม่สิ ครั้งแรก"),
                        ("Something else.", "อย่างอื่น"),
                        (repeated, "ไม่สิ ครั้งที่สอง"),
                    ]),
                ),
            ],
        );

        let pack = TranslationPack::load(&root, &selection("game")).unwrap();
        assert_eq!(pack.len(), 4);
        // a.jsonl sorts before b.jsonl, so file order is: ครั้งแรก,
        // ครั้งที่สอง, จากไฟล์ b — one per hit, in order.
        assert_eq!(pack.lookup(repeated), exact("ไม่สิ ครั้งแรก"));
        assert_eq!(
            pack.lookup(repeated),
            exact("ไม่สิ ครั้งที่สอง"),
            "the second hit takes the second line in file order"
        );
        assert_eq!(
            pack.lookup(repeated),
            exact("ไม่สิ จากไฟล์ b"),
            "the third hit takes the line from the later file"
        );
        assert_eq!(
            pack.lookup(repeated),
            exact("ไม่สิ ครั้งแรก"),
            "past the last line the sequence wraps to the first"
        );
    }

    #[test]
    fn an_unrelated_key_between_hits_does_not_disturb_a_sequence() {
        let root = Scratch::new("unrelated-key");
        let pack = pack_of(
            &root,
            "game",
            &[("Hello.", "สวัสดี"), ("Yes.", "ใช่"), ("Hello.", "สวัสดีค่ะ")],
        );

        assert_eq!(pack.lookup("Hello."), exact("สวัสดี"));
        assert_eq!(pack.lookup("Yes."), exact("ใช่"));
        assert_eq!(
            pack.lookup("Hello."),
            exact("สวัสดีค่ะ"),
            "the unrelated key's hit left the Hello. sequence alone"
        );
    }

    #[test]
    fn an_absent_key_answers_none_and_leaves_sequences_alone() {
        let root = Scratch::new("absent-key");
        let repeated = "No, \"intact\" is putting it mildly.";
        let pack = pack_of(
            &root,
            "game",
            &[(repeated, "ไม่สิ ครั้งแรก"), (repeated, "ไม่สิ ครั้งที่สอง")],
        );

        // The engine path is unchanged: a key the pack does not hold
        // answers None, however often it is asked.
        assert_eq!(pack.lookup("Never was written."), None);
        assert_eq!(pack.lookup("Never was written."), None);
        assert_eq!(
            pack.lookup(repeated),
            exact("ไม่สิ ครั้งแรก"),
            "the misses did not consume any key's line"
        );
    }

    #[test]
    fn the_relaxed_tier_consumes_its_own_class_and_a_decline_consumes_nothing() {
        // A relaxed hit walks the class's own sequence, the same one the
        // exact tier reads: the bare name relaxes to the full-stop lines.
        let root = Scratch::new("relaxed-sequence");
        let pack = pack_of(
            &root,
            "game",
            &[("Lilya.", "ลิลย่าหนึ่ง"), ("Lilya.", "ลิลย่าสอง")],
        );
        assert_eq!(pack.lookup("Lilya"), relaxed("ลิลย่าหนึ่ง"));
        assert_eq!(
            pack.lookup("Lilya"),
            relaxed("ลิลย่าสอง"),
            "the second relaxed hit takes the class's next line"
        );
        assert_eq!(
            pack.lookup("Lilya."),
            exact("ลิลย่าหนึ่ง"),
            "the exact tier draws from the same sequence and wraps"
        );

        // A declined relaxation (the ambiguity bail-out: from an ellipsis
        // the full-stop and bare lines tie at cost 2 and disagree) does
        // not consume either class's line.
        let root = Scratch::new("relaxed-decline");
        let line = "She watched the sun go down";
        let pack = pack_of(
            &root,
            "game",
            &[
                (&format!("{line}."), "จุดหนึ่ง"),
                (&format!("{line}."), "จุดสอง"),
                (line, "เปล่าหนึ่ง"),
                (line, "เปล่าสอง"),
            ],
        );
        let ellipsis = format!("{line}...");
        assert_eq!(pack.lookup(&ellipsis), None);
        assert_eq!(pack.lookup(&ellipsis), None, "the decline repeats");
        assert_eq!(
            pack.lookup("She watched the sun go down."),
            exact("จุดหนึ่ง"),
            "the declined lookups never consumed the full-stop sequence"
        );
        assert_eq!(pack.lookup("She watched the sun go down."), exact("จุดสอง"));
        assert_eq!(
            pack.lookup(line),
            exact("เปล่าหนึ่ง"),
            "nor the bare class's sequence"
        );
    }

    #[test]
    fn reloading_the_pack_resets_the_sequence() {
        let root = Scratch::new("reload-resets");
        let repeated = "No, \"intact\" is putting it mildly.";
        write_pack(
            &root,
            "game",
            &manifest("game"),
            &[(
                "ch-1.jsonl",
                &chapter(&[(repeated, "ไม่สิ ครั้งแรก"), (repeated, "ไม่สิ ครั้งที่สอง")]),
            )],
        );

        let pack = TranslationPack::load(&root, &selection("game")).unwrap();
        assert_eq!(pack.lookup(repeated), exact("ไม่สิ ครั้งแรก"));
        assert_eq!(pack.lookup(repeated), exact("ไม่สิ ครั้งที่สอง"));

        // A fresh load — a loop start, a chapter change — starts over.
        let pack = TranslationPack::load(&root, &selection("game")).unwrap();
        assert_eq!(
            pack.lookup(repeated),
            exact("ไม่สิ ครั้งแรก"),
            "the new pack knows no consumption position"
        );
    }

    #[test]
    fn the_chapter_filter_loads_only_that_file() {
        let root = Scratch::new("chapter-filter");
        write_pack(
            &root,
            "game",
            &manifest("game"),
            &[
                (
                    "ch-1.jsonl",
                    &chapter(&[("One.", "๑"), ("Shared.", "จากบทหนึ่ง")]),
                ),
                (
                    "ch-2.jsonl",
                    &chapter(&[("Two.", "๒"), ("Shared.", "จากบทสอง")]),
                ),
            ],
        );

        let only = TranslationPack::load(
            &root,
            &PackSelection {
                pack: "game".into(),
                chapter: Some("ch-2".into()),
            },
        )
        .unwrap();
        assert_eq!(only.len(), 2, "only the named chapter's lines");
        assert_eq!(only.lookup("Two."), exact("๒"));
        assert_eq!(only.lookup("One."), None, "the other chapter is not loaded");
        assert_eq!(only.lookup("Shared."), exact("จากบทสอง"));
        assert_eq!(only.selection().chapter.as_deref(), Some("ch-2"));

        // No chapter: every file, first in file order.
        let all = TranslationPack::load(&root, &selection("game")).unwrap();
        assert_eq!(all.len(), 4);
        assert_eq!(all.lookup("One."), exact("๑"));
        assert_eq!(all.lookup("Two."), exact("๒"));
        assert_eq!(all.lookup("Shared."), exact("จากบทหนึ่ง"));
        assert!(all.selection().chapter.is_none());
    }

    #[test]
    fn a_chapter_that_is_not_there_is_missing_chapter() {
        let root = Scratch::new("missing-chapter");
        write_pack(
            &root,
            "game",
            &manifest("game"),
            &[("ch-1.jsonl", &chapter(&[("One.", "๑")]))],
        );

        let err = TranslationPack::load(
            &root,
            &PackSelection {
                pack: "game".into(),
                chapter: Some("ch-9".into()),
            },
        )
        .unwrap_err();
        assert!(
            matches!(err, PackError::MissingChapter { .. }),
            "was: {err:?}"
        );
        let shown = err.to_string();
        assert!(shown.contains("ch-9.jsonl"), "names the file: {shown}");
    }

    #[test]
    fn a_pack_with_no_chapter_files_loads_empty() {
        let root = Scratch::new("no-chapters");
        write_pack(&root, "game", &manifest("game"), &[]);

        let pack = TranslationPack::load(&root, &selection("game")).unwrap();
        assert_eq!(pack.len(), 0);
        assert!(pack.is_empty());
        assert_eq!(pack.lookup("Anything."), None);
    }

    #[test]
    fn a_bad_line_names_the_file_and_the_line_number() {
        let root = Scratch::new("bad-line");
        let broken = concat!(
            "{\"en\": \"Fine.\", \"th\": \"๑\"}\n", // line 1
            "\n",                                   // line 2: blank, skipped
            "{\"en\": \"Broken\"",                  // line 3: not JSON
            "\n",
            "{\"en\": \"No thai\"}\n",
        );
        write_pack(&root, "game", &manifest("game"), &[("ch-1.jsonl", broken)]);

        let err = TranslationPack::load(&root, &selection("game")).unwrap_err();
        assert!(
            matches!(
                err,
                PackError::Malformed {
                    ref path,
                    line: 3,
                    ..
                } if path.ends_with("ch-1.jsonl")
            ),
            "was: {err:?}"
        );
        let shown = err.to_string();
        assert!(shown.contains("ch-1.jsonl"), "names the file: {shown}");
        assert!(shown.contains(":3"), "names the line: {shown}");

        // Every other way a line can be unusable is the same error, on its line.
        for bad in [
            "{\"en\": \"No thai\"}",                  // th missing
            "{\"th\": \"๑\"}",                        // en missing
            "{\"en\": \"Empty thai\", \"th\": \"\"}", // th empty
            "42",                                     // not an object
        ] {
            write_pack(
                &root,
                "game",
                &manifest("game"),
                &[("ch-1.jsonl", &format!("{bad}\n"))],
            );
            let err = TranslationPack::load(&root, &selection("game")).unwrap_err();
            assert!(
                matches!(err, PackError::Malformed { line: 1, .. }),
                "{bad}: was {err:?}"
            );
            assert!(
                err.to_string().contains("ch-1.jsonl"),
                "{bad}: names the file: {err}"
            );
        }
    }

    #[test]
    fn a_manifest_that_is_not_json_is_a_json_error_naming_the_file() {
        let root = Scratch::new("bad-manifest");
        write_pack(&root, "game", "{ not json", &[]);

        let err = TranslationPack::load(&root, &selection("game")).unwrap_err();
        assert!(
            matches!(
                err,
                PackError::Json { ref path, .. } if path.ends_with("pack.json")
            ),
            "was: {err:?}"
        );
        assert!(
            err.to_string().contains("pack.json"),
            "names the file: {err}"
        );
    }

    #[test]
    fn a_pack_whose_target_language_is_not_thai_is_refused() {
        let root = Scratch::new("target-language");
        let lines = chapter(&[("One.", "๑")]);
        let files = [("ch-1.jsonl", lines.as_str())];
        write_pack(
            &root,
            "game",
            r#"{ "id": "game", "name": "Test Pack", "target_lang": "ja" }"#,
            &files,
        );

        let err = TranslationPack::load(&root, &selection("game")).unwrap_err();
        assert!(
            matches!(
                err,
                PackError::TargetLanguage { ref target, .. } if target.as_str() == "ja"
            ),
            "was: {err:?}"
        );
        assert!(
            err.to_string().contains("pack.json"),
            "names the file: {err}"
        );

        // Unstated is accepted: only a stated other target is refused.
        write_pack(
            &root,
            "game",
            r#"{ "id": "game", "name": "Test Pack" }"#,
            &files,
        );
        let pack = TranslationPack::load(&root, &selection("game")).unwrap();
        assert_eq!(pack.lookup("One."), exact("๑"));
    }

    #[test]
    fn glossary_json_loads_and_a_pack_without_it_loads_with_an_empty_glossary() {
        let root = Scratch::new("glossary");
        write_pack(
            &root,
            "with",
            &manifest("with"),
            &[("glossary.json", r#"{"Vertin": "เวอร์ติน"}"#)],
        );
        write_pack(&root, "without", &manifest("without"), &[]);

        let with = TranslationPack::load(&root, &selection("with")).unwrap();
        assert_eq!(
            with.glossary().lookup("vertin"),
            Some("เวอร์ติน".to_string()),
            "the Glossary JSON export shape loads"
        );

        let without = TranslationPack::load(&root, &selection("without")).unwrap();
        assert!(
            without.glossary().0.is_empty(),
            "no file is an empty Glossary, not an error"
        );

        // A broken one is a load error naming the file, never a silent empty.
        write_pack(
            &root,
            "broken",
            &manifest("broken"),
            &[("glossary.json", "[1, 2, 3]")],
        );
        let err = TranslationPack::load(&root, &selection("broken")).unwrap_err();
        assert!(
            matches!(
                err,
                PackError::Json { ref path, .. } if path.ends_with("glossary.json")
            ),
            "was: {err:?}"
        );
    }

    #[test]
    fn an_id_that_differs_from_its_folder_is_refused_and_a_missing_one_falls_back() {
        let root = Scratch::new("id-rules");
        write_pack(
            &root,
            "game",
            r#"{ "id": "other-game", "name": "Test Pack" }"#,
            &[],
        );

        let err = TranslationPack::load(&root, &selection("game")).unwrap_err();
        assert!(
            matches!(
                err,
                PackError::IdMismatch { ref folder, ref id, .. }
                    if folder.as_str() == "game" && id.as_str() == "other-game"
            ),
            "was: {err:?}"
        );
        assert!(
            err.to_string().contains("pack.json"),
            "names the file: {err}"
        );

        // No id at all: the folder is the id.
        write_pack(&root, "game", r#"{ "name": "Test Pack" }"#, &[]);
        let pack = TranslationPack::load(&root, &selection("game")).unwrap();
        assert_eq!(pack.manifest().name, "Test Pack");
        assert_eq!(pack.selection(), &selection("game"));
    }

    #[test]
    fn a_pack_that_is_not_on_disk_is_not_found_naming_its_manifest() {
        let root = Scratch::new("not-found");
        let err = TranslationPack::load(&root, &selection("nope")).unwrap_err();
        assert!(
            matches!(
                err,
                PackError::NotFound { ref path } if path.ends_with("pack.json")
            ),
            "was: {err:?}"
        );
        assert!(err.to_string().contains("nope"), "names the pack: {err}");
    }

    // ---- Discover ----

    #[test]
    fn discover_lists_a_good_pack_with_its_chapters_and_a_broken_one_with_an_error() {
        let root = Scratch::new("discover");
        write_pack(
            &root,
            "good",
            r#"{
                "schema": 1, "id": "good", "name": "Good Game", "exe": "good.exe",
                "target_lang": "th",
                "chapters": {
                    "ch-2": { "title_en": "Chapter Two", "title_th": "บทที่สอง" },
                    "ch-1": { "title_en": "Chapter One" },
                    "ch-9": { "title_th": "บทที่เก้า" }
                }
            }"#,
            &[
                ("ch-1.jsonl", ""),
                ("ch-2.jsonl", ""),
                ("ch-3.jsonl", ""),
                ("notes.txt", "not a chapter"),
            ],
        );
        write_pack(&root, "broken", "{ not json", &[("ch-1.jsonl", "")]);
        write_pack(&root, "nameless", r#"{ "id": "nameless" }"#, &[]);
        // A folder without a pack.json, and a loose file at the root: not packs.
        fs::create_dir_all(root.join("notes")).unwrap();
        fs::write(root.join("notes").join("readme.txt"), "x").unwrap();
        fs::write(root.join("loose.json"), "{}").unwrap();

        let listed = discover(&root);
        let ids: Vec<&str> = listed.iter().map(|l| l.id.as_str()).collect();
        assert_eq!(
            ids,
            ["broken", "good", "nameless"],
            "packs only, sorted by id"
        );

        let good = &listed[1];
        assert_eq!(good.name, "Good Game");
        assert_eq!(good.exe.as_deref(), Some("good.exe"));
        assert!(good.error.is_none());
        let chapters: Vec<(&str, &str)> = good
            .chapters
            .iter()
            .map(|c| (c.id.as_str(), c.title.as_str()))
            .collect();
        assert_eq!(
            chapters,
            [
                // title_en when there is no title_th.
                ("ch-1", "Chapter One"),
                // title_th wins.
                ("ch-2", "บทที่สอง"),
                // A file the manifest does not list: its id is its title.
                ("ch-3", "ch-3"),
                // A manifest entry with no file yet still lists.
                ("ch-9", "บทที่เก้า"),
            ],
            "the union of the manifest's chapters and the chapter files, sorted"
        );

        let broken = &listed[0];
        assert_eq!(
            broken.name, "broken",
            "the folder name stands in for an unreadable manifest"
        );
        assert_eq!(broken.exe, None);
        assert!(broken.chapters.is_empty(), "no chapters without a manifest");
        let error = broken
            .error
            .as_deref()
            .expect("the parse failure is reported, never hidden");
        assert!(error.contains("pack.json"), "names the file: {error}");

        let nameless = &listed[2];
        assert_eq!(nameless.name, "nameless", "no name: the folder name");
        assert!(nameless.error.is_none());
    }

    #[test]
    fn discover_never_fails_on_a_missing_root() {
        let root = Scratch::new("discover-missing-root");
        assert!(discover(&root.join("no_such_folder")).is_empty());
    }
}
