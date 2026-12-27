//! Offsets, slices and anchors over canonical section text.
//!
//! Offsets are UTF-16 code units because that is what the DOM counts in, so the web view
//! and the core agree without converting.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::LazyLock;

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

/// Marks a hyphen at the end of a printed line that only broke the word.
pub const BREAK: char = '\u{AD}';
/// Marks a hyphen at the end of a printed line that belongs to the word.
pub const KEEP: char = '\u{2011}';

/// How often each word is in a book. The book itself is the dictionary that tells whether a
/// hyphen at the end of a line belongs to the word: "well-" and "known" keep theirs if
/// "well-known" is more common in it than "wellknown".
pub struct Words(HashMap<String, usize>);

impl Words {
    pub fn count(pages: &[String]) -> Self {
        static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\p{L}+(?:-\p{L}+)*").unwrap());
        let mut counts: HashMap<String, usize> = HashMap::new();
        for page in pages.iter() {
            for word in WORD.find_iter(page) {
                let word = word.as_str().to_lowercase();
                for pair in word.split('-').collect::<Vec<_>>().windows(2) {
                    *counts.entry(pair.join("-")).or_default() += 1;
                }
                *counts.entry(word).or_default() += 1;
            }
        }
        Words(counts)
    }

    pub fn keep_hyphen(&self, before: &str, after: &str) -> bool {
        let count = |w: String| self.0.get(&w).copied().unwrap_or(0);
        let (a, b) = (before.to_lowercase(), after.to_lowercase());
        let (whole, hyphened) = (count(format!("{a}{b}")), count(format!("{a}-{b}")));
        let particle = matches!(b.as_str(), "то" | "либо" | "нибудь" | "таки") || a == "кое";
        if whole == hyphened { particle } else { hyphened > whole }
    }
}

/// Decides for each hyphen at the end of a line whether it belongs to the word, and marks it.
/// The text keeps its length, so offsets into it stay the same.
pub fn mark_line_hyphens(pages: &mut [String]) -> Words {
    static SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\p{L}+)[-\u{2010}]([ \t]*\n\s*)(\p{Ll}+)").unwrap());
    let words = Words::count(pages);
    for page in pages.iter_mut() {
        *page = SPLIT
            .replace_all(page, |c: &regex::Captures| {
                format!("{}{}{}{}", &c[1], if words.keep_hyphen(&c[1], &c[3]) { KEEP } else { BREAK }, &c[2], &c[3])
            })
            .into_owned();
    }
    words
}

/// Puts words together that were split at the end of a line, and drops invisible hyphens.
pub fn join_lines(s: &str) -> String {
    static SOFT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\u{AD}(?:[ \t]*\n\s*)?").unwrap());
    static KEPT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\u{2011}[ \t]*\n\s*").unwrap());
    if !s.contains([BREAK, KEEP]) {
        return s.to_string();
    }
    KEPT.replace_all(&SOFT.replace_all(s, ""), "-").into_owned()
}

