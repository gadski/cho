//! What the reader has seen, and how it is written out for the model.

use crate::prompts::esc;
use anyhow::Result;
use cho_core::store::{chapter_at, Chapter, Kind, Part};
use cho_core::text::{len16, tidy};
use cho_core::{Core, Pos};
use serde::Deserialize;
use std::collections::HashMap;

/// A stretch of one section.
pub type Range = (usize, usize, usize);

/// The page on screen, as the web view reports it.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Page {
    pub section: usize,
    pub start: usize,
    pub end: usize,
}

impl Page {
    pub fn range(&self) -> Range {
        (self.section, self.start, self.end)
    }

    /// The last place on the page, for telling which chapter it belongs to.
    pub fn last(&self) -> Pos {
        Pos { section: self.section, offset: self.end.saturating_sub(1).max(self.start) }
    }
}

/// Sorts ranges and joins those that touch.
pub fn join(mut ranges: Vec<Range>) -> Vec<Range> {
    ranges.retain(|r| r.1 < r.2);
    ranges.sort_unstable();
    let mut out: Vec<Range> = vec![];
    for r in ranges {
        match out.last_mut() {
            Some(last) if last.0 == r.0 && r.1 <= last.2 + 2 => last.2 = last.2.max(r.2),
            _ => out.push(r),
        }
    }
    out
}

/// `a` without anything in `b`. Both must be joined.
pub fn without(a: &[Range], b: &[Range]) -> Vec<Range> {
    let mut out = vec![];
    for &(section, mut from, to) in a {
        for &(_, start, end) in b.iter().filter(|r| r.0 == section) {
            if end <= from || start >= to {
                continue;
            }
            if start > from {
                out.push((section, from, start));
            }
            from = from.max(end);
        }
        if from < to {
            out.push((section, from, to));
        }
    }
    out
}

/// Everything read, plus the page on screen even when it does not count as read yet.
pub fn seen(core: &Core, book: &str, page: Page) -> Result<Vec<Range>> {
    let mut all = core.read_ranges(book)?;
    all.push(page.range());
    Ok(join(all))
}

/// The text of some ranges, with chapter titles, and a mark where the reader left something out.
pub fn write_out(core: &Core, book: &str, chapters: &[Chapter], ranges: &[Range]) -> Result<String> {
    let mut out = String::new();
    let mut title: Option<usize> = None;
    let mut last: Option<Pos> = None;
    for &(section, start, end) in ranges {
        // A range can run over several chapters of the same file.
        let mut cuts = vec![start];
        cuts.extend(chapters.iter().filter(|c| c.start.section == section).map(|c| c.start.offset).filter(|o| (start + 1..end).contains(o)));
        cuts.push(end);
        cuts.dedup();
        for cut in cuts.windows(2) {
            let (from, to) = (Pos { section, offset: cut[0] }, Pos { section, offset: cut[1] });
            if last.is_some_and(|last| !core.text(book, last, from).unwrap_or_default().trim().is_empty()) {
                out.push_str("\n[… a part the reader has not read …]\n");
            }
            let chapter = chapter_at(chapters, from);
            if chapter.map(|c| c.index) != title {
                title = chapter.map(|c| c.index);
                if let Some(c) = chapter {
                    out.push_str(&format!("\n# {}\n", esc(&tidy(&c.title))));
                }
            }
            out.push_str(&esc(&core.text_with_images(book, from, to)?));
            last = Some(to);
        }
    }
    Ok(out.trim().to_string())
}

