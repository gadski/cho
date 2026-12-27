//! What the assistant keeps: chats, answers, prepared chapters, quiz results.
//!
//! It is a file of its own beside the library, so the reader works the same without it.

use crate::claude::lock;
use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::Value;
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
    session TEXT,                   -- Claude Code's id, only a cache of the messages above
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

/// What the current Claude Code session of a book has been told.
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
