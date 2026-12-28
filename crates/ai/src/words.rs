//! The vocabulary: single words and short phrases the reader has translated, each with the
//! sentence it came from. Whole sentences do not belong in it.

use crate::dictionary::{self, Meaning};
use crate::provider::{lock, Result};
use crate::store::{Quote, Word};
use crate::Assistant;
use cho_core::store::{chapter_at, hash, Book, Chapter};
use cho_core::text::{self, len16, slice16, tidy};
use cho_core::Pos;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A longer selection is a passage, not something to learn by heart.
const LONGEST_PHRASE: usize = 6;
/// The same for languages that do not put spaces between words, in letters.
const LONGEST_UNSPACED: usize = 10;
/// What is kept of an endless sentence on each side of the word.
const LONGEST_SIDE: usize = 300;

/// What the dictionaries of the Mac say about a selected word or phrase.
#[derive(Debug, Serialize)]
pub struct Defined {
    /// Without the marks around it.
    pub word: String,
    #[serde(flatten)]
    pub meaning: Meaning,
}

/// A word as the reader sees it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub book: String,
    pub book_title: String,
    pub book_language: Option<String>,
    pub author: String,
    pub chapter: Option<String>,
    pub section: usize,
    pub start: usize,
    pub end: usize,
    pub word: String,
    pub translation: String,
    pub note: String,
    /// Its sentence without it: `before`, the word, `after`.
    pub before: String,
    pub after: String,
    /// The day it was translated, as 2026-12-31.
    pub day: String,
}

