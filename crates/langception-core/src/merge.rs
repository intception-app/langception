//! Multi-line merge (ticket 23): Windows OCR emits one `TextBlock` per
//! detected line, so a multi-line paragraph — a dialogue box, a subtitle —
//! arrives as N independent blocks and would become N pills, N stability
//! windows, and N Translate Engine calls. This pure pass runs between OCR
//! and the tracking pipeline (classic read path only — the fused engine
//! already reads the zone as a whole) and folds the lines that visually
//! form one paragraph into a single `TextBlock`: one pill, one call.
//!
//! Same seam style as the Auto Colors sampler ([`crate::sample`]): pure
//! geometry over `TextBlock`s, no I/O, unit-tested offline. A line joins
//! the group above it when EITHER test holds:
//!
//! 1. **Stack (horizontal text).** The line's top edge sits within
//!    [`MAX_LINE_GAP_RATIO`] of the previous LINE's height of that line's
//!    bottom edge (the gap may be negative — glyph boxes touch or overlap
//!    slightly), and its horizontal range overlaps the previous LINE's
//!    range by at least [`MIN_COLUMN_OVERLAP`] of the narrower line's
//!    width — the two lines plausibly wrap in one column. Both judge
//!    against the previous *line*, not the growing group's union: a
//!    union-scaled threshold would loosen with every merged line (the
//!    gap bound would swallow the spacing below the paragraph, the width
//!    bound would let a staggered stack chain together on overlap it
//!    only has with earlier lines). The heuristic stays conservative: an
//!    ambiguous stack must lose its merge rather than gain one.
//! 2. **Column (vertical text, issue 05).** Japanese manga bubbles run
//!    tategaki: a bubble's "lines" are tall narrow columns side by side
//!    with zero horizontal overlap, so the stack test never sees them
//!    and every column became its own Text Block — translated and shown
//!    per line. Two boxes join as columns when both are vertical-text
//!    shaped ([`MIN_COLUMN_ASPECT`]), their x-ranges are disjoint with
//!    the gap within [`MAX_COLUMN_GAP_RATIO`] of the narrower column's
//!    width, they overlap vertically by [`MIN_ROW_OVERLAP`] of the
//!    shorter one, and their widths stay inside the furigana envelope
//!    ([`MIN_COLUMN_WIDTH_RATIO`]..[`MAX_COLUMN_WIDTH_RATIO`]: furigana
//!    runs in a column about half a main column's width; distinct
//!    bubbles' lettering differs by more). Group text is joined in
//!    reading order — columns right-to-left for JA/ZH, left-to-right
//!    otherwise — not in arrival order.
//!
//! The bounds are the survivors of a candidate bake-off over the
//! synthetic bubble sets in this module's tests (bubble / airy bubble /
//! close side-by-side bubbles / different-size bubbles / furigana /
//! evenly spaced menu rows / two-column pages): the column-gap bound
//! sits between the airy bubble (needs ≥ ~1.3× width) and the close
//! bubbles (must reject ~1.8×); the width envelope admits furigana
//! (~0.46) and rejects a 2.7× size jump; the stack gap bound stays 0.7
//! because 1.0 also fuses the menu rows.
//!
//! Text joins with a space for space-delimited sources (EN, KO) and
//! without one for CJK (JA, ZH). Whitespace-only lines are dropped first
//! (the pipeline skips them anyway; dropping here keeps a stray blank line
//! from splitting a paragraph), and the input sorts into reading order so
//! the pass is deterministic regardless of engine emission order.
//! Everything unmergeable passes through unchanged — single-line behavior
//! is identical to no merge at all.

use crate::ports::{SourceLanguage, TextBlock};

/// The largest vertical gap that still reads as paragraph leading, as a
/// fraction of the previous line's height. Dialogue/subtitle leading is a
/// small fraction of the line box; menu rows and separate UI labels space
/// wider than this (the ticket brief's "roughly ≤ ~0.7×").
const MAX_LINE_GAP_RATIO: f64 = 0.7;

