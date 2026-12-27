//! Makes a book out of the printed pages of a PDF.
//!
//! The web view finds the blocks of the book: which stretches of which pages make a paragraph, a
//! heading or a table. This file turns them into sections of HTML with their text, and keeps a map
//! between places in the book and places on the pages. Blocks hold no text of their own, so no
//! mistake in them can change the author's words.

use crate::render::escape;
use crate::text::{len16, slice16, tidy, Pos, Words, BREAK, KEEP};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Page, start and end in the text of the page.
pub type Run = (usize, usize, usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BlockKind {
    P,
    Heading,
    Note,
    Item,
    Quote,
    Caption,
    Code,
    Table,
    Figure,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub kind: BlockKind,
    #[serde(default)]
    pub runs: Vec<Run>,
    #[serde(default)]
    pub marks: Vec<Mark>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<usize>,
    #[serde(default)]
    pub center: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indents: Option<Vec<usize>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cells: Option<Vec<Vec<Vec<Run>>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
    /// Drawn in lines and letters, so it can take the colours of the page.
    #[serde(default)]
    pub ink: bool,
}

/// How a stretch of a page looks: bold, italic, superscript, marked in the file, or a link.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Mark {
    Link(usize, usize, usize, String, String),
    Look(usize, usize, usize, String),
}

impl Mark {
    pub fn run(&self) -> Run {
        match self {
            Mark::Link(p, a, b, ..) | Mark::Look(p, a, b, _) => (*p, *a, *b),
        }
    }
}

impl Block {
    pub fn new(kind: BlockKind) -> Self {
        Block {
            kind, runs: vec![], marks: vec![], level: None, center: false, indents: None, cells: None,
            image: None, width: None, alt: None, ink: false,
        }
    }

    /// Every stretch of the block, in order.
    pub fn all_runs(&self) -> impl Iterator<Item = &Run> {
        self.runs.iter().chain(self.cells.iter().flatten().flatten().flatten())
    }

    fn start(&self) -> Option<(usize, usize)> {
        self.all_runs().next().map(|r| (r.0, r.1))
    }
}

/// `len` letters of a page from `at` on, which are in the book from `offset` on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    pub section: usize,
    pub offset: usize,
    pub page: usize,
    pub at: usize,
    pub len: usize,
}

#[derive(Debug, Default)]
pub struct Section {
    pub html: String,
    pub text: String,
    pub images: Vec<(usize, String)>,
}

#[derive(Debug, Default)]
pub struct Built {
    pub sections: Vec<Section>,
    pub toc: Vec<(usize, String, Pos)>,
    pub map: Vec<Piece>,
}

pub struct TocEntry {
    pub depth: usize,
    pub title: String,
    pub page: usize,
    pub offset: usize,
}

/// Longest text of one section, in UTF-16 units. The reader lays out a whole section at once.
const LONGEST: usize = 150_000;