impl Entry {
    fn sentence(&self) -> String {
        match self.before.is_empty() && self.after.is_empty() {
            true => String::new(),
            false => format!("{}{}{}", self.before, self.word, self.after),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Csv,
    Anki,
}

impl Assistant {
    /// Puts the words that were translated before there was a vocabulary into it, once.
    pub(crate) fn ready_words(&self) -> Result<()> {
        let mut ready = lock(&self.words_ready);
        if !*ready && !self.store.has_words()? {
            let mut words = vec![];
            for (book, language, quote, answer, created_at) in self.store.old_translations()? {
                if let Some(word) = self.old_word(&book, &language, &quote) {
                    words.push(Word { answer, created_at, ..word });
                }
            }
            self.store.start_words(&words)?;
        }
        *ready = true;
        Ok(())
    }

    /// Answers used to be kept without following changes in the text, so the place can be wrong.
    fn old_word(&self, book: &str, language: &str, quote: &Quote) -> Option<Word> {
        let there = |q: &Quote| {
            let text = self.core.section_text(book, q.section).ok()?;
            (tidy(slice16(&text, q.start, q.end)) == tidy(&q.text)).then_some(())
        };
        if there(quote).is_none() {
            let count = self.core.sections(book).map_or(0, |s| s.len());
            let mut found = vec![];
            for section in 0..count {
                let text = self.core.section_text(book, section).ok()?;
                let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
                let alone = |&(at, s): &(usize, &str)| !letter(text[..at].chars().next_back()) && !letter(text[at + s.len()..].chars().next());
                found.extend(text.match_indices(&quote.text).filter(alone).map(|(at, s)| {
                    let start = len16(&text[..at]);
                    Quote { section, start, end: start + len16(s), text: quote.text.clone() }
                }));
            }
            // Among several, any one could be wrong, and so would its sentence.
            if let [only] = &found[..] {
                return self.find_word(book, language, only).ok()?;
            }
            let (from, to) = clean(&quote.text);
            let word = tidy(&quote.text[from..to]);
            return is_phrase(&word).then(|| entry(book, language, quote, word, String::new(), String::new()));
        }
        self.find_word(book, language, quote).ok()?
    }

    /// The vocabulary entry for a passage, without its answer. None if it is no word or phrase.
    pub(crate) fn word_at(&self, book: &str, language: &str, quote: &Quote) -> Result<Option<Word>> {
        self.ready_words()?;
        self.find_word(book, language, quote)
    }

    /// None if the selection is no word or phrase.
    pub(crate) fn define(&self, book: &str, mut quote: Quote) -> Result<Option<Defined>> {
        quote.text = tidy(slice16(&self.core.section_text(book, quote.section)?, quote.start, quote.end));
        let Some(Word { word, .. }) = self.find_word(book, "", &quote)? else { return Ok(None) };
        let meaning = dictionary::define(&word, self.core.book(book)?.language.as_deref());
        Ok(Some(Defined { word, meaning }))
    }

    fn find_word(&self, book: &str, language: &str, quote: &Quote) -> Result<Option<Word>> {
        if !is_phrase(&tidy(&quote.text)) {
            return Ok(None);
        }
        let text = self.core.section_text(book, quote.section)?;
        let part = slice16(&text, quote.start, quote.end);
        let (from, to) = clean(part);
        let (start, end) = (quote.start + len16(&part[..from]), quote.start + len16(&part[..to]));
        let word = tidy(slice16(&text, start, end));
        if !is_phrase(&word) {
            return Ok(None);
        }
        let block = self.core.block_around(book, quote.section, start)?;
        let (a, b) = text::sentences(&text, (start, end), block);
        let (a, b) = (a.min(start), b.max(end));
        let (before, after) = (slice16(&text, a, start), slice16(&text, end, b));
        // A single word is worth learning even when it stands alone, as in a heading.
        let alone = !(before.contains(char::is_alphanumeric) || after.contains(char::is_alphanumeric));
        let whole = alone || text::sentences(&text, (start, start + 1), block).1 < end;
        if whole && (word.contains(' ') || is_unspaced(&word)) {
            return Ok(None);
        }
        let place = Quote { section: quote.section, start, end, text: String::new() };
        Ok(Some(entry(book, language, &place, word, side(before, false), side(after, true))))
    }

    /// The vocabulary, of one book or of all that are in the library. The newest first.
    pub(crate) fn words(&self, book: Option<&str>, query: &str) -> Result<Vec<Entry>> {
        self.ready_words()?;
        let wanted: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let mut books: HashMap<String, Option<(Book, Vec<Chapter>)>> = HashMap::new();
        let mut out = vec![];
        for (w, day) in self.store.words()? {
            if book.is_some_and(|b| b != w.book) {
                continue;
            }
            // A removed book takes its words along, and brings them back.
            let known = books.entry(w.book.clone()).or_insert_with(|| {
                Some((self.core.book(&w.book).ok()?, self.core.chapters(&w.book).unwrap_or_default()))
            });
            let Some((info, chapters)) = known else { continue };
            let (translation, note) = split(&w.answer);
            let chapter = chapter_at(chapters, Pos { section: w.section, offset: w.start }).map(|c| c.title.clone());
            let entry = Entry {
                id: w.id, book: w.book, book_title: info.title.clone(), book_language: info.language.clone(), author: info.author.clone(), chapter,
                section: w.section, start: w.start, end: w.end,
                word: w.word, translation, note, before: w.before, after: w.after, day,
            };
            let hay = format!("{} {} {} {} {}", entry.word, entry.translation, entry.note, entry.sentence(), entry.book_title).to_lowercase();
            if wanted.iter().all(|q| hay.contains(q)) {
                out.push(entry);
            }
        }
        Ok(out)
    }

    pub(crate) fn export_words(&self, book: Option<&str>, format: Format) -> Result<String> {
        let words = self.words(book, "")?;
        Ok(match format {
            Format::Csv => csv(&words),
            Format::Anki => anki(&words),
        })
    }
}

fn entry(book: &str, language: &str, at: &Quote, word: String, before: String, after: String) -> Word {
    let mut id = hash([book, language, &word, &before, &after].join("\0").as_bytes());
    id.truncate(16);
    Word {
        id, book: book.into(), language: language.into(), word, before, after,
        section: at.section, start: at.start, end: at.end, answer: String::new(), created_at: 0,
    }
}

fn is_unspaced(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '\u{e00}'..='\u{eff}' | '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}'))
}