/// The smallest horizontal overlap — as a fraction of the narrower line's
/// width — for two stacked lines to count as one column. Paragraph lines
/// share well over half their width; centered/staggered menu items don't.
const MIN_COLUMN_OVERLAP: f64 = 0.5;

/// The largest horizontal gap — as a fraction of the narrower column's
/// width — for two side-by-side boxes to count as adjacent columns of one
/// vertical-text run. Tategaki column pitch runs ~1.3–1.8× the glyph
/// width inside one bubble; two bubbles side by side sit further apart
/// than that. The bake-off set the bound at 1.5 (a 1.0 bound splits airy
/// bubbles, a 2.0 one fuses close bubbles — the module docs and the
/// `*_vertical_bubble*` tests).
const MAX_COLUMN_GAP_RATIO: f64 = 1.5;

/// A box counts as vertical-text shaped when its height is at least this
/// multiple of its width — tall and narrow, a tategaki column. Wide line
/// boxes (a menu row, a paragraph line) can never enter the column test
/// through this gate, which is what keeps a two-column horizontal page
/// from fusing across its gutter. The bubble/menu/column sets were
/// insensitive between 1.2 and 2.0 (bubble columns run aspect ≈ 7, menu
/// rows ≈ 0.1), so the midpoint stands: 1.5 still admits a 2–3 character
/// fragment while excluding anything square-ish.
const MIN_COLUMN_ASPECT: f64 = 1.5;

/// The smallest vertical overlap — as a fraction of the shorter box's
/// height — for side-by-side columns to count as one vertical-text run
/// (the columns of one bubble share most of their vertical span). The
/// horizontal twin of [`MIN_COLUMN_OVERLAP`] at the same 0.5: no set in
/// the bake-off distinguished a different value.
const MIN_ROW_OVERLAP: f64 = 0.5;

/// The column-width envelope for one vertical-text group: the thinner
/// column stays within these fractions of the wider one. Furigana runs
/// about half a main column's width (the bake-off's 0.4 bound admits it;
/// a 0.7 bound split every annotated bubble), while distinct bubbles'
/// lettering differs by more than the 2.5 ceiling allows.
const MIN_COLUMN_WIDTH_RATIO: f64 = 0.4;
const MAX_COLUMN_WIDTH_RATIO: f64 = 2.5;

/// Merges consecutive OCR lines that visually form one paragraph or one
/// vertical-text run into single Text Blocks (ticket 23; tategaki in
/// issue 05). Whitespace-only lines are dropped, the rest sorts into
/// reading order, and each line joins the group above it when the stack
/// or the column test in the module docs holds — anything else passes
/// through unchanged.
pub fn merge_lines(mut blocks: Vec<TextBlock>, source: SourceLanguage) -> Vec<TextBlock> {
    blocks.retain(|line| !line.text.trim().is_empty());
    blocks.sort_by_key(|line| (line.y, line.x));

    let mut out: Vec<TextBlock> = Vec::new();
    let mut group: Option<Group> = None;
    for line in blocks {
        match group.as_mut() {
            Some(g) if g.accepts(&line) => g.extend(line),
            _ => {
                if let Some(g) = group.take() {
                    out.push(g.finish(source));
                }
                group = Some(Group::single(line));
            }
        }
    }
    if let Some(g) = group {
        out.push(g.finish(source));
    }
    out
}

/// The paragraph group under construction: the union `TextBlock` so far
/// (what the pipeline sees), the last accepted LINE's rect — both merge
/// tests judge the next candidate against that line, never the union: the
/// union's growing height would loosen the gap threshold, its growing
/// width would admit staggered lines the previous line doesn't align with
/// (module docs; the `*_ruler_is_the_last_line` tests pin both) — and the
/// member lines, kept so [`Group::finish`] can join their text in reading
/// order rather than arrival order (tategaki columns arrive in x order
/// from the sort, which is backwards for JA/ZH).
struct Group {
    block: TextBlock,
    last_line: TextBlock,
    lines: Vec<TextBlock>,
}

impl Group {
    fn single(line: TextBlock) -> Self {
        Self {
            last_line: line.clone(),
            lines: vec![line.clone()],
            block: line,
        }
    }