pub fn build(pages: &[String], words: &Words, blocks: &[Block], toc: &[TocEntry], images: &str) -> Built {
    let starts: Vec<Option<(usize, usize)>> = blocks.iter().map(Block::start).collect();
    let title = |b: &Block| {
        let mut w = Writer::new(pages, words, images);
        w.runs(&b.runs, &[]);
        tidy(&w.out.text)
    };
    // The block where each entry of the contents begins.
    let mut entries: Vec<(usize, String, usize)> = toc
        .iter()
        .filter_map(|t| {
            let plain = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
            let wanted = plain(&t.title);
            let here = |i: &usize| starts[*i].is_some_and(|s| s.0 == t.page);
            let heading = (0..blocks.len())
                .filter(here)
                .find(|&i| blocks[i].kind == BlockKind::Heading && !wanted.is_empty() && plain(&title(&blocks[i])).contains(&wanted));
            let place = (t.page, t.offset);
            let holds = || blocks.iter().position(|b| b.all_runs().any(|r| r.0 == t.page && r.1 <= t.offset && t.offset < r.2));
            let after = || (0..blocks.len()).filter(|&i| starts[i].is_some_and(|s| s >= place)).min_by_key(|&i| starts[i]);
            Some((t.depth, t.title.clone(), heading.or_else(holds).or_else(after)?))
        })
        .collect();
    if entries.is_empty() {
        let headings: Vec<usize> = (0..blocks.len()).filter(|&i| blocks[i].kind == BlockKind::Heading).collect();
        let top = headings.iter().filter_map(|&i| blocks[i].level).min().unwrap_or(1);
        if (3..=600).contains(&headings.len()) {
            entries = headings.iter().map(|&i| (blocks[i].level.unwrap_or(top) - top, title(&blocks[i]), i)).filter(|e| !e.1.is_empty()).collect();
        }
    }
    entries.sort_by_key(|e| e.2);

    let sizes: Vec<usize> = blocks.iter().map(|b| b.all_runs().map(|r| r.2 - r.1 + 1).sum()).collect();
    let total: usize = sizes.iter().sum();
    let deepest = entries.iter().map(|e| e.0).max().unwrap_or(0);
    let cuts_at = |depth: usize| entries.iter().filter(|e| e.0 <= depth).map(|e| e.2).collect::<BTreeSet<usize>>();
    let depth = (0..=deepest).find(|&d| total / (cuts_at(d).len() + 1) < LONGEST / 2).unwrap_or(deepest);
    let mut cuts = cuts_at(depth);
    let mut size = 0;
    for (i, block) in blocks.iter().enumerate() {
        if cuts.contains(&i) {
            size = 0;
        } else if size > LONGEST || (size > LONGEST / 2 && block.kind == BlockKind::Heading) {
            cuts.insert(i);
            size = 0;
        }
        size += sizes[i];
    }
    cuts.remove(&0);

    let mut built = Built::default();
    let mut places = vec![Pos { section: 0, offset: 0 }; blocks.len()];
    let mut w = Writer::new(pages, words, images);
    for (i, block) in blocks.iter().enumerate() {
        if cuts.contains(&i) {
            built.sections.push(std::mem::take(&mut w.out));
            w.section += 1;
            w.len = 0;
        }
        places[i] = Pos { section: w.section, offset: w.len };
        w.block(block);
    }
    built.sections.push(w.out);
    built.map = w.map;
    built.toc = entries.into_iter().map(|(depth, title, i)| (depth, title, places[i])).collect();
    built
}

#[derive(Debug, Default, Clone, PartialEq)]
struct Look {
    bold: bool,
    italic: bool,
    raised: bool,
    marked: bool,
    link: Option<String>,
}

impl Look {
    fn shared(&self, o: &Look) -> Look {
        Look {
            bold: self.bold && o.bold,
            italic: self.italic && o.italic,
            raised: self.raised && o.raised,
            marked: self.marked && o.marked,
            link: self.link.clone().filter(|l| o.link.as_ref() == Some(l)),
        }
    }
}

struct Writer<'a> {
    pages: &'a [String],
    words: &'a Words,
    images: &'a str,
    section: usize,
    out: Section,
    /// Length of the section's text so far.
    len: usize,
    map: Vec<Piece>,
    /// A space that is written once a letter follows it.
    pending: Option<Option<(usize, usize)>>,
    look: Look,
    /// No letter of the block has been written yet.
    fresh: bool,
}

impl<'a> Writer<'a> {
    fn new(pages: &'a [String], words: &'a Words, images: &'a str) -> Self {
        Writer { pages, words, images, section: 0, out: Section::default(), len: 0, map: vec![], pending: None, look: Look::default(), fresh: true }
    }