fn is_phrase(s: &str) -> bool {
    let words = s.split_whitespace().filter(|w| w.contains(char::is_alphanumeric)).count();
    s.contains(char::is_alphabetic) && words <= LONGEST_PHRASE && (!is_unspaced(s) || s.chars().count() <= LONGEST_UNSPACED)
}

/// The bytes of a selection without the quotation marks and commas around it.
fn clean(s: &str) -> (usize, usize) {
    let edge = |c: char| c.is_whitespace() || ",;:!?…·—–\"“”„«»‘()[]{}<>。，、！？「」".contains(c);
    let start = s.len() - s.trim_start_matches(edge).len();
    let mut end = start + s[start..].trim_end_matches(edge).len();
    // The full stop belongs to "e.g." but not to the last word of a sentence.
    let word = &s[start..end];
    if word.ends_with('.') && word.matches('.').count() == 1 {
        end = start + word.trim_end_matches('.').len();
    }
    (start, end)
}

/// One side of the sentence as people read it, with the space that touches the word.
fn side(s: &str, after: bool) -> String {
    let mut out = tidy(s);
    if after && s.starts_with(char::is_whitespace) && !out.is_empty() {
        out.insert(0, ' ');
    }
    if !after && s.ends_with(char::is_whitespace) && !out.is_empty() {
        out.push(' ');
    }
    let letters: Vec<char> = out.chars().collect();
    if letters.len() <= LONGEST_SIDE {
        return out;
    }
    if after {
        let cut: String = letters[..LONGEST_SIDE].iter().collect();
        return format!("{}…", cut.rsplit_once(' ').map_or(cut.as_str(), |c| c.0));
    }
    let cut: String = letters[letters.len() - LONGEST_SIDE..].iter().collect();
    format!("…{}", cut.split_once(' ').map_or(cut.as_str(), |c| c.1))
}

/// Takes an answer apart into the translation and the note. The prompt asks for them on lines of
/// their own. Older answers often have both in one line.
fn split(answer: &str) -> (String, String) {
    let answer = answer.trim();
    let bold = answer.strip_prefix("**").and_then(|r| r.split_once("**"));
    let dash = || [" — ", " – ", ". "].iter().filter_map(|s| answer.split_once(s)).min_by_key(|p| p.0.len()).filter(|p| p.0.chars().count() <= 60);
    let (translation, note) = answer.split_once('\n').or(bold).or_else(dash).unwrap_or((answer, ""));
    let translation = plain(translation);
    let mut translation = translation.trim_end_matches(['.', ':', ',', ' ']);
    for (open, close) in [('«', '»'), ('“', '”'), ('"', '"')] {
        if let Some(inner) = translation.strip_prefix(open).and_then(|t| t.strip_suffix(close)).filter(|t| !t.contains([open, close])) {
            translation = inner;
        }
    }
    let note = plain(note);
    (translation.to_string(), note.trim_start_matches(['—', '–', '-', ':', '.', ',', ' ']).to_string())
}

/// Text without the asterisks and backticks of Markdown.
fn plain(s: &str) -> String {
    tidy(&s.replace("**", "").replace(['*', '`'], ""))
}

fn quoted(s: &str) -> String {
    match s.contains(['"', ',', '\t', '\n', '\r']) {
        true => format!("\"{}\"", s.replace('"', "\"\"")),
        false => s.to_string(),
    }
}

/// A table for Excel, Numbers and the like. Without the mark at the start Excel garbles Cyrillic.
fn csv(words: &[Entry]) -> String {
    let mut out = "\u{feff}Word,Translation,Note,Sentence,Book,Author,Chapter,Added\r\n".to_string();
    for w in words {
        let row = [&w.word, &w.translation, &w.note, &w.sentence(), &w.book_title, &w.author, w.chapter.as_ref().unwrap_or(&String::new()), &w.day]
            // A cell that begins like a formula would run as one, and a book must not get that far.
            .map(|s| quoted(&if s.starts_with(['=', '+', '-', '@']) { format!("'{s}") } else { s.clone() }));
        out.push_str(&(row.join(",") + "\r\n"));
    }
    out
}

