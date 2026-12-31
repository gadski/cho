//! What the assistant keeps: chats, answers, prepared chapters, quiz results.
//!
//! It is a file of its own beside the library, so the reader works the same without it.

use crate::provider::lock;
use anyhow::{Context, Result};
use cho_core::{store::Moves, Pos};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const SCHEMA: &str = "
CREATE TABLE answers (              -- explained and translated passages
    book TEXT NOT NULL,
    task TEXT NOT NULL,
    language TEXT NOT NULL,
    passage TEXT NOT NULL,
    section INTEGER NOT NULL,
    start INTEGER NOT NULL,
    end INTEGER NOT NULL,
    answer TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (book, task, language, passage)
);
CREATE TABLE messages (
    id INTEGER PRIMARY KEY,
    book TEXT NOT NULL,
    chat INTEGER NOT NULL,          -- grows when the reader starts over
    who TEXT NOT NULL,              -- reader or cho
    text TEXT NOT NULL,
    quote TEXT,                     -- JSON: the passage the question is about
    later TEXT,                     -- search words, when the answer comes later in the book
    spoiler TEXT,                   -- where an answer from unread text comes from
    created_at INTEGER NOT NULL
);
CREATE INDEX messages_book ON messages(book, chat, id);
CREATE TABLE chats (
    book TEXT PRIMARY KEY,
    chat INTEGER NOT NULL DEFAULT 1,
    session TEXT,                   -- the id with Claude, only a cache of the messages above
    sent TEXT NOT NULL DEFAULT '[]',        -- JSON: text ranges the session has
    highlights TEXT NOT NULL DEFAULT '[]'   -- JSON: ids of highlights the session has
);
CREATE TABLE chapters (
    book TEXT NOT NULL,
    hash TEXT NOT NULL,             -- of the chapter's text
    prompt INTEGER NOT NULL,
    model TEXT NOT NULL,
    material TEXT NOT NULL,         -- JSON as prepared, never changed
    points TEXT NOT NULL,           -- JSON: the main points as the reader left them
    undo TEXT NOT NULL DEFAULT '[]',        -- JSON: earlier versions of the points
    created_at INTEGER NOT NULL,
    PRIMARY KEY (book, hash)
);
CREATE TABLE quiz_answers (         -- every try, for a later review of what was missed
    id INTEGER PRIMARY KEY,
    book TEXT NOT NULL,
    hash TEXT NOT NULL,
    question TEXT NOT NULL,
    answer TEXT NOT NULL,
    verdict TEXT NOT NULL,          -- got_it, partly or not_yet
    created_at INTEGER NOT NULL
);
CREATE TABLE moments_shown (
    book TEXT NOT NULL,
    hash TEXT NOT NULL,
    idx INTEGER NOT NULL,
    opened INTEGER NOT NULL DEFAULT 0,
    shown_at INTEGER NOT NULL,
    PRIMARY KEY (book, hash, idx)
);
PRAGMA user_version = 1;
";

/// Made on first use, together with the words that were translated before cho had a vocabulary.
/// `user_version` stays 1, because an older cho only ignores this table and must still open the file.
const WORDS: &str = "
CREATE TABLE words (
    id TEXT PRIMARY KEY,            -- a hash of the book, language, word and sentence; Anki knows the word by it
    book TEXT NOT NULL,
    language TEXT NOT NULL,
    word TEXT NOT NULL,
    before TEXT NOT NULL,           -- the rest of its sentence
    after TEXT NOT NULL,
    section INTEGER NOT NULL,
    start INTEGER NOT NULL,
    end INTEGER NOT NULL,
    answer TEXT NOT NULL,           -- the translation and the note, as Claude wrote them
    created_at INTEGER NOT NULL,
    removed INTEGER NOT NULL DEFAULT 0      -- hidden, but asking again needs no new answer
);
";

/// What the reader thinks, in answer to questions of cho. Made when the file is opened. `user_version`
/// stays 1 for the same reason as above.
const THOUGHTS: &str = "
CREATE TABLE IF NOT EXISTS thoughts (
    book TEXT NOT NULL,
    hash TEXT NOT NULL,             -- of the chapter's text
    question TEXT NOT NULL,
    answer TEXT NOT NULL,
    created_at INTEGER NOT NULL,    -- of the newest answer
    reply TEXT,                     -- what cho said to it
    PRIMARY KEY (book, hash, question)
);
";