    fn block(&mut self, b: &Block) {
        let class = if b.center { " class=\"center\"" } else { "" };
        let (open, close) = match b.kind {
            BlockKind::P => (format!("<p{class}>"), "</p>".to_string()),
            BlockKind::Heading => {
                let n = b.level.unwrap_or(2).clamp(1, 6);
                (format!("<h{n}{class}>"), format!("</h{n}>"))
            }
            BlockKind::Note => ("<p class=\"note\">".into(), "</p>".into()),
            BlockKind::Item => match b.level.unwrap_or(0) {
                0 => ("<p class=\"item\">".into(), "</p>".into()),
                n => (format!("<p class=\"item\" style=\"margin-left: {}em\">", 1.2 * n.min(6) as f32), "</p>".into()),
            },
            BlockKind::Caption => ("<p class=\"caption\">".into(), "</p>".into()),
            BlockKind::Quote => ("<blockquote>".into(), "</blockquote>".into()),
            BlockKind::Code => return self.code(b),
            BlockKind::Table => return self.table(b),
            BlockKind::Figure => return self.figure(b),
        };
        self.out.html.push_str(&open);
        self.runs(&b.runs, &b.marks);
        self.out.html.push_str(&close);
        self.plain("\n");
    }

    fn figure(&mut self, b: &Block) {
        let Some(image) = &b.image else { return };
        let mut alt = String::new();
        let words = b.alt.as_deref().unwrap_or_default();
        escape(words, true, &mut alt);
        if !words.is_empty() {
            self.out.images.push((self.len, words.to_string()));
        }
        let mut src = String::new();
        escape(&format!("{}/{image}", self.images), true, &mut src);
        let width = b.width.map(|w| format!(" width=\"{w}\"")).unwrap_or_default();
        let class = if b.ink { " class=\"ink\"" } else { "" };
        self.out.html.push_str(&format!("<figure><img{class} src=\"{src}\" alt=\"{alt}\"{width}></figure>"));
        self.plain("\n");
    }

    fn table(&mut self, b: &Block) {
        self.out.html.push_str("<table>");
        for row in b.cells.iter().flatten() {
            self.out.html.push_str("<tr>");
            for cell in row {
                self.out.html.push_str("<td>");
                self.runs(cell, &b.marks);
                self.out.html.push_str("</td>");
                self.plain("\t");
            }
            self.out.html.push_str("</tr>");
            self.plain("\n");
        }
        self.out.html.push_str("</table>");
        self.plain("\n");
    }

    /// Code keeps its lines and spaces.
    fn code(&mut self, b: &Block) {
        // The parser swallows one newline right after <pre>.
        self.out.html.push_str("<pre>\n");
        for (i, &(page, start, end)) in b.runs.iter().enumerate() {
            if i > 0 {
                self.plain("\n");
            }
            let indent = b.indents.as_ref().and_then(|v| v.get(i)).copied().unwrap_or(0);
            self.plain(&" ".repeat(indent.min(80)));
            let mut at = start;
            for c in self.slice(page, start, end).chars() {
                let shown = match c {
                    BREAK | KEEP => '-',
                    c if c.is_whitespace() => ' ',
                    c => c,
                };
                self.letter(shown, Some((page, at)));
                at += c.len_utf16();
            }
        }
        self.out.html.push_str("</pre>");
        self.plain("\n");
    }

    fn slice(&self, page: usize, start: usize, end: usize) -> String {
        self.pages.get(page).map(|t| slice16(t, start, end).to_string()).unwrap_or_default()
    }

