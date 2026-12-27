//! Repairs pages of a PDF that the quick reading was unsure about.
//!
//! The model sees numbered words and says which of them belong together. It never sends text
//! back, and an answer that does not use every word exactly once is not taken. So a repair can
//! be wrong about what is a table, but it cannot change what the author wrote.

use crate::claude::Stop;
use crate::prompts::{self, esc};
use crate::provider::{AiError, Result};
use crate::Assistant;
use cho_core::layout::{Block, BlockKind, Run};
use cho_core::text::slice16;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ops::RangeInclusive;

/// Blocks sent before and after a table, for its title and its rest.
const AROUND: usize = 6;
/// More words than this would take long and go wrong more often.
const MOST_WORDS: usize = 2500;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Checked {
    Repaired,
    Same,
}

#[derive(Debug, Deserialize)]
struct Answer {
    same: bool,
    blocks: Vec<AnswerBlock>,
}

#[derive(Debug, Deserialize)]
struct AnswerBlock {
    kind: BlockKind,
    level: usize,
    words: String,
    rows: Vec<Vec<String>>,
    image: String,
}

/// A word on a page. `line` tells which stretch of the quick reading it is from.
struct Word {
    page: usize,
    start: usize,
    end: usize,
    line: usize,
}

impl Assistant {
    /// Looks at one doubtful page. The repair waits in the library until the book is opened again.
    pub(crate) fn check_page(&self, book: &str, page: usize, sketches: &HashMap<usize, String>, stop: &Stop) -> Result<Checked> {
        let (pages, blocks) = self.core.pdf_blocks(book)?;
        let Some(range) = region(&blocks, page) else {
            self.core.add_pdf_check(book, page, None)?;
            return Ok(Checked::Same);
        };
        let old = &blocks[range];
        let words = words_of(old, &pages);
        if words.is_empty() || words.len() > MOST_WORDS {
            self.core.add_pdf_check(book, page, None)?;
            return Ok(Checked::Same);
        }
        let mut message = describe(old, &words, &pages);
        let mut on: Vec<usize> = words.iter().map(|w| w.page).collect();
        on.dedup();
        for p in on {
            if let Some(sketch) = sketches.get(&p) {
                message += &format!("\n<sketch page=\"{}\">\n{}\n</sketch>", p + 1, esc(sketch));
            }
        }
        let mut complaint = String::new();
        for _ in 0..2 {
            let (answer, _) = self.once(prompts::REPAIR, &prompts::repair_schema(), "medium", &format!("{message}{complaint}"), stop)?;
            let answer: Answer = serde_json::from_value(answer).map_err(|e| AiError::other(e.to_string()))?;
            if answer.same {
                break;
            }
            match build(&answer.blocks, old, &words) {
                Ok(new) => {
                    self.core.add_pdf_check(book, page, Some(&new))?;
                    return Ok(Checked::Repaired);
                }
                Err(e) => complaint = format!("\n<mistake>Your last answer could not be used: {}</mistake>", esc(&e)),
            }
        }
        self.core.add_pdf_check(book, page, None)?;
        Ok(Checked::Same)
    }
}

/// The blocks to look at: around the tables of a page, or the whole page if it has none.
fn region(blocks: &[Block], page: usize) -> Option<RangeInclusive<usize>> {
    let on = |b: &Block| b.all_runs().any(|r| r.0 == page);
    let tables: Vec<usize> = (0..blocks.len()).filter(|&i| blocks[i].kind == BlockKind::Table && on(&blocks[i])).collect();
    if let (Some(first), Some(last)) = (tables.first(), tables.last()) {
        return Some(first.saturating_sub(AROUND)..=(last + AROUND).min(blocks.len() - 1));
    }
    Some(blocks.iter().position(on)?..=blocks.iter().rposition(on)?)
}

fn words_of(blocks: &[Block], pages: &[String]) -> Vec<Word> {
    let mut words: Vec<Word> = vec![];
    for (line, &(page, start, end)) in blocks.iter().flat_map(Block::all_runs).enumerate() {
        let mut at = start;
        let mut open = false;
        for c in pages.get(page).map_or("", |t| slice16(t, start, end)).chars() {
            let next = at + c.len_utf16();
            if c.is_whitespace() {
                open = false;
            } else if open {
                words.last_mut().unwrap().end = next;
            } else {
                words.push(Word { page, start: at, end: next, line });
                open = true;
            }
            at = next;
        }
    }
    words
}