    /// Whether `line` visually continues this group: as a stacked line of
    /// the same horizontal paragraph, or as the next column of the same
    /// vertical-text run.
    fn accepts(&self, line: &TextBlock) -> bool {
        self.stack_continues(line) || self.column_continues(line)
    }

    /// The ticket-23 stack test: paragraph leading plus a shared column
    /// (module docs, test 1).
    fn stack_continues(&self, line: &TextBlock) -> bool {
        // Negative gap: the boxes touch or overlap slightly (glyph boxes).
        let gap = line.y - (self.last_line.y + self.last_line.height as i32);
        if f64::from(gap) > MAX_LINE_GAP_RATIO * f64::from(self.last_line.height) {
            return false;
        }
        column_overlap(&self.last_line, line) >= MIN_COLUMN_OVERLAP
    }

    /// The issue-05 column test: two side-by-side tategaki columns of one
    /// bubble (module docs, test 2). Overlapping x-ranges are the stack
    /// test's domain and never reach the gap bound.
    fn column_continues(&self, line: &TextBlock) -> bool {
        if !is_vertical_text(&self.last_line) || !is_vertical_text(line) {
            return false;
        }
        let Some(gap) = horizontal_gap(&self.last_line, line) else {
            return false;
        };
        let narrower = (self.last_line.width.min(line.width) as f64).max(1.0);
        if f64::from(gap) > MAX_COLUMN_GAP_RATIO * narrower {
            return false;
        }
        let ratio = width_ratio(&self.last_line, line);
        row_overlap(&self.last_line, line) >= MIN_ROW_OVERLAP
            && (MIN_COLUMN_WIDTH_RATIO..=MAX_COLUMN_WIDTH_RATIO).contains(&ratio)
    }

    /// Extends the group with an accepted line: union rect, the member
    /// list for [`Group::finish`], and the ruler moves to the new last
    /// line.
    fn extend(&mut self, line: TextBlock) {
        let left = self.block.x.min(line.x);
        let top = self.block.y.min(line.y);
        let right = (self.block.x + self.block.width as i32).max(line.x + line.width as i32);
        let bottom = (self.block.y + self.block.height as i32).max(line.y + line.height as i32);
        self.block.x = left;
        self.block.y = top;
        self.block.width = (right - left) as u32;
        self.block.height = (bottom - top) as u32;
        self.lines.push(line.clone());
        self.last_line = line;
    }

    /// The group's Text Block: the union rect the pipeline sees, its text
    /// joined in reading order — stacked lines top-to-bottom (the input
    /// sort's order), tategaki columns right-to-left for JA/ZH whose
    /// vertical tradition reads that way, left-to-right otherwise, each
    /// column's own fragments top-to-bottom. The column order applies
    /// only when every member is vertical-shaped: the stack test can
    /// admit a horizontal line (a caption under a vertical heading) into
    /// a vertical-first group, and sorting that mixed group by column
    /// would scramble it — it joins top-to-bottom instead.
    fn finish(mut self, source: SourceLanguage) -> TextBlock {
        let vertical = self.lines.iter().all(is_vertical_text);
        if vertical {
            match source {
                SourceLanguage::Ja | SourceLanguage::Zh => self
                    .lines
                    .sort_by_key(|b| (std::cmp::Reverse(b.x), b.y)),
                _ => self.lines.sort_by_key(|b| (b.x, b.y)),
            }
        } else {
            self.lines.sort_by_key(|b| (b.y, b.x));
        }
        let mut text = self.lines[0].text.clone();
        for line in &self.lines[1..] {
            text = join_text(&text, &line.text, source);
        }
        self.block.text = text;
        self.block
    }
}

/// Whether a box is tall and narrow enough to be a tategaki column
/// ([`MIN_COLUMN_ASPECT`]).
fn is_vertical_text(block: &TextBlock) -> bool {
    f64::from(block.height) >= MIN_COLUMN_ASPECT * f64::from(block.width)
}