/// An answer of the reader to a question of cho.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Thought {
    pub question: String,
    pub answer: String,
    pub reply: Option<String>,
}

/// A translated word or short phrase, in the sentence where the reader met it.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub id: String,
    pub book: String,
    pub language: String,
    pub word: String,
    pub before: String,
    pub after: String,
    pub section: usize,
    pub start: usize,
    pub end: usize,
    pub answer: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Quote {
    pub section: usize,
    pub start: usize,
    pub end: usize,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Message {
    pub id: i64,
    pub who: String,
    pub text: String,
    pub quote: Option<Quote>,
    pub later: Option<String>,
    pub spoiler: Option<String>,
}

/// What the current conversation with Claude of a book has been told.
#[derive(Debug, Clone, Default)]
pub struct Chat {
    pub chat: i64,
    pub session: Option<String>,
    pub sent: Vec<(usize, usize, usize)>,
    pub highlights: Vec<String>,
}

/// One main point. `text` is the author's claim, unless `basis` says it is the reader's view.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub id: String,
    pub text: String,
    pub basis: String,
    /// The passage behind the claim.
    pub at: Option<(usize, usize, usize)>,
    /// The prepared wording, once it has been changed.
    pub original: Option<String>,
}

pub struct Prepared {
    pub material: Value,
    pub points: Vec<Point>,
    pub can_undo: bool,
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

pub struct Store(Mutex<Connection>);

impl Store {
    pub fn open(dir: &Path) -> Result<Self> {
        let db = Connection::open(dir.join("assistant.db"))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
        match version {
            0 => db.execute_batch(&format!("BEGIN;{SCHEMA}COMMIT;"))?,
            1 => {}
            _ => anyhow::bail!("The assistant's data was made by a newer version of cho"),
        }
        db.execute_batch(THOUGHTS)?;
        Ok(Store(Mutex::new(db)))
    }

    pub fn answer(&self, book: &str, task: &str, language: &str, passage: &str) -> Result<Option<String>> {
        let sql = "SELECT answer FROM answers WHERE book = ?1 AND task = ?2 AND language = ?3 AND passage = ?4";
        Ok(lock(&self.0).query_row(sql, [book, task, language, passage], |r| r.get(0)).optional()?)
    }

    pub fn save_answer(&self, book: &str, task: &str, language: &str, q: &Quote, answer: &str) -> Result<()> {
        lock(&self.0).execute(
            "INSERT OR REPLACE INTO answers VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![book, task, language, q.text, q.section, q.start, q.end, answer, now()],
        )?;
        Ok(())
    }

    // ---- Vocabulary --------------------------------------------------------------------

    pub fn has_words(&self) -> Result<bool> {
        let sql = "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'words')";
        Ok(lock(&self.0).query_row(sql, [], |r| r.get(0))?)
    }