/// Collapses runs of whitespace, for showing text to people.
pub fn tidy(s: &str) -> String {
    join_lines(s).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Grows a range to the full sentences it touches, staying inside `within`. The web view does the
/// same with the browser's rules, in `sentences` of `anchors.ts`.
pub fn sentences(text: &str, (start, end): (usize, usize), within: (usize, usize)) -> (usize, usize) {
    static END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"[.!?…]+[”"’'»)\]]*\s+|[。！？]+[」』）”]*"#).unwrap());
    static SHORT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?:^|[\s(«“".])(?:\p{Lu}|Dr|Mr|Mrs|Ms|Prof|St|vs|e\.g|i\.e|Дж|Св|Ст|проф|напр|см|ср|рис|табл)\.\s*$"#).unwrap()
    });
    static OPEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\([^()]{0,200}$").unwrap());
    static GOES_ON: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\s,;:–—-]*\p{Ll}").unwrap());
    let part = slice16(text, within.0, within.1);
    let (from, to) = (byte_at(part, start.saturating_sub(within.0)), byte_at(part, end.saturating_sub(within.0)));
    let (mut a, mut b) = (0, part.len());
    for m in END.find_iter(part) {
        let (before, after) = (&part[a..m.end()], &part[m.end()..]);
        if (SHORT.is_match(before) && !before.trim_end().ends_with(" I.")) || OPEN.is_match(before) || GOES_ON.is_match(after) {
            continue;
        }
        if m.end() <= from {
            a = m.end();
        } else if m.end() >= to {
            b = m.end();
            break;
        }
    }
    let at = |byte: usize| within.0 + len16(&part[..byte]);
    trim_range(text, at(a), at(b))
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
        // Which hyphens are marked can change between extractions. Every kind is one unit long.
        let plain = |s: &str| s.replace([BREAK, KEEP], "-");
        let (exact, prefix, suffix) = (plain(&self.exact), plain(&self.prefix), plain(&self.suffix));
        let mut best: Option<((usize, isize, isize), Pos, usize)> = None;
        for (section, text) in sections.iter().enumerate() {
            let text = plain(text);
            for (byte, _) in text.match_indices(exact.as_str()) {
                let after = &text[byte + exact.len()..];
                let context = common(prefix.chars().rev(), text[..byte].chars().rev())
                    + common(suffix.chars(), after.chars());
                let offset = len16(&text[..byte]);
                let score = (
                    context,
                    -(section.abs_diff(was.section) as isize),
                    -(offset.abs_diff(was.offset) as isize),
                );
                if best.as_ref().is_none_or(|(s, ..)| score > *s) {
                    let pos = Pos { section, offset };
                    best = Some((score, pos, offset + len16(&exact)));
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
    fn grows_a_word_to_its_sentence() {
        let grow = |text: &str, part: &str| {
            let start = len16(&text[..text.find(part).unwrap()]);
            let (a, b) = sentences(text, (start, start + len16(part)), (0, len16(text)));
            slice16(text, a, b).to_string()
        };
        assert_eq!(grow("First 😀 one. The second\none is here! Third.", "second"), "The second\none is here!");
        assert_eq!(grow("A b c. D e f. G h i.", "c. D"), "A b c. D e f.");
        assert_eq!(grow("One. Then Dr. Smith met J. K. Rowling. She said no.", "met"), "Then Dr. Smith met J. K. Rowling.");
        assert_eq!(grow("One. Some ask (“Shall we?”) or judge (“Is it?”). Next.", "ask"), "Some ask (“Shall we?”) or judge (“Is it?”).");
        assert_eq!(grow("Раз два. Три четыре? Пять.", "четыре"), "Три четыре?");
        assert_eq!(grow("He and I. They left.", "He"), "He and I.");
        assert_eq!(grow("One. “Go!” he said. Two.", "said"), "“Go!” he said.");
    }

    #[test]
    fn finds_loosely_written_quotes() {
        let text = "😀 He said: “Don’t\n stop”, twice.";
        let (a, b) = find_loose(text, "said \"don't STOP\"").unwrap();
        assert_eq!(slice16(text, a, b), "said: “Don’t\n stop");
        assert_eq!(find_loose(text, "…"), None);
    }

    #[test]
    fn joins_words_split_at_line_ends() {
        let page = "Хорошо известно. Кто-нибудь рассматрива-\nет какой-\nнибудь well-\nknown способ. A well-known fact, 1990-\n1995.";
        let mut pages = vec![page.to_string()];
        mark_line_hyphens(&mut pages);
        assert_eq!(len16(&pages[0]), len16(page));
        assert_eq!(tidy(&pages[0]), "Хорошо известно. Кто-нибудь рассматривает какой-нибудь well-known способ. A well-known fact, 1990- 1995.");
        let quote = Quote::capture(page, 17, 40);
        assert_eq!(quote.locate(&pages, Pos { section: 0, offset: 17 }).unwrap(), (Pos { section: 0, offset: 17 }, 40));
        assert!(find_loose(&pages[0], "рассматривает").is_some());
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