/// The horizontal distance between two x-disjoint rects, or `None` when
/// their ranges intersect (the stack test's domain).
fn horizontal_gap(a: &TextBlock, b: &TextBlock) -> Option<i32> {
    let a_end = a.x + a.width as i32;
    let b_end = b.x + b.width as i32;
    if a.x < b_end && b.x < a_end {
        return None;
    }
    Some(if a_end <= b.x { b.x - a_end } else { a.x - b_end })
}

/// The two rects' vertical overlap as a share of the shorter height
/// (0.0 = disjoint rows, 1.0 = the shorter sits inside the taller) — the
/// vertical twin of [`column_overlap`].
fn row_overlap(a: &TextBlock, b: &TextBlock) -> f64 {
    let top = a.y.max(b.y);
    let bottom = (a.y + a.height as i32).min(b.y + b.height as i32);
    let overlap = (bottom - top).max(0);
    let shorter = (a.height as i32).min(b.height as i32).max(1);
    f64::from(overlap) / f64::from(shorter)
}

/// The thinner box's width as a share of the wider one (≤ 1.0).
fn width_ratio(a: &TextBlock, b: &TextBlock) -> f64 {
    let wider = (a.width.max(b.width) as f64).max(1.0);
    f64::from(a.width.min(b.width)) / wider
}

/// The two rects' horizontal overlap as a share of the narrower width
/// (0.0 = disjoint columns, 1.0 = the narrower sits inside the wider).
fn column_overlap(a: &TextBlock, b: &TextBlock) -> f64 {
    let left = a.x.max(b.x);
    let right = (a.x + a.width as i32).min(b.x + b.width as i32);
    let overlap = (right - left).max(0);
    let narrower = (a.width as i32).min(b.width as i32).max(1);
    f64::from(overlap) / f64::from(narrower)
}

