//! What cho remembers about the reader, for as long as the reader wants it to. Off by default.
//!
//! When the reader goes on to another chapter, their new notes, questions and answers are looked at
//! once, and a few short sentences are kept: some about the reader, some about this book. The chat
//! and the panda's comments get them, also in other books.

use crate::claude::Stop;
use crate::prompts::{self, esc};
use crate::provider::{lock, AiError, Result};
use crate::reading::Page;
use crate::store::{Change, Memory};
use crate::Assistant;
use cho_core::store::hash;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How many memories there may be about the reader, and about one book.
const MOST_ABOUT_READER: usize = 20;
const MOST_ABOUT_BOOK: usize = 12;
/// Characters of a single memory. Longer ones are not what was asked for.
const LONGEST: usize = 400;
/// Characters of one note or message that are looked at.
const LONGEST_LINE: usize = 1200;
/// Characters looked at in one go. Of more than this, the newest count.
const MOST_NEW: usize = 40_000;
/// Characters of memories from other books that a conversation gets.
const MOST_FROM_OTHERS: usize = 12_000;
/// After a failure cho tries again only after this long.
const RETRY: Duration = Duration::from_secs(600);

/// Something the reader did in a book. `own` lines are the reader's words, others only explain them.
struct Line {
    text: String,
    mark: String,
    own: bool,
}

#[derive(Deserialize)]
struct Answer {
    changes: Vec<Proposed>,
}

#[derive(Deserialize)]
struct Proposed {
    op: String,
    about: String,
    id: i64,
    text: String,
}

fn short(text: &str) -> String {
    let text = text.trim();
    match text.char_indices().nth(LONGEST_LINE) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_string(),
    }
}

/// Keeps the changes that make sense: known memories, short texts, and no more than there is room for.
/// What the reader wrote themselves is theirs, so cho leaves it alone.
fn sound(proposed: Vec<Proposed>, reader: &[Memory], book: &[Memory]) -> Vec<Change> {
    let mut room = [MOST_ABOUT_READER.saturating_sub(reader.len()), MOST_ABOUT_BOOK.saturating_sub(book.len())];
    let mut touched = HashSet::new();
    let mut out = vec![];
    // Removing first makes room for what is added.
    let (gone, rest): (Vec<_>, Vec<_>) = proposed.into_iter().partition(|c| c.op == "remove");
    for c in gone.into_iter().chain(rest) {
        let text = c.text.trim().to_string();
        let fits = !text.is_empty() && text.chars().count() <= LONGEST;
        let side = usize::from(reader.iter().all(|m| m.id != c.id));
        let known = [reader, book][side].iter().any(|m| m.id == c.id && !m.own);
        match c.op.as_str() {
            "remove" if known && touched.insert(c.id) => {
                room[side] += 1;
                out.push(Change::Remove(c.id));
            }
            "replace" if known && fits && touched.insert(c.id) => out.push(Change::Replace(c.id, text)),
            "add" if fits && reader.iter().chain(book).all(|m| m.text != text) && !out.iter().any(|c| matches!(c, Change::Add { text: t, .. } if *t == text)) => {
                let side = usize::from(c.about != "reader");
                if room[side] > 0 {
                    room[side] -= 1;
                    out.push(Change::Add { about_book: side == 1, text });
                }
            }
            _ => {}
        }
    }
    out
}

impl Assistant {
    /// Called as the reader turns pages. Looks at what is new once they are in another chapter.
    pub(crate) fn follow_memory(self: &Arc<Self>, book: &str, page: Page) -> Result<()> {
        if !self.settings()?.memory {
            return Ok(());
        }
        let parts = self.parts(book)?;
        let Some(part) = parts.iter().rfind(|p| p.start <= page.last()) else { return Ok(()) };
        if self.store.memory_chapter(book)?.as_ref() != Some(&part.text_hash) {
            self.remember_soon(vec![(book.to_string(), Some(part.text_hash.clone()))]);
        }
        Ok(())
    }

    /// Called when a book is opened. The last chapter of another book may still wait to be looked at.
    pub(crate) fn finish_memories(self: &Arc<Self>, opened: &str) -> Result<()> {
        if self.settings()?.memory {
            let others = self.store.memory_books()?.into_iter().filter(|b| b != opened).map(|b| (b, None)).collect();
            self.remember_soon(others);
        }
        Ok(())
    }

