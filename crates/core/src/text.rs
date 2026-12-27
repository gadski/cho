//! Offsets, slices and anchors over canonical section text.
//!
//! Offsets are UTF-16 code units because that is what the DOM counts in, so the web view
//! and the core agree without converting.

use serde::{Deserialize, Serialize};

/// A place in a book. Ordering is reading order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Pos {
    pub section: usize,
    pub offset: usize,
}

pub fn len16(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// Byte index of a UTF-16 offset. Past the end gives the end; inside a surrogate pair
/// rounds up to the next character.
pub fn byte_at(s: &str, offset: usize) -> usize {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        if units >= offset {
            return i;
        }
        units += c.len_utf16();
    }
    s.len()
}

pub fn slice16(s: &str, start: usize, end: usize) -> &str {
    let a = byte_at(s, start);
    let b = byte_at(s, end).max(a);
    &s[a..b]
}

/// Shrinks a range so it neither starts nor ends with whitespace.
pub fn trim_range(s: &str, start: usize, end: usize) -> (usize, usize) {
    let part = slice16(s, start, end);
    let start = start + len16(&part[..part.len() - part.trim_start().len()]);
    (start, start + len16(part.trim()))
}

/// Collapses runs of whitespace, for showing text to people.
pub fn tidy(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

const CONTEXT: usize = 48;

/// Text kept next to an offset range so it can be found again if the offsets ever shift.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quote {
    pub exact: String,
    pub prefix: String,
    pub suffix: String,
}

impl Quote {
    pub fn capture(text: &str, start: usize, end: usize) -> Self {
        Quote {
            exact: slice16(text, start, end).to_string(),
            prefix: slice16(text, start.saturating_sub(CONTEXT), start).to_string(),
            suffix: slice16(text, end, end + CONTEXT).to_string(),
        }
    }

    /// Finds the quote again. Among several matches, the one with the most matching
    /// context wins, then the one nearest to where it used to be.
    pub fn locate(&self, sections: &[String], was: Pos) -> Option<(Pos, usize)> {
        if self.exact.is_empty() {
            return None;
        }
        let mut best: Option<((usize, isize, isize), Pos, usize)> = None;
        for (section, text) in sections.iter().enumerate() {
            for (byte, _) in text.match_indices(self.exact.as_str()) {
                let after = &text[byte + self.exact.len()..];
                let context = common(self.prefix.chars().rev(), text[..byte].chars().rev())
                    + common(self.suffix.chars(), after.chars());
                let offset = len16(&text[..byte]);
                let score = (
                    context,
                    -(section.abs_diff(was.section) as isize),
                    -(offset.abs_diff(was.offset) as isize),
                );
                if best.as_ref().is_none_or(|(s, ..)| score > *s) {
                    let pos = Pos { section, offset };
                    best = Some((score, pos, offset + len16(&self.exact)));
                }
            }
        }
        best.map(|(_, pos, end)| (pos, end))
    }
}

fn common(a: impl Iterator<Item = char>, b: impl Iterator<Item = char>) -> usize {
    a.zip(b).take_while(|(x, y)| x == y).count()
}

/// Finds a quote that may differ in case, spacing and punctuation. Returns its offsets.
pub fn find_loose(text: &str, quote: &str) -> Option<(usize, usize)> {
    fn letters(s: &str) -> impl Iterator<Item = (usize, usize, char)> + '_ {
        let mut at = 0;
        s.chars().flat_map(move |c| {
            let start = at;
            at += c.len_utf16();
            let end = at;
            c.to_lowercase().filter(|c| c.is_alphanumeric()).map(move |c| (start, end, c))
        })
    }
    let needle: String = letters(quote).map(|l| l.2).collect();
    if needle.is_empty() {
        return None;
    }
    let hay: Vec<_> = letters(text).collect();
    let plain: String = hay.iter().map(|l| l.2).collect();
    let first = plain[..plain.find(&needle)?].chars().count();
    let last = first + needle.chars().count() - 1;
    Some((hay[first].0, hay[last].1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slices_by_utf16_units() {
        let s = "a😀б c";
        assert_eq!(len16(s), 6);
        assert_eq!(slice16(s, 1, 3), "😀");
        assert_eq!(slice16(s, 3, 4), "б");
        assert_eq!(slice16(s, 5, 99), "c");
    }

    #[test]
    fn finds_loosely_written_quotes() {
        let text = "😀 He said: “Don’t\n stop”, twice.";
        let (a, b) = find_loose(text, "said \"don't STOP\"").unwrap();
        assert_eq!(slice16(text, a, b), "said: “Don’t\n stop");
        assert_eq!(find_loose(text, "…"), None);
    }

    #[test]
    fn trims_whitespace_from_ranges() {
        assert_eq!(trim_range("ab  cd \n ef", 2, 9), (4, 6));
        assert_eq!(trim_range("    ", 1, 3), (3, 3));
    }

    #[test]
    fn locates_a_shifted_quote_by_its_context() {
        let old = "He said yes. Then she said yes. Done.";
        let q = Quote::capture(old, 27, 30);
        assert_eq!(q.exact, "yes");
        let new = vec!["yes yes".to_string(), format!("New words. {old}")];
        let (pos, end) = q.locate(&new, Pos { section: 0, offset: 27 }).unwrap();
        assert_eq!((pos.section, pos.offset, end), (1, 38, 41));
    }
}