    /// Writes stretches of pages as running text. Each one may be a printed line.
    fn runs(&mut self, runs: &[Run], marks: &[Mark]) {
        self.fresh = true;
        self.pending = None;
        for (i, &(page, start, end)) in runs.iter().enumerate() {
            let text = self.slice(page, start, end);
            let next = runs.get(i + 1).map(|r| self.slice(r.0, r.1, r.2)).filter(|n| !n.trim().is_empty());
            let near: Vec<&Mark> = marks.iter().filter(|m| m.run().0 == page && m.run().1 < end && m.run().2 > start).collect();
            let body = text.trim_end();
            let last = body.char_indices().next_back();
            // Whether the last hyphen stays, and whether the next line follows without a space.
            let (keep, joined) = match (last, &next) {
                (Some((_, BREAK)), Some(_)) => (false, true),
                (Some((_, KEEP)), Some(_)) => (true, true),
                (Some((byte, '-' | '\u{2010}')), Some(next)) => {
                    let before: String = body[..byte].chars().rev().take_while(|c| c.is_alphabetic()).collect::<Vec<_>>().into_iter().rev().collect();
                    let after: String = next.trim_start().chars().take_while(|c| c.is_alphabetic()).collect();
                    if body[..byte].ends_with(|c: char| c.is_ascii_digit()) && next.trim_start().starts_with(|c: char| c.is_ascii_digit()) {
                        (true, true)
                    } else if !before.is_empty() && after.starts_with(char::is_lowercase) {
                        (self.words.keep_hyphen(&before, &after), true)
                    } else {
                        (true, false)
                    }
                }
                _ => (true, false),
            };
            let mut at = start;
            for (byte, c) in text.char_indices() {
                let origin = Some((page, at));
                at += c.len_utf16();
                if last.is_some_and(|l| l.0 == byte) && !keep {
                    continue;
                }
                let c = match c {
                    BREAK => continue,
                    KEEP => '-',
                    // Letters the font has no meaning for.
                    c if c.is_control() && !c.is_whitespace() => continue,
                    c => c,
                };
                if c.is_whitespace() {
                    if !self.fresh && self.pending.is_none() {
                        self.pending = Some(origin);
                    }
                    continue;
                }
                let look = look_at(&near, at - c.len_utf16());
                if self.pending.is_some() {
                    // A space between two looks has only what both share.
                    self.set_look(self.look.shared(&look));
                    self.space();
                }
                self.set_look(look);
                self.letter(c, origin);
                self.fresh = false;
            }
            if joined {
                self.pending = None;
            } else if let (Some(next), false) = (&next, self.fresh) {
                let wide = |c: Option<char>| c.is_some_and(|c| ('\u{3040}'..='\u{9FFF}').contains(&c));
                // Something was left out in the middle of a line, or the script has no spaces.
                let inline = runs[i + 1].0 == page && runs[i + 1].1 >= end && !self.slice(page, end, runs[i + 1].1).contains(char::is_whitespace);
                if self.pending.is_none() && !inline && !(wide(body.chars().last()) && wide(next.trim_start().chars().next())) {
                    self.pending = Some(None);
                }
            }
        }
        self.pending = None;
        self.set_look(Look::default());
    }

    fn space(&mut self) {
        if let Some(origin) = self.pending.take() {
            self.letter(' ', origin);
        }
    }

    fn letter(&mut self, c: char, origin: Option<(usize, usize)>) {
        if let Some((page, at)) = origin {
            let offset = self.len;
            let len = c.len_utf16();
            match self.map.last_mut() {
                Some(p) if p.section == self.section && p.page == page && p.at + p.len == at && p.offset + p.len == offset => p.len += len,
                _ => self.map.push(Piece { section: self.section, offset, page, at, len }),
            }
        }
        self.len += c.len_utf16();
        self.out.text.push(c);
        escape(c.encode_utf8(&mut [0; 4]), false, &mut self.out.html);
    }

    /// Text that is not on any page, such as a line break after a paragraph.
    fn plain(&mut self, s: &str) {
        self.len += len16(s);
        self.out.text.push_str(s);
        self.out.html.push_str(s);
    }

    fn set_look(&mut self, look: Look) {
        if look == self.look {
            return;
        }
        let tags = |l: &Look| [(l.bold, "b"), (l.italic, "i"), (l.raised, "sup"), (l.marked, "u")];
        for (_, tag) in tags(&self.look).iter().rev().filter(|t| t.0) {
            self.out.html.push_str(&format!("</{tag}>"));
        }
        if self.look.link.is_some() {
            self.out.html.push_str("</a>");
        }
        if let Some(href) = &look.link {
            self.out.html.push_str("<a href=\"#\" data-href=\"");
            escape(href, true, &mut self.out.html);
            self.out.html.push_str("\">");
        }
        for (_, tag) in tags(&look).iter().filter(|t| t.0) {
            self.out.html.push_str(&format!("<{tag}>"));
        }
        self.look = look;
    }
}