    /// Looks at books in the background, one after the other. While it does, further calls are
    /// ignored: the next page brings another one.
    fn remember_soon(self: &Arc<Self>, books: Vec<(String, Option<String>)>) {
        let late = |book: &str| lock(&self.failed).get(&format!("memory:{book}")).is_some_and(|(_, at)| at.elapsed() < RETRY);
        let books: Vec<_> = books.into_iter().filter(|(book, _)| !late(book)).collect();
        if books.is_empty() || self.remembering.swap(true, Ordering::SeqCst) {
            return;
        }
        let this = self.clone();
        std::thread::spawn(move || {
            for (book, chapter) in books {
                // A panic must not stop cho from remembering for ever.
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| this.learn(&book, chapter.as_deref())))
                    .unwrap_or_else(|_| Err(AiError::other("Remembering broke off")));
                if let Err(e) = result {
                    eprintln!("cho could not update its memories: {e:?}");
                    lock(&this.failed).insert(format!("memory:{book}"), (e, Instant::now()));
                }
            }
            this.remembering.store(false, Ordering::SeqCst);
        });
    }

    /// Everything the reader did in a book, without answers from further ahead.
    fn lines(&self, book: &str) -> Result<Vec<Line>> {
        let mut lines = vec![];
        let mut add = |own: bool, text: String| lines.push(Line { mark: hash(text.as_bytes())[..16].to_string(), text, own });
        for h in self.core.highlights(Some(book), "")? {
            let note = if h.note.trim().is_empty() { String::new() } else { format!(" | the reader's note: {}", esc(&short(&h.note))) };
            let text = if h.text.is_empty() { "(a note on the page, about no single passage)".into() } else { format!("saved passage: {}", esc(&short(&h.text))) };
            add(true, format!("[{}] {text}{note}", esc(h.chapter.as_deref().unwrap_or(""))));
        }
        for text in self.store.changed_points(book)? {
            add(true, format!("the reader's own version of a main point: {}", esc(&short(&text))));
        }
        for (question, answer, verdict) in self.store.quiz_answers(book)? {
            add(true, format!("quiz question: {} | the reader's answer ({verdict}): {}", esc(&short(&question)), esc(&short(&answer))));
        }
        let thoughts = self.store.thoughts(book)?;
        for (question, answer) in &thoughts {
            add(true, format!("cho asked: {} | the reader's thoughts: {}", esc(&short(question)), esc(&short(answer))));
        }
        self.store.chat(book)?;
        for m in self.store.messages(book)?.into_iter().filter(|m| m.spoiler.is_none()) {
            // These are in the chat too. Told twice, a single thought would look like a habit.
            if thoughts.iter().any(|(question, answer)| m.text == *question || m.text.trim() == answer) {
                continue;
            }
            let about = m.quote.map_or(String::new(), |q| format!(" (about the passage: {})", esc(&short(&q.text))));
            add(m.who == "reader", format!("chat, {}{about}: {}", m.who, esc(&short(&m.text))));
        }
        Ok(lines)
    }

    /// Looks at what is new in a book and changes the memories. `chapter` is where the reader is now.
    fn learn(&self, book: &str, chapter: Option<&str>) -> Result<()> {
        let version = self.memory_version.load(Ordering::SeqCst);
        if !self.settings()?.memory {
            return Ok(());
        }
        let seen = self.store.memory_seen(book)?;
        let lines = self.lines(book)?;
        let new: Vec<&Line> = lines.iter().filter(|l| !seen.contains(&l.mark)).collect();
        let marks: Vec<String> = lines.iter().map(|l| l.mark.clone()).collect();
        let mut changes = vec![];
        if new.iter().any(|l| l.own) {
            let mut room = MOST_NEW;
            let mut text: Vec<&str> = new.iter().rev().map(|l| l.text.as_str()).take_while(|t| {
                let fits = t.len() <= room;
                room = room.saturating_sub(t.len());
                fits
            }).collect();
            text.reverse();
            let (reader, own) = (self.store.memories(None)?, self.store.memories(Some(book))?);
            let list = |all: &[Memory]| all.iter().map(|m| format!("{}{}: {}", m.id, if m.own { " (written by the reader)" } else { "" }, esc(&m.text))).collect::<Vec<_>>().join("\n");
            let info = self.core.book(book)?;
            let message = format!(
                "<book>{}, {}</book>\n<about_reader most=\"{MOST_ABOUT_READER}\">\n{}\n</about_reader>\n<about_book most=\"{MOST_ABOUT_BOOK}\">\n{}\n</about_book>\n<new>\n{}\n</new>",
                esc(&info.title), esc(&info.author), list(&reader), list(&own), text.join("\n"),
            );
            let (answer, _) = self.once(prompts::REMEMBER, &prompts::remember_schema(), "low", &message, &Stop::default())?;
            let answer: Answer = serde_json::from_value(answer).map_err(|e| AiError::other(e.to_string()))?;
            changes = sound(answer.changes, &reader, &own);
        }
        // The reader changed or switched off the memories meanwhile. What cho made of the old ones does not count.
        let _still = lock(&self.memory_writing);
        if self.memory_version.load(Ordering::SeqCst) == version {
            self.store.change_memories(book, chapter, &marks, &changes)?;
        }
        Ok(())
    }

    /// What a conversation about a book is told, or nothing.
    pub(crate) fn memory_text(&self, book: &str) -> Result<String> {
        if !self.settings()?.memory {
            return Ok(String::new());
        }
        let write = |title: &str, all: &[Memory]| match all {
            [] => String::new(),
            _ => format!("{title}\n{}\n", all.iter().map(|m| format!("- {}", esc(&m.text))).collect::<Vec<_>>().join("\n")),
        };
        let mut out = write("About the reader:", &self.store.memories(None)?);
        out += &write("From this book:", &self.store.memories(Some(book))?);
        let mut room = MOST_FROM_OTHERS;
        for other in self.store.memory_books()?.iter().filter(|b| *b != book) {
            let info = self.core.book(other)?;
            let text = write(&format!("From “{}” by {}:", esc(&info.title), esc(&info.author)), &self.store.memories(Some(other))?);
            if text.len() > room {
                break;
            }
            room -= text.len();
            out += &text;
        }
        Ok(out.trim_end().to_string())
    }

    // ---- For the reader ----------------------------------------------------------------

    pub(crate) fn memory_list(&self) -> Result<Value> {
        let mut books = vec![];
        for book in self.store.memory_books()? {
            let memories = self.store.memories(Some(&book))?;
            if !memories.is_empty() {
                books.push(json!({ "book": book, "title": self.core.book(&book)?.title, "memories": memories }));
            }
        }
        Ok(json!({ "on": self.settings()?.memory, "reader": self.store.memories(None)?, "books": books }))
    }

    /// The reader's own wording. An empty text removes the memory.
    pub(crate) fn edit_memory(&self, id: i64, text: &str) -> Result<Value> {
        self.reader_changes_memory(|| Ok(self.store.edit_memory(id, text.trim())?))?;
        self.memory_list()
    }

    /// Forgets everything. What the reader did until now is not looked at again.
    pub(crate) fn clear_memory(&self) -> Result<Value> {
        self.reader_changes_memory(|| {
            for book in self.store.memory_books()? {
                let marks: Vec<String> = self.lines(&book)?.into_iter().map(|l| l.mark).collect();
                self.store.change_memories(&book, None, &marks, &[])?;
            }
            Ok(self.store.clear_memories()?)
        })?;
        self.memory_list()
    }

    /// Makes a change that must also reach what is under way and what Claude was told before.
    pub(crate) fn reader_changes_memory(&self, change: impl FnOnce() -> Result<()>) -> Result<()> {
        {
            let _still = lock(&self.memory_writing);
            self.memory_version.fetch_add(1, Ordering::SeqCst);
            change()?;
        }
        // These conversations hold the old memories. Ours go on in new ones.
        for book in self.store.told_memories()? {
            self.end_chat_session(&book)?;
            self.store.set_told(&book, "")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory(id: i64, own: bool) -> Memory {
        Memory { id, text: format!("m{id}"), own }
    }

    fn proposed(op: &str, about: &str, id: i64, text: &str) -> Proposed {
        Proposed { op: op.into(), about: about.into(), id, text: text.into() }
    }

    #[test]
    fn keeps_only_sound_changes() {
        let reader: Vec<Memory> = (1..=MOST_ABOUT_READER as i64).map(|i| memory(i, i == 1)).collect();
        let book = [memory(50, false)];
        let changes = sound(
            vec![
                proposed("add", "reader", 0, "Fits, because one goes."),
                proposed("add", "reader", 0, "Does not fit."),
                proposed("replace", "reader", 1, "The reader wrote this one."),
                proposed("remove", "reader", 2, ""),
                proposed("replace", "reader", 2, "It is gone."),
                proposed("replace", "book", 50, " New. "),
                proposed("replace", "book", 99, "Unknown."),
                proposed("add", "book", 0, &"x".repeat(LONGEST + 1)),
                proposed("add", "book", 0, "Fine."),
            ],
            &reader,
            &book,
        );
        assert_eq!(changes, [
            Change::Remove(2),
            Change::Add { about_book: false, text: "Fits, because one goes.".into() },
            Change::Replace(50, "New.".into()),
            Change::Add { about_book: true, text: "Fine.".into() },
        ]);
    }

    #[test]
    fn shortens_between_letters() {
        assert_eq!(short(" да "), "да");
        assert_eq!(short(&"я".repeat(LONGEST_LINE + 5)).chars().count(), LONGEST_LINE + 1);
    }
}
