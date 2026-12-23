//! Passage ids: every passage a tool returns carries one (`S1`, `S2`, ...), and the model writes
//! `[[S3]]` after a statement it took from that passage. [`MarkScanner`] finds those marks in a
//! streamed answer, also when a mark is split across pieces
//! (docs/desktop/phases/phase-10-claude-subscription.md §3). Pure.

const OPEN: &str = "[[";
const CLOSE: &str = "]]";
/// Longest text held back while waiting for a mark to close, in bytes.
const MAX_MARK: usize = 80;

/// The id of the passage at `index` (0-based) in this question.
#[must_use]
pub fn passage_id(index: usize) -> String {
    format!("S{}", index + 1)
}

/// The passage index an id names; `None` when it is not a passage id.
#[must_use]
pub fn passage_index(id: &str) -> Option<usize> {
    let digits = id.trim().strip_prefix('S')?;
    let plain = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    plain.then(|| digits.parse::<usize>().ok())??.checked_sub(1)
}

/// A piece of scanned answer text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scanned {
    /// Text to show.
    Text(String),
    /// A mark naming the passage at this index (which may not exist).
    Mark(usize),
}

/// Splits streamed text into plain text and passage marks. A space before a mark is dropped,
/// because the citation number brings its own.
#[derive(Debug, Default)]
pub struct MarkScanner {
    held: String,
}

/// The passages a closed mark names: `S3`, or several as `S3, S4`; `None` for other text.
fn named(inner: &str) -> Option<Vec<usize>> {
    inner.split([',', ';']).map(passage_index).collect()
}

/// How much of `text`'s end could still become a mark (with the space before it), in bytes.
fn possible_mark_len(text: &str) -> usize {
    let brackets = usize::from(text.ends_with('['));
    let before = &text[..text.len() - brackets];
    brackets + usize::from(before.ends_with(' '))
}

impl MarkScanner {
    /// Adds a streamed piece and returns what is now certain.
    pub fn push(&mut self, piece: &str) -> Vec<Scanned> {
        self.held.push_str(piece);
        let mut out = Vec::new();
        while let Some(at) = self.held.find(OPEN) {
            let inside = at + OPEN.len();
            if let Some(len) = self.held[inside..].find(CLOSE) {
                let marks = named(&self.held[inside..inside + len]);
                let end = inside + len + CLOSE.len();
                match marks {
                    Some(marks) => {
                        let before = &self.held[..at];
                        emit(&mut out, before.strip_suffix(' ').unwrap_or(before));
                        out.extend(marks.into_iter().map(Scanned::Mark));
                    }
                    None => emit(&mut out, &self.held[..end]),
                }
                self.held.drain(..end);
            } else if self.held.len() - inside <= MAX_MARK {
                let keep_from = at - usize::from(self.held[..at].ends_with(' '));
                emit(&mut out, &self.held[..keep_from]);
                self.held.drain(..keep_from);
                return out;
            } else {
                emit(&mut out, &self.held[..inside]);
                self.held.drain(..inside);
            }
        }
        let sure = self.held.len() - possible_mark_len(&self.held);
        emit(&mut out, &self.held[..sure]);
        self.held.drain(..sure);
        out
    }

    /// Ends the text: what was held back, without a mark that never closed.
    pub fn finish(&mut self) -> Vec<Scanned> {
        let held = std::mem::take(&mut self.held);
        let kept = held.find(OPEN).map_or(held.as_str(), |at| &held[..at]);
        let mut out = Vec::new();
        emit(&mut out, kept);
        out
    }
}

fn emit(out: &mut Vec<Scanned>, text: &str) {
    if !text.is_empty() {
        out.push(Scanned::Text(text.to_owned()));
    }
}

#[cfg(test)]
mod tests {
    use super::{MarkScanner, Scanned, passage_id, passage_index};
    use proptest::prelude::*;

    /// Scans `pieces` and joins the result: text as is, marks as `<index>`.
    fn scan(pieces: &[&str]) -> String {
        let mut scanner = MarkScanner::default();
        let mut found: Vec<Scanned> = pieces.iter().flat_map(|p| scanner.push(p)).collect();
        found.extend(scanner.finish());
        found
            .into_iter()
            .map(|s| match s {
                Scanned::Text(t) => t,
                Scanned::Mark(i) => format!("<{i}>"),
            })
            .collect()
    }

    #[test]
    fn finds_marks_and_drops_the_space_before_them() {
        assert_eq!(scan(&["Void [[S1]]. Also[[S12]]."]), "Void<0>. Also<11>.");
        assert_eq!(
            scan(&["Both [[S1]][[S2]] and [[S3, S4]]"]),
            "Both<0><1> and<2><3>"
        );
    }

    #[test]
    fn finds_a_mark_split_across_pieces() {
        assert_eq!(
            scan(&["Void", " ", "[", "[", "S", "1", "]", "]", "."]),
            "Void<0>."
        );
    }

    #[test]
    fn keeps_brackets_that_are_not_marks() {
        let kept = [
            "a [1] b",
            "see [[note]] here",
            "x [[S0]] y",
            "[link](u)",
            "end [",
        ];
        for text in kept {
            assert_eq!(scan(&[text]), text);
        }
        let long = format!("[[{}", "x".repeat(200));
        assert_eq!(scan(&[&long, " tail"]), format!("{long} tail"));
    }

    #[test]
    fn drops_a_mark_that_never_closes() {
        assert_eq!(scan(&["Void [[S1"]), "Void ");
    }

    #[test]
    fn ids_start_at_one() {
        assert_eq!(passage_id(0), "S1");
        assert_eq!((passage_index("S1"), passage_index("S0")), (Some(0), None));
        assert_eq!((passage_index("D1"), passage_index("S+1")), (None, None));
    }

    proptest! {
        #[test]
        fn the_cuts_between_pieces_never_change_the_result(
            text in "[ a\\[\\]S1-3é,]{0,60}",
            cuts in proptest::collection::vec(0usize..60, 0..6),
        ) {
            let mut at: Vec<usize> = cuts.into_iter().filter(|c| text.is_char_boundary(*c)).collect();
            at.extend([0, text.len()]);
            at.retain(|c| *c <= text.len());
            at.sort_unstable();
            let pieces: Vec<&str> = at.windows(2).map(|w| &text[w[0]..w[1]]).collect();
            prop_assert_eq!(scan(&pieces), scan(&[&text]));
        }
    }
}