fn describe(blocks: &[Block], words: &[Word], pages: &[String]) -> String {
    let mut out = String::from("<words>");
    for (i, w) in words.iter().enumerate() {
        let before = i.checked_sub(1).map(|b| &words[b]);
        if before.is_none_or(|b| b.page != w.page) {
            out += &format!("\n[page {}]", w.page + 1);
        }
        out += if before.is_none_or(|b| b.line != w.line) { "\n" } else { " " };
        // A hyphen that only broke the word at the end of a line is a soft one here.
        let text = slice16(&pages[w.page], w.start, w.end).replace(['\u{AD}', '\u{2011}'], "-");
        out += &format!("⟨{}⟩{}", i + 1, esc(&text));
    }
    out += "\n</words>\n<blocks>\n";
    let mut next = 1;
    let mut lines = 0;
    let mut numbers = |runs: usize| {
        lines += runs;
        let from = next;
        while next <= words.len() && words[next - 1].line < lines {
            next += 1;
        }
        if next > from { format!("{from}-{}", next - 1) } else { String::new() }
    };
    for b in blocks {
        let kind = serde_json::to_value(b.kind).ok().and_then(|k| k.as_str().map(String::from)).unwrap_or_default();
        out += &kind;
        if let Some(level) = b.level.filter(|_| b.kind == BlockKind::Heading) {
            out += &format!(" level {level}");
        }
        if let Some(image) = &b.image {
            out += &format!(" {image}");
        }
        let plain = numbers(b.runs.len());
        out += &format!(" {plain}\n");
        for row in b.cells.iter().flatten() {
            let cells: Vec<String> = row.iter().map(|cell| numbers(cell.len())).collect();
            out += &format!("  | {} |\n", cells.join(" | "));
        }
    }
    out + "</blocks>"
}

/// Makes blocks from an answer, or says what is wrong with it.
fn build(answer: &[AnswerBlock], old: &[Block], words: &[Word]) -> std::result::Result<Vec<Block>, String> {
    let mut used = vec![false; words.len()];
    let mut take = |list: &str| -> std::result::Result<Vec<Run>, String> {
        let mut runs: Vec<Run> = vec![];
        let mut line = None;
        for part in list.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (a, b) = part.split_once('-').unwrap_or((part, part));
            let (Ok(a), Ok(b)) = (a.trim().parse::<usize>(), b.trim().parse::<usize>()) else {
                return Err(format!("{part:?} is not a range of numbers"));
            };
            if a == 0 || a > b || b > words.len() {
                return Err(format!("there are no words {part}"));
            }
            for i in a - 1..b {
                if std::mem::replace(&mut used[i], true) {
                    return Err(format!("word {} is used twice", i + 1));
                }
                let w = &words[i];
                match runs.last_mut() {
                    Some(r) if line == Some(w.line) && r.2 <= w.start && i >= a => r.2 = w.end,
                    _ => runs.push((w.page, w.start, w.end)),
                }
                line = Some(w.line);
            }
            line = None;
        }
        Ok(runs)
    };
    let mut new = vec![];
    for a in answer {
        let runs = take(&a.words)?;
        let mut b = Block::new(a.kind);
        match a.kind {
            BlockKind::Table => {
                if !runs.is_empty() || a.rows.is_empty() {
                    return Err("a table has rows and no words of its own".into());
                }
                let mut cells = vec![];
                for row in &a.rows {
                    cells.push(row.iter().map(|c| take(c)).collect::<std::result::Result<Vec<_>, _>>()?);
                }
                let wide = cells.iter().map(Vec::len).max().unwrap_or(0);
                cells.iter_mut().for_each(|r| r.resize(wide, vec![]));
                b.cells = Some(cells);
            }
            BlockKind::Figure => {
                let Some(figure) = old.iter().find(|o| o.image.as_deref() == Some(&a.image)) else {
                    return Err(format!("there is no figure {:?}", a.image));
                };
                if !runs.is_empty() {
                    return Err("a figure has no words".into());
                }
                b = figure.clone();
            }
            _ if runs.is_empty() || a.rows.iter().flatten().any(|c| !c.trim().is_empty()) => {
                return Err("only a table has rows, and every other block has words".into());
            }
            _ => b.runs = runs,
        }
        if a.kind == BlockKind::Heading {
            b.level = Some(a.level.clamp(1, 4));
        }
        new.push(b);
    }
    if let Some(missing) = used.iter().position(|u| !u) {
        return Err(format!("word {} is missing, and {} in all", missing + 1, used.iter().filter(|u| !**u).count()));
    }
    let images = |list: &[Block]| {
        let mut v: Vec<String> = list.iter().filter_map(|b| b.image.clone()).collect();
        v.sort_unstable();
        v
    };
    if images(&new) != images(old) {
        return Err("every figure must be there once".into());
    }
    keep_looks(&mut new, old);
    Ok(new)
}