/// Notes for Anki's own import. The word and its sentence are asked, the rest is the answer.
/// Anki knows each note by its first column, so importing a newer file adds only what is new.
fn anki(words: &[Entry]) -> String {
    fn html(s: &str) -> String {
        let mut out = String::new();
        cho_core::render::escape(s, false, &mut out);
        out
    }
    let mut out = "#separator:Tab\n#html:true\n#notetype:Basic\n#guid column:1\n#deck column:4\n#tags column:5\n".to_string();
    for w in words {
        let mut front = format!("<b>{}</b>", html(&w.word));
        if !w.sentence().is_empty() {
            front += &format!("<br><br>{}<b>{}</b>{}", html(&w.before), html(&w.word), html(&w.after));
        }
        let mut back = html(&w.translation);
        if !w.note.is_empty() {
            back += &format!("<br><br>{}", html(&w.note));
        }
        back += &format!("<br><br><small>{}</small>", html(&w.book_title));
        let tag = w.book_title.split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("_");
        let row = [format!("cho-{}", w.id), front, back, "cho".into(), format!("cho::{tag}")].map(|s| quoted(&s));
        out.push_str(&(row.join("\t") + "\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word() -> Entry {
        Entry {
            id: "1f".into(), book: "b".into(), book_title: "Mind, Body & \"Soul\"".into(), book_language: None, author: "A. Writer".into(), chapter: None,
            section: 0, start: 0, end: 0, word: "bank".into(), translation: "берег".into(), note: "О реке, а не о деньгах.".into(),
            before: "-We sat on the <left> ".into(), after: ", and \"ate\".".into(), day: "2026-12-31".into(),
        }
    }

    #[test]
    fn takes_answers_apart() {
        let two = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(split("берег\n\nЗдесь о *реке*."), two("берег", "Здесь о реке."));
        assert_eq!(split("**берег** — здесь о реке."), two("берег", "здесь о реке."));
        assert_eq!(split("«Берег». Здесь о реке, а не о банке."), two("Берег", "Здесь о реке, а не о банке."));
        assert_eq!(split("берег — край реки."), two("берег", "край реки."));
        assert_eq!(split("какой-нибудь"), two("какой-нибудь", ""));
    }

    #[test]
    fn leaves_the_marks_around_a_word_out() {
        let cleaned = |s: &str| { let (a, b) = clean(s); s[a..b].to_string() };
        assert_eq!(cleaned("“bank,” "), "bank");
        assert_eq!(cleaned("end."), "end");
        assert_eq!(cleaned("e.g."), "e.g.");
        assert_eq!(cleaned("don’t"), "don’t");
        assert_eq!(cleaned("—"), "");
    }

    #[test]
    fn writes_a_table() {
        let line = "bank,берег,\"О реке, а не о деньгах.\",\"'-We sat on the <left> bank, and \"\"ate\"\".\",\"Mind, Body & \"\"Soul\"\"\",A. Writer,,2026-12-31\r\n";
        assert_eq!(csv(&[word()]).split_once("\r\n").unwrap().1, line);
        assert!(csv(&[]).starts_with('\u{feff}'));
    }

    #[test]
    fn writes_notes_for_anki() {
        let file = anki(&[word(), Entry { before: String::new(), after: String::new(), note: String::new(), ..word() }]);
        let lines: Vec<&str> = file.lines().filter(|l| !l.starts_with('#')).collect();
        let front = "\"<b>bank</b><br><br>-We sat on the &lt;left&gt; <b>bank</b>, and \"\"ate\"\".\"";
        let book = "<br><br><small>Mind, Body &amp; \"\"Soul\"\"</small>\"";
        assert_eq!(lines[0], format!("cho-1f\t{front}\t\"берег<br><br>О реке, а не о деньгах.{book}\tcho\tcho::Mind_Body_Soul"));
        assert!(lines[1].starts_with("cho-1f\t<b>bank</b>\t\"берег<br><br><small>"));
    }
}