/// Joins two lines' text for `source`: a space between words of
/// space-delimited scripts (EN, KO), a bare concat for CJK (JA, ZH),
/// where an inter-character space is not part of the writing system.
pub(crate) fn join_text(prev: &str, next: &str, source: SourceLanguage) -> String {
    let (prev, next) = (prev.trim_end(), next.trim_start());
    match source {
        SourceLanguage::En | SourceLanguage::Ko => format!("{prev} {next}"),
        SourceLanguage::Ja | SourceLanguage::Zh => format!("{prev}{next}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A standard OCR line: 100×20 box at (x, y).
    fn line(x: i32, y: i32, text: &str) -> TextBlock {
        TextBlock {
            x,
            y,
            width: 100,
            height: 20,
            text: text.to_string(),
        }
    }

    fn line_sized(x: i32, y: i32, w: u32, h: u32, text: &str) -> TextBlock {
        TextBlock {
            x,
            y,
            width: w,
            height: h,
            text: text.to_string(),
        }
    }

    #[test]
    fn closely_stacked_overlapping_lines_merge_into_one_block() {
        let merged = merge_lines(
            vec![line(100, 0, "Hello"), line(100, 24, "World")],
            SourceLanguage::En,
        );
        assert_eq!(merged.len(), 1);
        let b = &merged[0];
        assert_eq!(
            (b.x, b.y, b.width, b.height),
            (100, 0, 100, 44),
            "the merged block spans the union of both line boxes"
        );
        assert_eq!(b.text, "Hello World");
    }

    #[test]
    fn three_line_paragraph_merges_into_one_block() {
        let merged = merge_lines(
            vec![
                line(100, 0, "The journey"),
                line(100, 24, "continues into"),
                line(100, 48, "the deep woods."),
            ],
            SourceLanguage::En,
        );
        assert_eq!(merged.len(), 1);
        assert_eq!(
            (merged[0].x, merged[0].y, merged[0].width, merged[0].height),
            (100, 0, 100, 68),
            "one union rect over all three lines"
        );
        assert_eq!(merged[0].text, "The journey continues into the deep woods.");
    }

    #[test]
    fn horizontally_distant_blocks_on_the_same_row_stay_separate() {
        let out = merge_lines(
            vec![line(0, 0, "Left label"), line(300, 0, "Right label")],
            SourceLanguage::En,
        );
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].text, "Left label");
        assert_eq!(out[1].text, "Right label");
    }

    #[test]
    fn tight_stack_without_column_overlap_stays_separate() {
        // Menu-like: tight leading, but the items' columns don't line up.
        // Centered items overlapping 40px of the narrower 160px line = 25%
        // (under the column threshold)...
        let out = merge_lines(
            vec![
                line_sized(100, 0, 200, 24, "New Game"),
                line_sized(260, 28, 160, 24, "Load Game"),
            ],
            SourceLanguage::En,
        );
        assert_eq!(out.len(), 2);
        // ...and fully disjoint columns are a fortiori separate.
        let out = merge_lines(
            vec![
                line_sized(100, 0, 200, 24, "Options"),
                line_sized(330, 28, 160, 24, "Credits"),
            ],
            SourceLanguage::En,
        );
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn en_and_ko_join_with_a_space_ja_and_zh_without() {
        let stacked = |first: &str, second: &str, source| {
            merge_lines(vec![line(0, 0, first), line(0, 24, second)], source)[0].text.clone()
        };
        assert_eq!(
            stacked("Hello", "World", SourceLanguage::En),
            "Hello World"
        );
        assert_eq!(stacked("안녕", "하세요", SourceLanguage::Ko), "안녕 하세요");
        assert_eq!(stacked("こんにちは", "世界", SourceLanguage::Ja), "こんにちは世界");
        assert_eq!(stacked("你好", "世界", SourceLanguage::Zh), "你好世界");
    }

    #[test]
    fn single_block_and_non_mergeable_input_pass_through_unchanged() {
        let one = vec![line(50, 60, "Solo")];
        assert_eq!(merge_lines(one.clone(), SourceLanguage::Ja), one);

        // A wide gap (80px between 20px lines) is separate UI text, not a
        // paragraph: byte-identical pass-through, order included.
        let spread = vec![line(0, 0, "Title"), line(0, 100, "Body")];
        assert_eq!(merge_lines(spread.clone(), SourceLanguage::En), spread);
    }

    #[test]
    fn gap_beyond_the_ratio_breaks_the_group() {
        // 16px of leading between 20px lines (over 0.7×) reads as separate
        // UI rows even though the columns line up perfectly.
        let out = merge_lines(
            vec![line(100, 0, "Health"), line(100, 36, "Mana")],
            SourceLanguage::En,
        );
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn the_gap_ruler_is_the_last_line_not_the_growing_union() {
        // The third line's gap (20px) is under 0.7× the union's height
        // (44px) but over 0.7× the last LINE's height (20px). The union
        // must not loosen the threshold with every merge, or the spacing
        // below a paragraph would swallow whatever follows it.
        let out = merge_lines(
            vec![
                line(100, 0, "One"),
                line(100, 24, "Two"),
                line(100, 64, "Three"),
            ],
            SourceLanguage::En,
        );
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].text, "One Two");
        assert_eq!(out[1].text, "Three");
    }

    #[test]
    fn the_column_ruler_is_the_last_line_not_the_growing_union() {
        // The third line overlaps the WIDENING UNION (50% via the first
        // line's wide box) but not the previous line at all — a staggered
        // stack must not chain together on overlap it only has with the
        // union.
        let out = merge_lines(
            vec![
                line_sized(0, 0, 200, 20, "A"),
                line_sized(50, 24, 100, 20, "B"),
                line_sized(150, 48, 100, 20, "C"),
            ],
            SourceLanguage::En,
        );
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].text, "A B");
        assert_eq!(out[1].text, "C");
    }

    #[test]
    fn whitespace_only_lines_are_dropped() {
        let out = merge_lines(
            vec![line(0, 0, "Real"), line(0, 100, "   ")],
            SourceLanguage::En,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].text, "Real");
    }

    #[test]
    fn reading_order_is_normalized_before_merging() {
        // Engine emission order must not matter: the same paragraph in a
        // scrambled order merges to the same block, joined in reading order.
        let out = merge_lines(
            vec![line(100, 24, "World"), line(100, 0, "Hello")],
            SourceLanguage::En,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].text, "Hello World");
    }

    #[test]
    fn overlapping_same_row_boxes_join_into_one_line() {
        // Two boxes on one row whose columns overlap heavily are one text
        // run the engine split in two — the column test merges them.
        let out = merge_lines(
            vec![line(0, 0, "Start"), line(50, 0, "game now")],
            SourceLanguage::En,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].text, "Start game now");
    }

    // ---- Issue 05 (qa-2026-12-24): manga bubble sets ----
    // The synthetic sets the thresholds were picked against (module docs):
    // vertical-text (tategaki) bubbles, airy and close side-by-side
    // bubbles, different-size bubbles, furigana columns, evenly spaced
    // menu rows, and two-column pages. The stacked horizontal bubble —
    // the ticket-23 shape — is `three_line_paragraph_merges_into_one_block`
    // above.

    /// A vertical-text (tategaki) column of one Japanese manga bubble:
    /// a tall narrow box whose width is the glyph height.
    fn tategaki_column(x: i32, w: u32, h: u32, text: &str) -> TextBlock {
        line_sized(x, 40, w, h, text)
    }

    #[test]
    fn vertical_text_bubble_columns_merge_into_one_block_reading_right_to_left() {
        // Japanese manga bubbles run tategaki: the bubble's lines are
        // tall narrow columns side by side, read right to left. Three
        // columns of one bubble (pitch 1.83× width) are ONE text run.
        let merged = merge_lines(
            vec![
                tategaki_column(100, 24, 180, "あいう"),
                tategaki_column(144, 24, 180, "かきく"),
                tategaki_column(188, 24, 180, "さしす"),
            ],
            SourceLanguage::Ja,
        );
        assert_eq!(
            merged.len(),
            1,
            "a tategaki bubble is one Text Block, not one per column"
        );
        let b = &merged[0];
        assert_eq!(
            (b.x, b.y, b.width, b.height),
            (100, 40, 112, 180),
            "the merged block spans the union of the three column boxes"
        );
        assert_eq!(b.text, "さしすかきくあいう", "columns join right to left");
    }

    #[test]
    fn an_airy_vertical_text_bubble_still_merges() {
        // Loose lettering: column pitch 2.3× width (a 31px gap between
        // 24px columns). The column-gap bound must sit above ~1.3×
        // width; the close-bubbles test below pins it under ~1.8×.
        let merged = merge_lines(
            vec![
                tategaki_column(100, 24, 180, "あ"),
                tategaki_column(155, 24, 180, "い"),
                tategaki_column(210, 24, 180, "う"),
            ],
            SourceLanguage::Ja,
        );
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].text, "ういあ");
    }

    #[test]
    fn vertical_text_columns_of_two_page_columns_form_two_blocks() {
        // A two-column tategaki page: each page column is one text run;
        // the 188px gutter (≈ 7.8 column widths) must break the chain —
        // nothing may fuse across it.
        let merged = merge_lines(
            vec![
                tategaki_column(0, 24, 180, "あ"),
                tategaki_column(44, 24, 180, "い"),
                tategaki_column(88, 24, 180, "か"),
                tategaki_column(300, 24, 180, "き"),
                tategaki_column(344, 24, 180, "く"),
                tategaki_column(388, 24, 180, "け"),
            ],
            SourceLanguage::Ja,
        );
        assert_eq!(merged.len(), 2, "one block per page column");
        assert_eq!(merged[0].text, "かいあ");
        assert_eq!(merged[1].text, "けくき");
    }

    #[test]
    fn a_furigana_column_joins_its_bubble() {
        // Furigana runs in its own narrow column beside the main one —
        // about half the width, so the size envelope must admit it (a
        // tighter bound would split every annotated bubble). The reading
        // order is approximate: the furigana column sorts between the
        // main ones instead of hugging its character.
        let merged = merge_lines(
            vec![
                tategaki_column(100, 26, 180, "か"),
                tategaki_column(132, 12, 80, "カ"),
                tategaki_column(150, 26, 180, "き"),
            ],
            SourceLanguage::Ja,
        );
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].text, "きカか");
    }

    #[test]
    fn side_by_side_vertical_bubbles_stay_separate_even_when_close() {
        // Two bubbles side by side with a 43px gap (≈ 1.79 column
        // widths): over the column-gap bound, so both stay whole. This
        // and the airy-bubble test are the two candidates the 1.5 gap
        // bound sits between.
        let merged = merge_lines(
            vec![
                tategaki_column(100, 24, 180, "あ"),
                tategaki_column(144, 24, 180, "い"),
                tategaki_column(188, 24, 180, "う"),
                tategaki_column(255, 24, 180, "か"),
                tategaki_column(299, 24, 180, "き"),
                tategaki_column(343, 24, 180, "く"),
            ],
            SourceLanguage::Ja,
        );
        assert_eq!(merged.len(), 2, "adjacent bubbles must not fuse");
    }

    #[test]
    fn vertical_bubbles_of_different_text_sizes_stay_separate() {
        // The same close gap as a bubble's interior, but the right
        // bubble's lettering is much larger (64px columns vs 24): the
        // width-ratio envelope (0.4) keeps them apart where the gap test
        // alone would merge them.
        let merged = merge_lines(
            vec![
                tategaki_column(100, 24, 180, "あ"),
                tategaki_column(144, 24, 180, "い"),
                tategaki_column(188, 24, 180, "う"),
                tategaki_column(232, 64, 180, "か"),
                tategaki_column(308, 64, 180, "き"),
            ],
            SourceLanguage::Ja,
        );
        assert_eq!(merged.len(), 2);
    }

    #[test]
    fn evenly_spaced_menu_rows_stay_separate_blocks() {
        // Four single-line menu rows, aligned columns, pitch 2× row
        // height (a 24px gap on 24px rows = 1.0× height). Over the 0.7
        // stack bound — and this set is why it stays 0.7: at a 1.0 bound
        // these rows would all fuse into one block.
        let out = merge_lines(
            vec![
                line_sized(100, 0, 200, 24, "New Game"),
                line_sized(100, 48, 200, 24, "Load Game"),
                line_sized(100, 96, 200, 24, "Options"),
                line_sized(100, 144, 200, 24, "Quit"),
            ],
            SourceLanguage::En,
        );
        assert_eq!(out.len(), 4, "each menu row is its own Text Block");
    }

    #[test]
    fn horizontal_two_column_lines_never_merge_across_columns() {
        // Wide line boxes are never vertical-text shaped, so the column
        // test cannot fuse a newspaper-style two-column page; the chain
        // meets the lines interleaved across the gutter and keeps them
        // all separate (today's behavior, pinned).
        let out = merge_lines(
            vec![
                line_sized(0, 0, 200, 20, "left one"),
                line_sized(0, 24, 200, 20, "left two"),
                line_sized(240, 0, 200, 20, "right one"),
                line_sized(240, 24, 200, 20, "right two"),
            ],
            SourceLanguage::En,
        );
        assert_eq!(out.len(), 4);
        assert!(
            out.iter()
                .all(|b| b.text.len() < "left one".len() + "right one".len()),
            "no block may span both columns"
        );
    }

    #[test]
    fn a_horizontal_caption_below_a_vertical_heading_joins_top_to_bottom() {
        // Mixed-shape group (qa-2026-12-24 review): a wide caption directly
        // under a tall narrow heading stacks onto it (gap 10px ≤ 0.7×180;
        // the caption covers 14 of the heading's 24px width ≥ 0.5), so one
        // group holds both shapes. It must join top-to-bottom (arrival
        // order) like any stacked paragraph — sorting the caption
        // (x=110) right-to-left before the heading (x=100) would scramble
        // it; only uniformly vertical groups read right-to-left.
        let merged = merge_lines(
            vec![
                line_sized(100, 0, 24, 180, "見出し"),
                line_sized(110, 190, 200, 24, "キャプション"),
            ],
            SourceLanguage::Ja,
        );
        assert_eq!(merged.len(), 1, "the caption stacks onto the heading");
        assert_eq!(
            merged[0].text, "見出しキャプション",
            "a mixed-shape group joins top-to-bottom, heading before caption"
        );
    }
}