/// Bold, italics and links stay with their words, and code keeps its indents.
fn keep_looks(new: &mut [Block], old: &[Block]) {
    for b in new.iter_mut() {
        if let Some(o) = old.iter().find(|o| (o.kind, &o.runs, &o.cells, &o.image) == (b.kind, &b.runs, &b.cells, &b.image)) {
            let level = b.level.or(o.level);
            *b = Block { level, ..o.clone() };
            continue;
        }
        let runs: Vec<Run> = b.all_runs().copied().collect();
        b.marks = old
            .iter()
            .flat_map(|o| &o.marks)
            .filter(|m| {
                let (page, start, end) = m.run();
                runs.iter().any(|r| r.0 == page && r.1 < end && start < r.2)
            })
            .cloned()
            .collect();
        if b.kind == BlockKind::Code {
            let indent = |r: &Run| {
                old.iter().find_map(|o| {
                    let i = o.runs.iter().position(|q| q.0 == r.0 && q.1 <= r.1 && r.1 < q.2)?;
                    o.indents.as_ref()?.get(i).copied()
                })
            };
            b.indents = Some(b.runs.iter().map(|r| indent(r).unwrap_or(0)).collect());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(json: serde_json::Value) -> Vec<AnswerBlock> {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn mends_a_table_that_was_cut_by_a_page() {
        let pages = ["Scheme Many Few\nNone at all 24 7\nSome pa-".to_string(), "tients\n10 3\nAfter it.".to_string()];
        let table = Block {
            cells: Some(vec![vec![vec![(0, 0, 6)], vec![(0, 7, 11)], vec![(0, 12, 15)]], vec![vec![(0, 16, 27)], vec![(0, 28, 30)], vec![(0, 31, 32)]]]),
            ..Block::new(BlockKind::Table)
        };
        let p = |runs: &[Run]| Block { runs: runs.to_vec(), ..Block::new(BlockKind::P) };
        let old = vec![table, p(&[(0, 33, 41), (1, 0, 6)]), p(&[(1, 7, 11)]), p(&[(1, 12, 21)])];
        let words = words_of(&old, &pages);
        assert_eq!(words.len(), 15);
        let told = describe(&old, &words, &pages);
        assert!(told.contains("⟨9⟩Some ⟨10⟩pa-\n[page 2]\n⟨11⟩tients") && told.contains("  | 4-6 | 7-7 | 8-8 |"), "{told}");

        let good = answer(serde_json::json!([
            { "kind": "table", "level": 0, "words": "", "image": "", "rows": [["1", "2", "3"], ["4-6", "7", "8"], ["9-11", "12", "13"]] },
            { "kind": "p", "level": 0, "words": "14-15", "image": "", "rows": [] },
        ]));
        let new = build(&good, &old, &words).unwrap();
        assert_eq!(new[0].cells.as_ref().unwrap()[2][0], [(0, 33, 41), (1, 0, 6)]);
        let mut blocks = old.clone();
        assert!(cho_core::layout::replace(&mut blocks, &new, &pages));
        assert_eq!(blocks.len(), 2);

        let bad = |json| build(&answer(json), &old, &words).unwrap_err();
        assert!(bad(serde_json::json!([{ "kind": "p", "level": 0, "words": "1-13", "image": "", "rows": [] }])).contains("missing"));
        assert!(bad(serde_json::json!([{ "kind": "p", "level": 0, "words": "1-14,3", "image": "", "rows": [] }])).contains("twice"));
        assert!(bad(serde_json::json!([{ "kind": "p", "level": 0, "words": "1-99", "image": "", "rows": [] }])).contains("no words"));
    }
}