/// One sentence on what cho knows, for the top of the chat.
pub fn knowledge(core: &Core, book: &str, parts: &[Part], page: Page) -> Result<(String, bool)> {
    let body: Vec<&Part> = parts.iter().filter(|p| p.kind == Kind::Body).collect();
    let here = body.iter().rposition(|p| p.start <= page.last());
    let Some(here) = here else { return Ok(("cho knows the pages you have read".into(), false)) };
    let mut read = 0;
    for p in &body[..here] {
        read += usize::from(core.read_share(book, p.start, p.end)? > 0.9);
    }
    let title = tidy(&body[here].title);
    Ok(match read {
        _ if read == here => ("cho knows up to this page".into(), false),
        _ if core.book(book)?.format == "pdf" => ("cho knows the pages you have read".into(), true),
        0 => (format!("cho knows only the pages you have read in “{title}”"), true),
        n => (format!("cho knows {n} of the {here} chapters before this one, and “{title}” up to this page"), true),
    })
}

/// A piece of the book found by its words.
#[derive(Debug, Clone)]
pub struct Passage {
    pub part: usize,
    pub text: String,
}

/// Finds the pieces of `ranges` that share the most telling words with a query. The query should
/// be in the language of the book.
pub fn find(core: &Core, book: &str, parts: &[Part], ranges: &[Range], query: &str, budget: usize) -> Result<Vec<Passage>> {
    let terms = stems(query);
    if terms.is_empty() {
        return Ok(vec![]);
    }
    let mut pieces: Vec<Passage> = vec![];
    for &(section, start, end) in ranges {
        for (i, p) in parts.iter().enumerate().filter(|(_, p)| p.kind == Kind::Body) {
            let from = p.start.max(Pos { section, offset: start });
            let to = p.end.min(Pos { section, offset: end });
            if from >= to {
                continue;
            }
            let mut piece = String::new();
            for line in core.text_with_images(book, from, to)?.lines().filter(|l| !l.trim().is_empty()) {
                piece.push_str(line.trim());
                piece.push('\n');
                if piece.len() > 700 {
                    pieces.push(Passage { part: i, text: std::mem::take(&mut piece) });
                }
            }
            if !piece.is_empty() {
                pieces.push(Passage { part: i, text: piece });
            }
        }
    }
    let counts: Vec<HashMap<usize, usize>> = pieces
        .iter()
        .map(|p| {
            let mut found = HashMap::new();
            for word in words(&p.text) {
                if let Some(t) = terms.iter().position(|t| word.starts_with(t.as_str())) {
                    *found.entry(t).or_default() += 1;
                }
            }
            found
        })
        .collect();
    let rarity: Vec<f64> = (0..terms.len())
        .map(|t| ((pieces.len() + 1) as f64 / (counts.iter().filter(|c| c.contains_key(&t)).count() + 1) as f64).ln())
        .collect();
    let mut order: Vec<(f64, usize)> = counts
        .iter()
        .enumerate()
        .map(|(i, c)| (c.iter().map(|(t, n)| rarity[*t] * (1.0 + (*n as f64).ln())).sum(), i))
        .filter(|(score, _)| *score > 0.0)
        .collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut room = budget;
    let mut out = vec![];
    for (_, i) in order {
        let size = len16(&pieces[i].text);
        if size > room {
            break;
        }
        room -= size;
        out.push(pieces[i].clone());
    }
    Ok(out)
}

fn words(s: &str) -> impl Iterator<Item = String> + '_ {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase)
}

/// Words without their endings, so "habits" finds "habit" and "привычки" finds "привычку".
fn stems(query: &str) -> Vec<String> {
    let mut out: Vec<String> = words(query)
        .filter(|w| w.chars().count() > 2)
        .map(|w| {
            let n = w.chars().count();
            w.chars().take(if n > 5 { n - 2 } else { n }).collect()
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_and_subtracts_ranges() {
        let read = join(vec![(1, 50, 90), (0, 0, 10), (1, 0, 51), (2, 5, 5)]);
        assert_eq!(read, [(0, 0, 10), (1, 0, 90)]);
        assert_eq!(without(&read, &[(1, 10, 20), (1, 80, 95)]), [(0, 0, 10), (1, 0, 10), (1, 20, 80)]);
        assert!(without(&read, &read).is_empty());
    }

    #[test]
    fn stems_words() {
        assert_eq!(stems("What habits, привычки"), ["habi", "what", "привыч"]);
    }
}