    /// Every translation from before there was a vocabulary: book, language, passage, answer, time.
    pub fn old_translations(&self) -> Result<Vec<(String, String, Quote, String, i64)>> {
        let db = lock(&self.0);
        let mut q = db.prepare(
            "SELECT book, language, passage, section, start, end, answer, created_at FROM answers WHERE task = 'translate'",
        )?;
        let rows = q.query_map([], |r| {
            let quote = Quote { text: r.get(2)?, section: r.get(3)?, start: r.get(4)?, end: r.get(5)? };
            Ok((r.get(0)?, r.get(1)?, quote, r.get(6)?, r.get(7)?))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn start_words(&self, words: &[Word]) -> Result<()> {
        let mut db = lock(&self.0);
        let tx = db.transaction()?;
        tx.execute_batch(WORDS)?;
        words.iter().try_for_each(|w| save_word(&tx, w))?;
        Ok(tx.commit()?)
    }

    pub fn save_word(&self, w: &Word) -> Result<()> {
        save_word(&lock(&self.0), &Word { created_at: now(), ..w.clone() })
    }

    /// The answer for a word that was translated in this sentence before, also if it was removed.
    pub fn word_answer(&self, id: &str) -> Result<Option<String>> {
        Ok(lock(&self.0).query_row("SELECT answer FROM words WHERE id = ?1", [id], |r| r.get(0)).optional()?)
    }

    pub fn show_word(&self, id: &str, shown: bool) -> Result<()> {
        lock(&self.0).execute("UPDATE words SET removed = ?2 WHERE id = ?1", params![id, !shown])?;
        Ok(())
    }

    /// The newest first, each with the day it was translated.
    pub fn words(&self) -> Result<Vec<(Word, String)>> {
        let db = lock(&self.0);
        let mut q = db.prepare(
            "SELECT id, book, language, word, before, after, section, start, end, answer, created_at,
                date(created_at / 1000, 'unixepoch', 'localtime')
             FROM words WHERE NOT removed ORDER BY created_at DESC, id",
        )?;
        let rows = q.query_map([], |r| {
            let word = Word {
                id: r.get(0)?,
                book: r.get(1)?,
                language: r.get(2)?,
                word: r.get(3)?,
                before: r.get(4)?,
                after: r.get(5)?,
                section: r.get(6)?,
                start: r.get(7)?,
                end: r.get(8)?,
                answer: r.get(9)?,
                created_at: r.get(10)?,
            };
            Ok((word, r.get(11)?))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    // ---- Chat --------------------------------------------------------------------------

    pub fn chat(&self, book: &str) -> Result<Chat> {
        let db = lock(&self.0);
        db.execute("INSERT OR IGNORE INTO chats (book) VALUES (?1)", [book])?;
        let row = db.query_row("SELECT chat, session, sent, highlights FROM chats WHERE book = ?1", [book], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?))
        })?;
        Ok(Chat { chat: row.0, session: row.1, sent: serde_json::from_str(&row.2)?, highlights: serde_json::from_str(&row.3)? })
    }

    pub fn save_chat(&self, book: &str, c: &Chat) -> Result<()> {
        lock(&self.0).execute(
            "UPDATE chats SET chat = ?2, session = ?3, sent = ?4, highlights = ?5 WHERE book = ?1",
            params![book, c.chat, c.session, serde_json::to_string(&c.sent)?, serde_json::to_string(&c.highlights)?],
        )?;
        Ok(())
    }

    pub fn messages(&self, book: &str) -> Result<Vec<Message>> {
        let db = lock(&self.0);
        let mut q = db.prepare(
            "SELECT id, who, text, quote, later, spoiler FROM messages
             WHERE book = ?1 AND chat = (SELECT chat FROM chats WHERE book = ?1) ORDER BY id",
        )?;
        let rows = q.query_map([book], message)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn message(&self, id: i64) -> Result<Message> {
        lock(&self.0)
            .query_row("SELECT id, who, text, quote, later, spoiler FROM messages WHERE id = ?1", [id], message)
            .context("This message no longer exists")
    }

    pub fn add_message(&self, book: &str, chat: i64, m: Message) -> Result<Message> {
        let quote = m.quote.as_ref().map(serde_json::to_string).transpose()?;
        let db = lock(&self.0);
        db.execute(
            "INSERT INTO messages (book, chat, who, text, quote, later, spoiler, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![book, chat, m.who, m.text, quote, m.later, m.spoiler, now()],
        )?;
        Ok(Message { id: db.last_insert_rowid(), ..m })
    }

    /// The offer to look ahead goes away once it was taken.
    pub fn answered_later(&self, id: i64) -> Result<()> {
        lock(&self.0).execute("UPDATE messages SET later = NULL WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---- Chapters ----------------------------------------------------------------------

    pub fn prepared(&self, book: &str, hash: &str) -> Result<Option<Prepared>> {
        let row = lock(&self.0)
            .query_row("SELECT material, points, undo FROM chapters WHERE book = ?1 AND hash = ?2", [book, hash], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
            })
            .optional()?;
        let Some((material, points, undo)) = row else { return Ok(None) };
        Ok(Some(Prepared { material: serde_json::from_str(&material)?, points: serde_json::from_str(&points)?, can_undo: undo != "[]" }))
    }

    /// The hashes of the chapters of a book that are prepared.
    pub fn prepared_chapters(&self, book: &str) -> Result<HashSet<String>> {
        let db = lock(&self.0);
        let mut q = db.prepare("SELECT hash FROM chapters WHERE book = ?1")?;
        let rows = q.query_map([book], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn save_prepared(&self, book: &str, hash: &str, prompt: i64, model: &str, material: &Value, points: &[Point]) -> Result<()> {
        lock(&self.0).execute(
            "INSERT OR REPLACE INTO chapters (book, hash, prompt, model, material, points, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![book, hash, prompt, model, material.to_string(), serde_json::to_string(points)?, now()],
        )?;
        Ok(())
    }

    /// Stores changed points and keeps the version before them for undo.
    pub fn change_points(&self, book: &str, hash: &str, points: &[Point]) -> Result<()> {
        let changed = lock(&self.0).execute(
            "UPDATE chapters SET undo = json_insert(undo, '$[#]', json(points)), points = ?3 WHERE book = ?1 AND hash = ?2",
            params![book, hash, serde_json::to_string(points)?],
        )?;
        anyhow::ensure!(changed == 1, "This chapter has not been prepared");
        Ok(())
    }

    pub fn undo_points(&self, book: &str, hash: &str) -> Result<()> {
        lock(&self.0).execute(
            "UPDATE chapters SET points = json_extract(undo, '$[#-1]'), undo = json_remove(undo, '$[#-1]')
             WHERE book = ?1 AND hash = ?2 AND undo <> '[]'",
            [book, hash],
        )?;
        Ok(())
    }

    pub fn save_quiz_answer(&self, book: &str, hash: &str, question: &str, answer: &str, verdict: &str) -> Result<()> {
        lock(&self.0).execute(
            "INSERT INTO quiz_answers (book, hash, question, answer, verdict, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![book, hash, question, answer, verdict, now()],
        )?;
        Ok(())
    }

    /// Gives a chapter that was prepared by an older cho its questions about the reader's thoughts.
    pub fn add_questions(&self, book: &str, hash: &str, questions: &Value) -> Result<()> {
        lock(&self.0).execute(
            "UPDATE chapters SET material = json_set(material, '$.thoughts', json(?3)) WHERE book = ?1 AND hash = ?2",
            params![book, hash, questions.to_string()],
        )?;
        Ok(())
    }

    // ---- Thoughts ----------------------------------------------------------------------

    /// A new answer to the same question replaces the old one and the reply to it.
    pub fn save_thought(&self, book: &str, hash: &str, question: &str, answer: &str) -> Result<()> {
        lock(&self.0).execute(
            "INSERT OR REPLACE INTO thoughts (book, hash, question, answer, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![book, hash, question, answer, now()],
        )?;
        Ok(())
    }

    pub fn save_reply(&self, book: &str, hash: &str, question: &str, reply: &str) -> Result<()> {
        lock(&self.0).execute(
            "UPDATE thoughts SET reply = ?4 WHERE book = ?1 AND hash = ?2 AND question = ?3",
            [book, hash, question, reply],
        )?;
        Ok(())
    }

    /// What the reader answered in a chapter, the oldest first.
    pub fn chapter_thoughts(&self, book: &str, hash: &str) -> Result<Vec<Thought>> {
        let db = lock(&self.0);
        let mut q = db.prepare("SELECT question, answer, reply FROM thoughts WHERE book = ?1 AND hash = ?2 ORDER BY created_at, rowid")?;
        let rows = q.query_map([book, hash], |r| Ok(Thought { question: r.get(0)?, answer: r.get(1)?, reply: r.get(2)? }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Follows the text of a book after it was put together anew: passages in chats, and what was
    /// prepared for chapters, which the reader may have changed. `chapters` are the new ones.
    pub fn move_places(&self, book: &str, moves: &Moves, chapters: &[(Pos, Pos, String)]) -> Result<()> {
        let mut db = lock(&self.0);
        let tx = db.transaction()?;
        let quotes: Vec<(i64, String)> = tx
            .prepare("SELECT id, quote FROM messages WHERE book = ?1 AND quote IS NOT NULL")?
            .query_map([book], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        for (id, quote) in quotes {
            let mut quote: Quote = serde_json::from_str(&quote)?;
            if let Some(at) = moves(quote.section, quote.start, quote.end) {
                (quote.section, quote.start, quote.end) = at;
                tx.execute("UPDATE messages SET quote = ?2 WHERE id = ?1", params![id, serde_json::to_string(&quote)?])?;
            }
        }
        for table in ["answers", "words"] {
            if table == "words" && !tx.query_row("SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = 'words')", [], |r| r.get(0))? {
                continue;
            }
            let places: Vec<(i64, usize, usize, usize)> = tx
                .prepare(&format!("SELECT rowid, section, start, end FROM {table} WHERE book = ?1"))?
                .query_map([book], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<Result<_, _>>()?;
            for (row, section, start, end) in places {
                if let Some((section, start, end)) = moves(section, start, end) {
                    let sql = format!("UPDATE {table} SET section = ?2, start = ?3, end = ?4 WHERE rowid = ?1");
                    tx.execute(&sql, params![row, section, start, end])?;
                }
            }
        }
        // The session was told the old text and places. The next question starts a new one.
        tx.execute("UPDATE chats SET session = NULL, sent = '[]', highlights = '[]' WHERE book = ?1", [book])?;

        let rows: Vec<(String, [String; 3])> = tx
            .prepare("SELECT hash, material, points, undo FROM chapters WHERE book = ?1 ORDER BY created_at DESC")?
            .query_map([book], |r| Ok((r.get(0)?, [r.get(1)?, r.get(2)?, r.get(3)?])))?
            .collect::<Result<_, _>>()?;
        for (hash, json) in rows {
            let mut found = vec![];
            let mut json: Vec<Value> = json.iter().map(|j| serde_json::from_str(j)).collect::<Result<_, _>>()?;
            json.iter_mut().for_each(|j| move_in(j, moves, &mut found));
            // It belongs to the chapter that has most of its passages now.
            let inside = |c: &(Pos, Pos, String)| found.iter().filter(|p| c.0 <= **p && **p < c.1).count();
            let new = chapters.iter().filter(|c| inside(c) > 0).max_by_key(|c| inside(c)).map_or(&hash, |c| &c.2);
            let taken = *new != hash
                && tx.query_row("SELECT EXISTS (SELECT 1 FROM chapters WHERE book = ?1 AND hash = ?2)", [book, new], |r| r.get(0))?;
            let new = if taken { &hash } else { new };
            tx.execute(
                "UPDATE chapters SET hash = ?3, material = ?4, points = ?5, undo = ?6 WHERE book = ?1 AND hash = ?2",
                params![book, hash, new, json[0].to_string(), json[1].to_string(), json[2].to_string()],
            )?;
            if *new != hash {
                tx.execute("UPDATE quiz_answers SET hash = ?3 WHERE book = ?1 AND hash = ?2", [book, &hash, new])?;
                tx.execute("UPDATE OR REPLACE thoughts SET hash = ?3 WHERE book = ?1 AND hash = ?2", [book, &hash, new])?;
                tx.execute("UPDATE OR REPLACE moments_shown SET hash = ?3 WHERE book = ?1 AND hash = ?2", [book, &hash, new])?;
            }
        }
        Ok(tx.commit()?)
    }

    // ---- Charm -------------------------------------------------------------------------

    pub fn moments_shown(&self, book: &str, hash: &str) -> Result<Vec<usize>> {
        let db = lock(&self.0);
        let mut q = db.prepare("SELECT idx FROM moments_shown WHERE book = ?1 AND hash = ?2")?;
        let rows = q.query_map([book, hash], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn moment_shown(&self, book: &str, hash: &str, idx: usize, opened: bool) -> Result<()> {
        lock(&self.0).execute(
            "INSERT INTO moments_shown VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT DO UPDATE SET opened = MAX(opened, excluded.opened)",
            params![book, hash, idx, opened, now()],
        )?;
        Ok(())
    }

    /// Whether the reader let the last three comments go by.
    pub fn moments_ignored(&self) -> Result<bool> {
        Ok(lock(&self.0).query_row(
            "SELECT COUNT(*) = 3 AND SUM(opened) = 0 FROM (SELECT opened FROM moments_shown ORDER BY shown_at DESC LIMIT 3)",
            [],
            |r| Ok(r.get::<_, Option<bool>>(0)?.unwrap_or(false)),
        )?)
    }
}

/// Changes every `"at": [section, start, end]` inside a value.
fn move_in(value: &mut Value, moves: &Moves, found: &mut Vec<Pos>) {
    match value {
        Value::Array(list) => list.iter_mut().for_each(|v| move_in(v, moves, found)),
        Value::Object(map) => {
            for (key, v) in map {
                let at = if key == "at" { serde_json::from_value::<(usize, usize, usize)>(v.clone()).ok() } else { None };
                match at {
                    Some((section, start, end)) => {
                        let new = moves(section, start, end);
                        found.extend(new.map(|(section, offset, _)| Pos { section, offset }));
                        *v = serde_json::json!(new);
                    }
                    None => move_in(v, moves, found),
                }
            }
        }
        _ => {}
    }
}

fn save_word(db: &Connection, w: &Word) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO words (id, book, language, word, before, after, section, start, end, answer, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![w.id, w.book, w.language, w.word, w.before, w.after, w.section, w.start, w.end, w.answer, w.created_at],
    )?;
    Ok(())
}

fn message(r: &Row) -> rusqlite::Result<Message> {
    let quote: Option<String> = r.get(3)?;
    Ok(Message {
        id: r.get(0)?,
        who: r.get(1)?,
        text: r.get(2)?,
        quote: quote.and_then(|q| serde_json::from_str(&q).ok()),
        later: r.get(4)?,
        spoiler: r.get(5)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn follows_a_book_whose_text_moved() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        store.chat("b").unwrap();
        let quote = Some(Quote { section: 3, start: 5, end: 9, text: "word".into() });
        store.add_message("b", 1, Message { id: 0, who: "reader".into(), text: "?".into(), quote, later: None, spoiler: None }).unwrap();
        store.save_chat("b", &Chat { chat: 1, session: Some("s".into()), sent: vec![(3, 0, 9)], highlights: vec![] }).unwrap();
        let point = Point { id: "p1".into(), text: "Mine".into(), basis: "text".into(), at: Some((3, 5, 9)), original: None };
        store.save_prepared("b", "old", 1, "m", &json!({ "quiz": [{ "at": [4, 1, 2] }] }), &[point]).unwrap();
        store.save_quiz_answer("b", "old", "q", "a", "partly").unwrap();
        store.save_thought("b", "old", "And you?", "First").unwrap();
        store.save_reply("b", "old", "And you?", "Oh").unwrap();
        store.save_thought("b", "old", "And you?", "Second").unwrap();
        store.save_answer("b", "translate", "Russian", &Quote { section: 3, start: 5, end: 9, text: "word".into() }, "a").unwrap();
        store.moment_shown("b", "old", 0, true).unwrap();

        // Pages three and four are now in the second chapter.
        let at = |section, offset| Pos { section, offset };
        let chapters = [(at(0, 0), at(1, 0), "one".to_string()), (at(1, 0), at(2, 0), "two".to_string())];
        store.move_places("b", &|s, a, b| Some((1, s * 100 + a, s * 100 + b)), &chapters).unwrap();
        assert!(store.prepared("b", "old").unwrap().is_none());
        let ready = store.prepared("b", "two").unwrap().unwrap();
        assert_eq!(ready.points[0].at, Some((1, 305, 309)));
        assert_eq!(ready.material["quiz"][0]["at"], json!([1, 401, 402]));
        assert_eq!(store.moments_shown("b", "two").unwrap(), [0]);
        let thought = Thought { question: "And you?".into(), answer: "Second".into(), reply: None };
        assert_eq!(store.chapter_thoughts("b", "two").unwrap(), [thought], "a new answer drops the reply to the old one");
        assert_eq!(store.messages("b").unwrap()[0].quote.as_ref().unwrap().start, 305);
        assert!(store.chat("b").unwrap().session.is_none());
        assert_eq!(store.old_translations().unwrap()[0].2.start, 305, "also before there is a vocabulary");
    }
}