fn look_at(marks: &[&Mark], at: usize) -> Look {
    let mut look = Look::default();
    for m in marks {
        let (_, start, end) = m.run();
        if at < start || at >= end {
            continue;
        }
        match m {
            Mark::Link(.., href) => look.link = Some(href.clone()),
            Mark::Look(.., kind) => match kind.as_str() {
                "b" => look.bold = true,
                "i" => look.italic = true,
                "s" => look.raised = true,
                "m" => look.marked = true,
                _ => {}
            },
        }
    }
    look
}

/// Puts repaired blocks in the place of those with the same words and pictures. False if there
/// is no such stretch, as when the quick reading has changed since the repair.
pub fn replace(blocks: &mut Vec<Block>, new: &[Block], pages: &[String]) -> bool {
    let covers = |list: &[Block]| {
        let mut letters: Vec<(usize, usize)> = vec![];
        for &(page, start, end) in list.iter().flat_map(Block::all_runs) {
            let mut at = start;
            for c in pages.get(page).map_or("", |t| slice16(t, start, end)).chars() {
                if !c.is_whitespace() {
                    letters.push((page, at));
                }
                at += c.len_utf16();
            }
        }
        letters.sort_unstable();
        let mut images: Vec<String> = list.iter().filter_map(|b| b.image.clone()).collect();
        images.sort_unstable();
        (letters, images)
    };
    let wanted = covers(new);
    let touches = |b: &Block| {
        let (letters, images) = covers(std::slice::from_ref(b));
        letters.first().is_some_and(|l| wanted.0.binary_search(l).is_ok()) || images.iter().any(|i| wanted.1.contains(i))
    };
    let Some(first) = blocks.iter().position(touches) else { return false };
    let last = blocks.iter().rposition(touches).unwrap_or(first);
    if covers(&blocks[first..=last]) != wanted {
        return false;
    }
    blocks.splice(first..=last, new.iter().cloned());
    true
}

/// Finds places in the book on the pages it was printed on, and the other way round.
#[derive(Debug, Default)]
pub struct Places {
    by_page: Vec<Piece>,
    by_book: Vec<Piece>,
}

impl Places {
    pub fn new(map: Vec<Piece>) -> Self {
        let (mut by_page, mut by_book) = (map.clone(), map);
        by_page.sort_by_key(|p| (p.page, p.at));
        by_book.sort_by_key(|p| (p.section, p.offset));
        Places { by_page, by_book }
    }

    /// For a PDF whose sections are its pages.
    pub fn same(pages: &[String]) -> Self {
        let piece = |(i, text): (usize, &String)| Piece { section: i, offset: 0, page: i, at: 0, len: len16(text) };
        Places::new(pages.iter().enumerate().map(piece).collect())
    }

    pub fn on_page(&self, page: usize) -> &[Piece] {
        let from = self.by_page.partition_point(|p| p.page < page);
        let to = self.by_page.partition_point(|p| p.page <= page);
        &self.by_page[from..to]
    }

    /// The place in the book of a letter on a page, or of the next one that is in the book.
    pub fn to_book(&self, page: usize, at: usize) -> Option<Pos> {
        let i = self.by_page.partition_point(|p| (p.page, p.at + p.len) <= (page, at));
        let next = self.by_page.get(i).map(|p| Pos { section: p.section, offset: p.offset + if p.page == page { at.saturating_sub(p.at) } else { 0 } });
        next.or_else(|| self.by_page.last().map(|p| Pos { section: p.section, offset: p.offset + p.len }))
    }

    pub fn to_page(&self, pos: Pos) -> Option<(usize, usize)> {
        let i = self.by_book.partition_point(|p| (p.section, p.offset + p.len) <= (pos.section, pos.offset));
        let next = self.by_book.get(i).map(|p| (p.page, p.at + if p.section == pos.section { pos.offset.saturating_sub(p.offset) } else { 0 }));
        next.or_else(|| self.by_book.last().map(|p| (p.page, p.at + p.len)))
    }

    /// The stretches of pages under a stretch of the book.
    fn pages_of(&self, section: usize, start: usize, end: usize) -> Vec<Run> {
        let from = self.by_book.partition_point(|p| (p.section, p.offset + p.len) <= (section, start));
        self.by_book[from..]
            .iter()
            .take_while(|p| p.section == section && p.offset < end)
            .map(|p| (p.page, p.at + start.saturating_sub(p.offset), p.at + p.len.min(end - p.offset)))
            .collect()
    }

    /// Where a stretch of the book is after the book was put together anew. It can come apart.
    pub fn moved(&self, new: &Places, (section, start, end): (usize, usize, usize)) -> Vec<(usize, usize, usize)> {
        let mut out: Vec<(usize, usize, usize)> = vec![];
        for (page, a, b) in self.pages_of(section, start, end) {
            for p in new.on_page(page).iter().filter(|p| p.at < b && p.at + p.len > a) {
                let from = p.offset + a.saturating_sub(p.at);
                out.push((p.section, from, p.offset + p.len.min(b - p.at)));
            }
        }
        out.sort_unstable();
        let mut joined: Vec<(usize, usize, usize)> = vec![];
        for r in out {
            match joined.last_mut() {
                Some(last) if last.0 == r.0 && r.1 <= last.2 + 2 => last.2 = last.2.max(r.2),
                _ => joined.push(r),
            }
        }
        joined
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::mark_line_hyphens;

    fn block(kind: BlockKind, runs: &[Run]) -> Block {
        Block { runs: runs.to_vec(), ..Block::new(kind) }
    }

    #[test]
    fn joins_paragraphs_over_pages_and_keeps_places() {
        let mut pages: Vec<String> = ["12\nTitle\nSome long para-\ngraph (42:) goes well-", "13\nknown ways <on>.  Well-known.\n* Note."].map(String::from).into();
        let words = mark_line_hyphens(&mut pages);
        let mut p = block(BlockKind::P, &[(0, 9, 24), (0, 25, 31), (0, 36, 47), (1, 3, 32)]);
        p.marks = vec![Mark::Look(1, 9, 13, "i".into())];
        let blocks = [block(BlockKind::Heading, &[(0, 3, 8)]), p, block(BlockKind::Note, &[(1, 33, 40)])];
        let toc = [TocEntry { depth: 0, title: "Title".into(), page: 0, offset: 3 }];
        let built = build(&pages, &words, &blocks, &toc, "book:");
        let text = &built.sections[0].text;
        assert_eq!(text, "Title\nSome long paragraph goes well-known ways <on>. Well-known.\n* Note.\n");
        assert_eq!(built.sections[0].html, "<h2>Title</h2>\n<p>Some long paragraph goes well-known <i>ways</i> &lt;on&gt;. Well-known.</p>\n<p class=\"note\">* Note.</p>\n");
        assert_eq!(built.toc[0].2, Pos { section: 0, offset: 0 });

        let places = Places::new(built.map);
        let from = text.find("known").unwrap();
        assert_eq!(places.to_page(Pos { section: 0, offset: from }), Some((1, 3)));
        assert_eq!(places.to_book(1, 3), Some(Pos { section: 0, offset: from }));
        assert_eq!(places.to_book(1, 0), Some(Pos { section: 0, offset: from }));
        // Page 0 as it was stored before, and back again.
        let old = Places::same(&pages);
        let moved = old.moved(&places, (0, 14, 30));
        assert_eq!(moved.len(), 1);
        assert_eq!(slice16(text, moved[0].1, moved[0].2), "long paragraph"[..].trim_end());
    }
}
