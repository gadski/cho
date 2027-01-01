//! The library on disk: a SQLite database plus an untouched copy of every imported book.

use crate::epub::Epub;
use crate::layout::{self, Block, Piece, Places, TocEntry};
use crate::render::{self, Rendered, TEXT_VERSION};
use crate::text::{self, find_loose, len16, slice16, tidy, trim_range, Pos, Quote};
use anyhow::{bail, Context, Result};
use regex::Regex;
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// A page counts as read when it stayed open at least as long as a very fast reader needs.
const SKIM_WPM: usize = 1200;
/// Raise it when the text or contents that `pdf-view.ts` sends change, so PDFs are read again.
const PDF_TEXT_VERSION: i64 = 3;
/// Text after a position kept to find that position again.
const POSITION_CONTEXT: usize = 80;

pub struct Core {
    db: Mutex<Connection>,
    dir: PathBuf,
    /// URL prefix under which the shell serves [`Core::resource`].
    base: String,
    on_moved: OnceLock<OnMoved>,
}

/// Told when the places in a book have changed: the book, and a function from old to new places.
type OnMoved = Box<dyn Fn(&str, &Moves) + Send + Sync>;
/// `(section, start, end)` before and after. None when that text is gone.
pub type Moves<'a> = dyn Fn(usize, usize, usize) -> Option<(usize, usize, usize)> + 'a;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    pub id: String,
    pub format: String,
    pub title: String,
    pub author: String,
    pub language: Option<String>,
    pub cover: Option<String>,
    /// PDFs are indexed by the web view after import; until then they have no text.
    pub indexed: bool,
    /// True for a PDF whose text also reads as a book, so its sections are chapters, not pages.
    pub reflowed: bool,
    pub added_at: i64,
    pub opened_at: Option<i64>,
    /// How far the reading position is into the book, from 0 to 1.
    pub progress: f64,
    pub highlights: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct SectionInfo {
    pub path: String,
    pub len: usize,
    /// False for notes, index, copyright and the like, which progress leaves out.
    pub main: bool,
}

/// A table of contents entry. Its text runs from `start` to `end`, where the next entry begins.
#[derive(Debug, Clone, Serialize)]
pub struct Chapter {
    pub index: usize,
    pub depth: usize,
    pub title: String,
    pub start: Pos,
    pub end: Pos,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Body,
    Front,
    Back,
    Notes,
}

/// A stretch worth its own summary and quiz: a chapter with the short entries before it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    /// Title of the longest entry.
    pub title: String,
    /// Every entry joined into this part, such as "Part I" and "Chapter 1".
    pub titles: Vec<String>,
    pub kind: Kind,
    pub start: Pos,
    pub end: Pos,
    pub words: usize,
    /// Changes when the text does, so prepared material can be keyed by it.
    pub text_hash: String,
}

/// Which text a search may look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    #[default]
    All,
    Read,
    Unread,
}

/// The colour of a highlight that is only a comment.
pub const BARE: &str = "none";

/// A note on the page, in its left or right margin (`page-left`, `page-right`). It belongs to no
/// sentence. Its place is only the line beside it, so that it stays there when the text size changes.
pub fn on_page(color: &str) -> bool {
    color.starts_with("page")
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Highlight {
    pub id: String,
    pub book: String,
    pub book_title: String,
    pub section: usize,
    pub start: usize,
    pub end: usize,
    /// Empty for a note on the page.
    pub text: String,
    pub chapter: Option<String>,
    /// [`BARE`] for a comment that leaves the passage without colour, or see [`on_page`].
    pub color: String,
    pub note: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TocInput {
    pub depth: usize,
    pub title: String,
    pub section: usize,
    #[serde(default)]
    pub offset: usize,
}

/// What the web view reads from a PDF.
#[derive(Debug, Default, Deserialize)]
pub struct PdfInput {
    pub title: Option<String>,
    pub author: Option<String>,
    pub pages: Vec<String>,
    #[serde(default)]
    pub toc: Vec<TocInput>,
    /// Missing when the pages do not make a readable book, as in a scan.
    pub layout: Option<LayoutInput>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct LayoutInput {
    pub blocks: Vec<Block>,
    #[serde(default)]
    pub doubts: Vec<Doubt>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Doubt {
    pub page: usize,
    pub why: String,
}

/// The text of a PDF page and where its letters are in the book.
#[derive(Debug, Serialize)]
pub struct PdfPage {
    pub text: String,
    pub places: Vec<PagePlace>,
}

#[derive(Debug, Serialize)]
pub struct PagePlace {
    pub section: usize,
    pub start: usize,
    pub end: usize,
    pub text: String,
    /// `[at, offset, len]`: `len` letters of the page from `at` on are in the section from `offset` on.
    pub pieces: Vec<(usize, usize, usize)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    pub section: usize,
    pub start: usize,
    pub end: usize,
    pub before: String,
    pub exact: String,
    pub after: String,
    pub chapter: Option<String>,
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

const SCHEMA: &str = "
CREATE TABLE books (
    id TEXT PRIMARY KEY,            -- SHA-256 of the file, so the same file is the same book
    format TEXT NOT NULL,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    language TEXT,
    cover TEXT,
    text_version INTEGER NOT NULL,  -- PDFs are read again by the web view when it is below PDF_TEXT_VERSION
    added_at INTEGER NOT NULL,
    opened_at INTEGER,
    removed INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE sections (
    book TEXT NOT NULL REFERENCES books(id),
    idx INTEGER NOT NULL,
    path TEXT NOT NULL,
    len INTEGER NOT NULL,
    text TEXT NOT NULL,
    images TEXT NOT NULL,           -- JSON list of [offset, alternative text]
    main INTEGER NOT NULL,          -- 0 for notes, index and the like; see is_side_matter
    PRIMARY KEY (book, idx)
) WITHOUT ROWID;
CREATE TABLE toc (
    book TEXT NOT NULL REFERENCES books(id),
    idx INTEGER NOT NULL,
    depth INTEGER NOT NULL,
    title TEXT NOT NULL,
    section INTEGER NOT NULL,
    start INTEGER NOT NULL,
    PRIMARY KEY (book, idx)
) WITHOUT ROWID;
CREATE TABLE positions (
    book TEXT PRIMARY KEY REFERENCES books(id),
    section INTEGER NOT NULL,
    start INTEGER NOT NULL,
    context TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE read_ranges (
    book TEXT NOT NULL REFERENCES books(id),
    section INTEGER NOT NULL,
    start INTEGER NOT NULL,
    end INTEGER NOT NULL,
    PRIMARY KEY (book, section, start)
) WITHOUT ROWID;
CREATE TABLE highlights (
    id TEXT PRIMARY KEY,
    book TEXT NOT NULL REFERENCES books(id),
    section INTEGER NOT NULL,
    start INTEGER NOT NULL,
    end INTEGER NOT NULL,
    exact TEXT NOT NULL,
    prefix TEXT NOT NULL,
    suffix TEXT NOT NULL,
    color TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);
CREATE INDEX highlights_place ON highlights(book, section, start);
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
";

/// Added in version 2 of the library.
const PDF_SCHEMA: &str = "
CREATE TABLE pdf_pages (            -- text as printed, which the blocks point into
    book TEXT NOT NULL REFERENCES books(id),
    idx INTEGER NOT NULL,
    text TEXT NOT NULL,
    PRIMARY KEY (book, idx)
) WITHOUT ROWID;
CREATE TABLE pdf_layouts (
    book TEXT PRIMARY KEY REFERENCES books(id),
    blocks TEXT NOT NULL,           -- JSON: layout::Block
    toc TEXT NOT NULL,              -- JSON: contents with places on pages
    doubts TEXT NOT NULL            -- JSON: pages the web view was unsure about
);
CREATE TABLE pdf_sections (         -- only for PDFs that read as a book
    book TEXT NOT NULL REFERENCES books(id),
    idx INTEGER NOT NULL,
    html TEXT NOT NULL,
    map TEXT NOT NULL,              -- JSON: layout::Piece as [offset, page, at, len]
    PRIMARY KEY (book, idx)
) WITHOUT ROWID;
";

/// Added in version 3 of the library.
const CHECK_SCHEMA: &str = "
CREATE TABLE pdf_checks (           -- doubtful pages that the assistant has looked at
    id INTEGER PRIMARY KEY,
    book TEXT NOT NULL REFERENCES books(id),
    page INTEGER NOT NULL,
    blocks TEXT,                    -- JSON: layout::Block, or null if nothing had to change
    applied INTEGER NOT NULL DEFAULT 0
);
PRAGMA user_version = 3;
";

/// Where a range of the old text is in the new one, in as many pieces as it takes.
type MoveRanges<'a> = dyn Fn((usize, usize, usize)) -> Vec<(usize, usize, usize)> + 'a;

/// Everything extracted from a book file that ends up in the database.
struct Index {
    sections: Vec<IndexedSection>,
    toc: Vec<(usize, String, Pos)>,
}

struct IndexedSection {
    path: String,
    text: String,
    images: Vec<(usize, String)>,
}

/// Average words per entry below which contents are too detailed to prepare entry by entry.
const LONG_ENOUGH: usize = 1500;
/// Entries shorter than this join the chapter that follows them.
const SHORT_PART: usize = 800;
/// Size of the blocks used when a book has no table of contents.
const BLOCK_WORDS: usize = 5000;

impl Core {
    pub fn open(dir: &Path, base: &str) -> Result<Self> {
        std::fs::create_dir_all(dir.join("books"))?;
        let db = Connection::open(dir.join("cho.db"))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "foreign_keys", true)?;
        let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
        match version {
            0 => db.execute_batch(&format!("BEGIN;{SCHEMA}{PDF_SCHEMA}{CHECK_SCHEMA}COMMIT;"))?,
            1 => db.execute_batch(&format!("BEGIN;{PDF_SCHEMA}{CHECK_SCHEMA}COMMIT;"))?,
            2 => db.execute_batch(&format!("BEGIN;{CHECK_SCHEMA}COMMIT;"))?,
            3 => {}
            _ => bail!("This library was made by a newer version of cho"),
        }
        Ok(Core { db: Mutex::new(db), dir: dir.to_path_buf(), base: base.to_string(), on_moved: OnceLock::new() })
    }

    /// `run` is called each time the text of a book was put together anew. Works once.
    pub fn on_moved(&self, run: impl Fn(&str, &Moves) + Send + Sync + 'static) {
        let _ = self.on_moved.set(Box::new(run));
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn file(&self, id: &str, format: &str) -> PathBuf {
        self.dir.join("books").join(format!("{id}.{format}"))
    }

    // ---- Library -----------------------------------------------------------------------

    /// Copies a book into the library. Importing the same file again returns the same book,
    /// and brings back its highlights if it had been removed.
    pub fn import(&self, path: &Path) -> Result<Book> {
        let data = std::fs::read(path).with_context(|| format!("Cannot read {}", path.display()))?;
        let format = if data.starts_with(b"PK") {
            "epub"
        } else if data[..data.len().min(1024)].windows(5).any(|w| w == b"%PDF-") {
            "pdf"
        } else {
            bail!("cho opens EPUB and PDF files, and this is neither");
        };
        let id: String = hash(&data);
        let known = self
            .db()
            .execute("UPDATE books SET removed = 0 WHERE id = ?1", [&id])?;
        let file = self.file(&id, format);
        if known > 0 && file.exists() {
            return self.book(&id);
        }
        let partial = file.with_extension("part");
        std::fs::write(&partial, &data)?;
        std::fs::rename(&partial, &file)?;
        if known > 0 {
            return self.book(&id);
        }

        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let result = self.add(&id, format, &file, &stem);
        if result.is_err() {
            let _ = std::fs::remove_file(&file);
        }
        result?;
        self.book(&id)
    }

    fn add(&self, id: &str, format: &str, file: &Path, stem: &str) -> Result<()> {
        let insert = "INSERT INTO books (id, format, title, author, language, cover, text_version, added_at)
                      VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)";
        if format == "pdf" {
            let none: Option<String> = None;
            self.db().execute(insert, params![id, format, stem, "", none, none, 0, now()])?;
            return Ok(());
        }
        let mut epub = Epub::open(file)?;
        let index = index_epub(&mut epub);
        let title = if epub.title.is_empty() { stem } else { &epub.title };
        let mut db = self.db();
        let tx = db.transaction()?;
        tx.execute(
            insert,
            params![id, format, title, epub.author, epub.language, epub.cover, TEXT_VERSION, now()],
        )?;
        write_index(&tx, id, &index)?;
        Ok(tx.commit()?)
    }

    /// Hides the book and deletes cho's copy of the file. Highlights stay in the database.
    pub fn remove(&self, id: &str) -> Result<()> {
        let book = self.book(id)?;
        self.db().execute("UPDATE books SET removed = 1 WHERE id = ?1", [id])?;
        let _ = std::fs::remove_file(self.file(id, &book.format));
        if book.format == "pdf" {
            // Its pictures go too, so it is read again if it ever comes back.
            let _ = std::fs::remove_dir_all(self.file(id, "images"));
            self.db().execute("UPDATE books SET text_version = 0 WHERE id = ?1", [id])?;
        }
        Ok(())
    }

    pub fn books(&self) -> Result<Vec<Book>> {
        self.query_books("WHERE removed = 0 ORDER BY COALESCE(opened_at, added_at) DESC", [])
    }

    pub fn book(&self, id: &str) -> Result<Book> {
        self.query_books("WHERE id = ?1 AND removed = 0", [id])?
            .pop()
            .context("This book is not in the library")
    }

    fn query_books(&self, tail: &str, args: impl rusqlite::Params) -> Result<Vec<Book>> {
        let db = self.db();
        let mut q = db.prepare(&format!(
            "SELECT id, format, title, author, language, cover, format = 'epub' OR text_version >= {PDF_TEXT_VERSION}, added_at, opened_at,
                (SELECT COUNT(*) FROM highlights h WHERE h.book = books.id),
                (SELECT SUM(len) FROM sections s WHERE s.book = books.id AND s.main),
                (SELECT SUM(MIN(s.len, CASE WHEN s.idx < p.section THEN s.len ELSE p.start END))
                 FROM positions p JOIN sections s ON s.book = p.book AND s.idx <= p.section
                 WHERE p.book = books.id AND s.main),
                EXISTS (SELECT 1 FROM pdf_sections d WHERE d.book = books.id)
             FROM books {tail}"
        ))?;
        let rows = q.query_map(args, |r| {
            let id: String = r.get(0)?;
            let total: Option<f64> = r.get(10)?;
            let done: Option<f64> = r.get(11)?;
            let cover: Option<String> = r.get(5)?;
            Ok(Book {
                cover: cover.map(|_| format!("{}/{id}/__cover", self.base)),
                id,
                format: r.get(1)?,
                title: r.get(2)?,
                author: r.get(3)?,
                language: r.get(4)?,
                indexed: r.get(6)?,
                reflowed: r.get(12)?,
                added_at: r.get(7)?,
                opened_at: r.get(8)?,
                highlights: r.get(9)?,
                progress: match (done, total) {
                    (Some(d), Some(t)) if t > 0.0 => (d / t).min(1.0),
                    _ => 0.0,
                },
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Call when a book is opened for reading. Re-extracts its text if the rules have changed.
    pub fn touch(&self, id: &str) -> Result<()> {
        let book = self.book(id)?;
        let version: i64 =
            self.db().query_row("SELECT text_version FROM books WHERE id = ?1", [id], |r| r.get(0))?;
        if book.format == "epub" && version != TEXT_VERSION {
            let index = index_epub(&mut Epub::open(&self.file(id, "epub"))?);
            self.replace_index(id, &index, None, |_| Ok(()))?;
        }
        self.db().execute("UPDATE books SET opened_at = ?2 WHERE id = ?1", params![id, now()])?;
        Ok(())
    }

    /// Stores what the web view read from a PDF. It becomes a book of chapters if it has a layout,
    /// and otherwise a book with one section per page.
    pub fn index_pdf(&self, id: &str, input: PdfInput, cover: Option<Vec<u8>>) -> Result<()> {
        if self.book(id)?.format != "pdf" {
            bail!("Only PDF text comes from the web view");
        }
        if let Some(cover) = &cover {
            std::fs::write(self.file(id, "cover"), cover)?;
        }
        let mut pages: Vec<String> = input.pages.iter().map(|p| p.replace(['\0', '\r'], " ")).collect();
        let toc = input.toc.into_iter().filter(|t| t.section < pages.len()).collect();
        let words = text::mark_line_hyphens(&mut pages);
        self.store_pdf(id, pages, &words, toc, input.layout)?;
        let text = |s: Option<String>| s.map(|s| tidy(&s)).filter(|s| !s.is_empty());
        self.db().execute(
            "UPDATE books SET title = COALESCE(?2, title), author = COALESCE(?3, author),
                cover = COALESCE(?4, cover) WHERE id = ?1",
            params![id, text(input.title), text(input.author), cover.map(|_| "__cover")],
        )?;
        Ok(())
    }

    fn store_pdf(&self, id: &str, pages: Vec<String>, words: &text::Words, toc: Vec<TocInput>, layout: Option<LayoutInput>) -> Result<()> {
        let layout = layout.filter(|l| !l.blocks.is_empty());
        // The same letters are on the same pages, whatever the book looked like before.
        let old_pages = self.pdf_pages(id)?;
        let plain = |s: &str| s.replace([text::BREAK, text::KEEP, '\u{2010}'], "-");
        let same = old_pages.len() == pages.len() && old_pages.iter().zip(&pages).all(|(a, b)| plain(a) == plain(b));
        let mut blocks = layout.as_ref().map(|l| l.blocks.clone()).unwrap_or_default();
        if same {
            for fix in self.pdf_fixes(id)? {
                layout::replace(&mut blocks, &fix, &pages);
            }
        }
        let built = layout.as_ref().map(|_| {
            let entries: Vec<TocEntry> =
                toc.iter().map(|t| TocEntry { depth: t.depth, title: t.title.clone(), page: t.section, offset: t.offset }).collect();
            layout::build(&pages, words, &blocks, &entries, &format!("{}/{id}/__img", self.base))
        });
        let index = match &built {
            Some(b) => Index {
                sections: b
                    .sections
                    .iter()
                    .enumerate()
                    .map(|(i, s)| IndexedSection { path: (i + 1).to_string(), text: s.text.clone(), images: s.images.clone() })
                    .collect(),
                toc: b.toc.clone(),
            },
            None => Index {
                sections: pages
                    .iter()
                    .enumerate()
                    .map(|(i, text)| IndexedSection { path: (i + 1).to_string(), text: text.clone(), images: vec![] })
                    .collect(),
                toc: toc.iter().map(|t| (t.depth, t.title.clone(), Pos { section: t.section, offset: t.offset })).collect(),
            },
        };
        let old = same.then(|| self.places(id)).transpose()?;
        let new = built.as_ref().map_or_else(|| Places::same(&pages), |b| Places::new(b.map.clone()));
        let move_ranges = old.map(|old| move |range| old.moved(&new, range));
        self.replace_index(id, &index, move_ranges.as_ref().map(|f| f as &MoveRanges), |tx| {
            for table in ["pdf_pages", "pdf_layouts", "pdf_sections"] {
                tx.execute(&format!("DELETE FROM {table} WHERE book = ?1"), [id])?;
            }
            for (i, text) in pages.iter().enumerate() {
                tx.execute("INSERT INTO pdf_pages VALUES (?1, ?2, ?3)", params![id, i, text])?;
            }
            let checks = if same { "UPDATE pdf_checks SET applied = 1 WHERE book = ?1" } else { "DELETE FROM pdf_checks WHERE book = ?1" };
            tx.execute(checks, [id])?;
            let (Some(layout), Some(built)) = (&layout, &built) else { return Ok(()) };
            tx.execute(
                "INSERT INTO pdf_layouts VALUES (?1, ?2, ?3, ?4)",
                params![id, serde_json::to_string(&layout.blocks)?, serde_json::to_string(&toc)?, serde_json::to_string(&layout.doubts)?],
            )?;
            for (i, s) in built.sections.iter().enumerate() {
                let map: Vec<_> = built.map.iter().filter(|p| p.section == i).map(|p| (p.offset, p.page, p.at, p.len)).collect();
                tx.execute("INSERT INTO pdf_sections VALUES (?1, ?2, ?3, ?4)", params![id, i, s.html, serde_json::to_string(&map)?])?;
            }
            Ok(())
        })
    }

    /// Repairs by the assistant, oldest first.
    fn pdf_fixes(&self, id: &str) -> Result<Vec<Vec<Block>>> {
        let fixes: Vec<String> = self
            .db()
            .prepare("SELECT blocks FROM pdf_checks WHERE book = ?1 AND blocks IS NOT NULL ORDER BY id")?
            .query_map([id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        fixes.iter().map(|f| Ok(serde_json::from_str(f)?)).collect()
    }

    /// The blocks of a PDF with every repair in them, and the text they point into.
    pub fn pdf_blocks(&self, id: &str) -> Result<(Vec<String>, Vec<Block>)> {
        let pages = self.pdf_pages(id)?;
        let json: String = self.db().query_row("SELECT blocks FROM pdf_layouts WHERE book = ?1", [id], |r| r.get(0))?;
        let mut blocks: Vec<Block> = serde_json::from_str(&json)?;
        for fix in self.pdf_fixes(id)? {
            layout::replace(&mut blocks, &fix, &pages);
        }
        Ok((pages, blocks))
    }

    /// Pages the quick reading was unsure about in a way that better blocks can repair, and that
    /// nobody has looked at yet. Drawings and formulas are shown as printed, so they are fine.
    pub fn pdf_doubts(&self, id: &str) -> Result<Vec<usize>> {
        let db = self.db();
        let json: Option<String> = db.query_row("SELECT doubts FROM pdf_layouts WHERE book = ?1", [id], |r| r.get(0)).optional()?;
        let doubts: Vec<Doubt> = json.map(|j| serde_json::from_str(&j)).transpose()?.unwrap_or_default();
        let done: Vec<usize> =
            db.prepare("SELECT page FROM pdf_checks WHERE book = ?1")?.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?;
        let mut pages: Vec<usize> =
            doubts.into_iter().filter(|d| matches!(d.why.as_str(), "table" | "columns" | "order")).map(|d| d.page).collect();
        pages.sort_unstable();
        pages.dedup();
        pages.retain(|p| !done.contains(p));
        Ok(pages)
    }

    /// How many printed pages a PDF has.
    pub fn pdf_length(&self, id: &str) -> Result<usize> {
        Ok(self.db().query_row("SELECT COUNT(*) FROM pdf_pages WHERE book = ?1", [id], |r| r.get(0))?)
    }

    /// Keeps what the assistant found for a doubtful page. It shows from the next opening on, so
    /// the text never changes under the reader. Blocks that do not have exactly the words of the
    /// blocks they replace are refused.
    pub fn add_pdf_check(&self, id: &str, page: usize, blocks: Option<&[Block]>) -> Result<()> {
        if let Some(new) = blocks {
            let (pages, mut old) = self.pdf_blocks(id)?;
            if !layout::replace(&mut old, new, &pages) {
                bail!("The repaired page does not have the same words");
            }
        }
        self.db().execute(
            "INSERT INTO pdf_checks (book, page, blocks, applied) VALUES (?1, ?2, ?3, ?3 IS NULL)",
            params![id, page, blocks.map(serde_json::to_string).transpose()?],
        )?;
        Ok(())
    }

    /// Puts waiting repairs into the book. Called before a book is opened.
    pub fn apply_pdf_checks(&self, id: &str) -> Result<()> {
        let waiting: bool = self.db().query_row("SELECT EXISTS (SELECT 1 FROM pdf_checks WHERE book = ?1 AND NOT applied)", [id], |r| r.get(0))?;
        if !waiting {
            return Ok(());
        }
        let (blocks, toc, doubts): (String, String, String) = self
            .db()
            .query_row("SELECT blocks, toc, doubts FROM pdf_layouts WHERE book = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        let layout = LayoutInput { blocks: serde_json::from_str(&blocks)?, doubts: serde_json::from_str(&doubts)? };
        let pages = self.pdf_pages(id)?;
        let words = text::Words::count(&pages);
        self.store_pdf(id, pages, &words, serde_json::from_str(&toc)?, Some(layout))
    }

    /// The text of the printed pages. Older libraries kept it as the sections of the book.
    fn pdf_pages(&self, id: &str) -> Result<Vec<String>> {
        let db = self.db();
        for sql in ["SELECT text FROM pdf_pages WHERE book = ?1 ORDER BY idx", "SELECT text FROM sections WHERE book = ?1 ORDER BY idx"] {
            let pages: Vec<String> = db.prepare(sql)?.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?;
            if !pages.is_empty() {
                return Ok(pages);
            }
        }
        Ok(vec![])
    }

    fn places(&self, id: &str) -> Result<Places> {
        let maps: Vec<(usize, String)> = self
            .db()
            .prepare("SELECT idx, map FROM pdf_sections WHERE book = ?1 ORDER BY idx")?
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        if maps.is_empty() {
            return Ok(Places::same(&self.pdf_pages(id)?));
        }
        let mut all = vec![];
        for (section, map) in maps {
            let map: Vec<(usize, usize, usize, usize)> = serde_json::from_str(&map)?;
            all.extend(map.into_iter().map(|(offset, page, at, len)| Piece { section, offset, page, at, len }));
        }
        Ok(Places::new(all))
    }

    /// Where each printed page begins in the book that a PDF became. Empty for any other book.
    pub fn pdf_starts(&self, id: &str) -> Result<Vec<Pos>> {
        if !self.book(id)?.reflowed {
            return Ok(vec![]);
        }
        let places = self.places(id)?;
        Ok((0..self.pdf_length(id)?).filter_map(|page| places.to_book(page, 0)).collect())
    }

    /// Everything the web view needs to connect the letters of a printed page with the book.
    pub fn pdf_page(&self, id: &str, page: usize) -> Result<PdfPage> {
        let text = self.pdf_pages(id)?.into_iter().nth(page).context("This page does not exist")?;
        let places = self.places(id)?;
        let mut out: Vec<PagePlace> = vec![];
        for p in places.on_page(page) {
            let end = p.offset + p.len;
            match out.iter_mut().find(|o| o.section == p.section) {
                Some(o) => {
                    (o.start, o.end) = (o.start.min(p.offset), o.end.max(end));
                    o.pieces.push((p.at, p.offset, p.len));
                }
                None => out.push(PagePlace { section: p.section, start: p.offset, end, text: String::new(), pieces: vec![(p.at, p.offset, p.len)] }),
            }
        }
        for o in &mut out {
            o.text = slice16(&self.section_text(id, o.section)?, o.start, o.end).to_string();
        }
        Ok(PdfPage { text, places: out })
    }

    /// The printed page a place is on, and the offset in the text of that page.
    pub fn pdf_where(&self, id: &str, pos: Pos) -> Result<Option<(usize, usize)>> {
        Ok(self.places(id)?.to_page(pos))
    }

    /// Keeps a picture cut out of a PDF page.
    pub fn add_pdf_image(&self, id: &str, name: &str, data: &[u8]) -> Result<()> {
        if self.book(id)?.format != "pdf" || !is_image_name(name) {
            bail!("Not a picture of this book");
        }
        let dir = self.file(id, "images");
        std::fs::create_dir_all(&dir)?;
        Ok(std::fs::write(dir.join(name), data)?)
    }

    /// Swaps in newly extracted text and moves the position, highlights and what was read along
    /// with it. Without `moved`, places are found again by the words around them.
    fn replace_index(
        &self,
        id: &str,
        index: &Index,
        moved: Option<&MoveRanges>,
        more: impl FnOnce(&Transaction) -> Result<()>,
    ) -> Result<()> {
        let version = if self.book(id)?.format == "pdf" { PDF_TEXT_VERSION } else { TEXT_VERSION };
        let texts: Vec<String> = index.sections.iter().map(|s| s.text.clone()).collect();
        let before: Vec<String> = self
            .db()
            .prepare("SELECT text FROM sections WHERE book = ?1 ORDER BY idx")?
            .query_map([id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        // The longest piece speaks for a range that came apart; ranges are whole in one section.
        let mapped = |section: usize, start: usize, end: usize| -> Option<(usize, usize, usize)> {
            let parts = moved?((section, start, end));
            let section = parts.iter().max_by_key(|r| r.2 - r.1)?.0;
            let mut here = parts.iter().filter(|r| r.0 == section);
            let first = here.next()?;
            Some((section, first.1, here.next_back().unwrap_or(first).2))
        };
        // Without a map, the words themselves tell. The same words may have other line breaks.
        let search = |quote: &Quote, section: usize, start: usize| {
            quote.locate(&texts, Pos { section, offset: start }).map(|(pos, end)| (pos.section, pos.offset, end)).or_else(|| {
                let mut order: Vec<usize> = (0..texts.len()).collect();
                order.sort_by_key(|i| i.abs_diff(section));
                let words = text::join_lines(&quote.exact);
                order.into_iter().find_map(|i| find_loose(&texts[i], &words).map(|(a, b)| (i, a, b)))
            })
        };
        let whole = |section: usize, start: usize, end: usize| {
            mapped(section, start, end).or_else(|| search(&Quote::capture(before.get(section)?, start, end), section, start))
        };
        {
            let mut db = self.db();
            let tx = db.transaction()?;
            let highlights: Vec<(String, usize, usize, usize, Quote)> = tx
                .prepare("SELECT id, section, start, end, exact, prefix, suffix FROM highlights WHERE book = ?1")?
                .query_map([id], |r| {
                    let quote = Quote { exact: r.get(4)?, prefix: r.get(5)?, suffix: r.get(6)? };
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, quote))
                })?
                .collect::<Result<_, _>>()?;
            for (hid, section, start, end, quote) in highlights {
                let found = mapped(section, start, end).or_else(|| search(&quote, section, start));
                // An unmatched highlight keeps its old place; its saved text is still correct.
                if let Some((section, start, end)) = found {
                    let quote = Quote::capture(&texts[section], start, end);
                    tx.execute(
                        "UPDATE highlights SET section = ?2, start = ?3, end = ?4, exact = ?5, prefix = ?6, suffix = ?7 WHERE id = ?1",
                        params![hid, section, start, end, quote.exact, quote.prefix, quote.suffix],
                    )?;
                }
            }
            let position: Option<(usize, usize, String)> = tx
                .query_row("SELECT section, start, context FROM positions WHERE book = ?1", [id], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })
                .optional()?;
            if let Some((section, offset, exact)) = position {
                let found = mapped(section, offset, offset + POSITION_CONTEXT).map(|(section, start, _)| Pos { section, offset: start }).or_else(|| {
                    let quote = Quote { exact, prefix: String::new(), suffix: String::new() };
                    quote.locate(&texts, Pos { section, offset }).map(|(pos, _)| pos)
                });
                if let Some(pos) = found {
                    let context = slice16(&texts[pos.section], pos.offset, pos.offset + POSITION_CONTEXT);
                    tx.execute(
                        "UPDATE positions SET section = ?2, start = ?3, context = ?4 WHERE book = ?1",
                        params![id, pos.section, pos.offset, context],
                    )?;
                }
            }
            if let Some(moved) = moved {
                let read: Vec<(usize, usize, usize)> = tx
                    .prepare("SELECT section, start, end FROM read_ranges WHERE book = ?1")?
                    .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                    .collect::<Result<_, _>>()?;
                let mut read: Vec<_> = read.into_iter().flat_map(moved).collect();
                read.sort_unstable();
                tx.execute("DELETE FROM read_ranges WHERE book = ?1", [id])?;
                let mut joined: Vec<(usize, usize, usize)> = vec![];
                for r in read {
                    match joined.last_mut() {
                        Some(last) if last.0 == r.0 && r.1 <= last.2 + 2 => last.2 = last.2.max(r.2),
                        _ => joined.push(r),
                    }
                }
                for (section, start, end) in joined {
                    tx.execute("INSERT INTO read_ranges VALUES (?1, ?2, ?3, ?4)", params![id, section, start, end])?;
                }
            }
            write_index(&tx, id, index)?;
            more(&tx)?;
            tx.execute("UPDATE books SET text_version = ?2 WHERE id = ?1", params![id, version])?;
            tx.commit()?;
        }
        if let (Some(run), false) = (self.on_moved.get(), before.is_empty()) {
            run(id, &whole);
        }
        Ok(())
    }

    // ---- Content -----------------------------------------------------------------------

    pub fn sections(&self, id: &str) -> Result<Vec<SectionInfo>> {
        let db = self.db();
        let mut q = db.prepare("SELECT path, len, main FROM sections WHERE book = ?1 ORDER BY idx")?;
        let rows = q.query_map([id], |r| Ok(SectionInfo { path: r.get(0)?, len: r.get(1)?, main: r.get(2)? }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn chapters(&self, id: &str) -> Result<Vec<Chapter>> {
        let sections = self.sections(id)?;
        let last = Pos {
            section: sections.len().saturating_sub(1),
            offset: sections.last().map_or(0, |s| s.len),
        };
        let db = self.db();
        let mut q = db.prepare("SELECT depth, title, section, start FROM toc WHERE book = ?1 ORDER BY idx")?;
        let mut out: Vec<Chapter> = q
            .query_map([id], |r| {
                let start = Pos { section: r.get(2)?, offset: r.get(3)? };
                let title: String = r.get(1)?;
                let kind = if !is_side_matter(&title) {
                    Kind::Body
                } else if is_notes(&title) {
                    Kind::Notes
                } else {
                    Kind::Back
                };
                Ok(Chapter { index: 0, depth: r.get(0)?, title, start, end: last, kind })
            })?
            .collect::<Result<_, _>>()?;
        let starts: Vec<Pos> = out.iter().map(|c| c.start).collect();
        for (i, c) in out.iter_mut().enumerate() {
            c.index = i;
            c.end = starts[i + 1..].iter().copied().find(|s| *s > c.start).unwrap_or(last);
        }
        let body = out.iter().position(|c| c.kind == Kind::Body).unwrap_or(0);
        out[..body].iter_mut().filter(|c| c.kind == Kind::Back).for_each(|c| c.kind = Kind::Front);
        Ok(out)
    }

    /// Chapters as an assistant should take them: short entries such as "Part I" are joined
    /// to the chapter after them, and a book without contents is cut into even blocks.
    pub fn parts(&self, id: &str) -> Result<Vec<Part>> {
        let mut chapters = self.chapters(id)?;
        // Detailed contents list every page or two. Go only as deep as the entries stay long.
        let end = chapters.last().map(|c| c.end);
        let deepest = chapters.iter().map(|c| c.depth).max().unwrap_or(0);
        for depth in (0..deepest).rev() {
            let body: Vec<&Chapter> = chapters.iter().filter(|c| c.kind == Kind::Body).collect();
            let mut words = 0;
            for c in body.iter().filter(|c| c.start < c.end) {
                words += self.text(id, c.start, c.end)?.split_whitespace().count();
            }
            if words >= LONG_ENOUGH * body.len() {
                break;
            }
            chapters.retain(|c| c.depth <= depth);
            for i in 0..chapters.len() {
                let start = chapters[i].start;
                let next = chapters[i + 1..].iter().map(|c| c.start).find(|s| *s > start);
                chapters[i].end = next.or(end).unwrap_or(start);
            }
        }
        let mut out: Vec<Part> = vec![];
        let mut held: Vec<&Chapter> = vec![]; // Short entries waiting for a chapter.
        let part = |titles: Vec<String>, title: String, kind, start, end| -> Result<Part> {
            let text = self.text(id, start, end)?;
            let words = text.split_whitespace().count();
            Ok(Part { title, titles, kind, start, end, words, text_hash: hash(text.as_bytes()) })
        };
        for (i, c) in chapters.iter().enumerate() {
            if c.start == c.end {
                continue;
            }
            let start = held.first().map_or(c.start, |h| h.start);
            let words = self.text(id, c.start, c.end)?.split_whitespace().count();
            let follows = chapters[i + 1..].iter().find(|n| n.start >= c.end);
            if c.kind == Kind::Body && words < SHORT_PART {
                if follows.is_some_and(|n| n.kind == Kind::Body) {
                    held.push(c);
                    continue;
                }
                if let Some(last) = out.last_mut().filter(|p| p.kind == Kind::Body && p.end == start) {
                    let joined = held.drain(..).chain([c]).map(|c| c.title.clone());
                    let titles = last.titles.iter().cloned().chain(joined).collect();
                    *last = part(titles, last.title.clone(), last.kind, last.start, c.end)?;
                    continue;
                }
            }
            let titles = held.drain(..).chain([c]).map(|c| c.title.clone()).collect();
            out.push(part(titles, c.title.clone(), c.kind, start, c.end)?);
        }
        if !chapters.is_empty() {
            return Ok(out);
        }

        let (mut first, mut words) = (0, 0);
        let sections = self.sections(id)?;
        for (i, s) in sections.iter().enumerate() {
            words += self.section_text(id, i)?.split_whitespace().count();
            if words >= BLOCK_WORDS || i + 1 == sections.len() {
                let title = if first == i { format!("{}", i + 1) } else { format!("{}–{}", first + 1, i + 1) };
                let end = Pos { section: i, offset: s.len };
                out.push(part(vec![title.clone()], title, Kind::Body, Pos { section: first, offset: 0 }, end)?);
                (first, words) = (i + 1, 0);
            }
        }
        Ok(out)
    }

    /// The current chapter's title and how many characters of it are left.
    pub fn chapter_left(&self, id: &str) -> Result<Option<(String, usize)>> {
        let Some(pos) = self.position(id)? else { return Ok(None) };
        let chapters = self.chapters(id)?;
        let Some(chapter) = chapter_at(&chapters, pos) else { return Ok(None) };
        let left = len16(&self.text(id, pos, chapter.end)?);
        Ok(Some((chapter.title.clone(), left)))
    }

    pub fn section_html(&self, id: &str, section: usize) -> Result<Rendered> {
        let stored: Option<(String, String)> = self
            .db()
            .query_row(
                "SELECT d.html, s.text FROM pdf_sections d JOIN sections s USING (book, idx) WHERE d.book = ?1 AND d.idx = ?2",
                params![id, section],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((body, text)) = stored {
            let styles = vec![PDF_STYLE.to_string()];
            return Ok(Rendered { body, len: len16(&text), text, styles, ..Rendered::default() });
        }
        let path = self.section_path(id, section)?;
        let source = Epub::open(&self.file(id, "epub"))?.read_text(&path)?;
        Ok(render::render(&source, &path, &format!("{}/{id}", self.base)))
    }

    fn section_path(&self, id: &str, section: usize) -> Result<String> {
        self.db()
            .query_row("SELECT path FROM sections WHERE book = ?1 AND idx = ?2", params![id, section], |r| r.get(0))
            .context("This part of the book does not exist")
    }

    /// Where a link inside the book leads. `None` means it leaves the book.
    pub fn resolve_link(&self, id: &str, section: usize, href: &str) -> Result<Option<Pos>> {
        // The web view writes links inside a PDF as "#p<page>:<offset>".
        if let Some((page, at)) = href.strip_prefix("#p").and_then(|h| h.split_once(':')) {
            if let (Ok(page), Ok(at), true) = (page.parse(), at.parse(), self.book(id)?.format == "pdf") {
                return Ok(self.places(id)?.to_book(page, at));
            }
        }
        let from = self.section_path(id, section)?;
        let Some((path, fragment)) = render::resolve(href, &from) else { return Ok(None) };
        let target: Option<usize> = self
            .db()
            .query_row("SELECT idx FROM sections WHERE book = ?1 AND path = ?2 ORDER BY idx LIMIT 1", params![id, path], |r| r.get(0))
            .optional()?;
        let Some(section) = target else { return Ok(None) };
        let offset = match fragment {
            Some(f) => self.section_html(id, section)?.ids.get(&f).copied().unwrap_or(0),
            None => 0,
        };
        Ok(Some(Pos { section, offset }))
    }

    /// Serves `/<book id>/<path>` for the web view: images, fonts, styles and PDF files.
    /// Never serves markup, so nothing from a book can run as a page of the app.
    pub fn resource(&self, url_path: &str) -> Result<(Vec<u8>, &'static str)> {
        let url_path = percent_encoding::percent_decode_str(url_path).decode_utf8()?;
        let (id, path) = url_path.trim_start_matches('/').split_once('/').context("No such file")?;
        let book = self.book(id)?;
        if path == "__file" && book.format == "pdf" {
            return Ok((std::fs::read(self.file(id, "pdf"))?, "application/pdf"));
        }
        if path == "__cover" && book.format == "pdf" {
            return Ok((std::fs::read(self.file(id, "cover"))?, "image/jpeg"));
        }
        if let Some(name) = path.strip_prefix("__img/").filter(|n| book.format == "pdf" && is_image_name(n)) {
            return Ok((std::fs::read(self.file(id, "images").join(name))?, "image/png"));
        }
        let path = if path == "__cover" {
            self.db().query_row("SELECT COALESCE(cover, '') FROM books WHERE id = ?1", [id], |r| r.get::<_, String>(0))?
        } else {
            path.to_string()
        };
        let extension = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        let media = match extension.as_str() {
            "jpg" | "jpeg" => "image/jpeg",
            "png" => "image/png",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "avif" => "image/avif",
            "svg" => "image/svg+xml",
            "css" => "text/css",
            "otf" => "font/otf",
            "ttf" => "font/ttf",
            "woff" => "font/woff",
            "woff2" => "font/woff2",
            _ => bail!("No such file"),
        };
        Ok((Epub::open(&self.file(id, "epub"))?.read(&path)?, media))
    }

    /// The stored text of a section, which offsets count in.
    pub fn section_text(&self, id: &str, section: usize) -> Result<String> {
        self.db()
            .query_row("SELECT text FROM sections WHERE book = ?1 AND idx = ?2", params![id, section], |r| r.get(0))
            .context("This part of the book does not exist")
    }

    /// The paragraph or the like around a place. Where that cannot be told, the line.
    pub fn block_around(&self, id: &str, section: usize, offset: usize) -> Result<(usize, usize)> {
        let text = self.section_text(id, section)?;
        if let Ok(html) = self.section_html(id, section) {
            // A book that is about to be read again can differ from its file for a moment.
            if html.text == text {
                return Ok(render::block_around(&html.body, offset));
            }
        }
        let at = text::byte_at(&text, offset);
        let start = text[..at].rfind(['\n', '\t']).map_or(0, |i| i + 1);
        let end = text[at..].find(['\n', '\t']).map_or(text.len(), |i| at + i);
        Ok((len16(&text[..start]), len16(&text[..end])))
    }

    /// The text between two places, across sections, with words that a printed line split put
    /// together again. It is for reading; do not count offsets in it.
    pub fn text(&self, id: &str, from: Pos, to: Pos) -> Result<String> {
        let db = self.db();
        let mut q = db.prepare(
            "SELECT idx, text FROM sections WHERE book = ?1 AND idx BETWEEN ?2 AND ?3 ORDER BY idx",
        )?;
        let mut rows = q.query(params![id, from.section, to.section])?;
        let mut out = String::new();
        while let Some(r) = rows.next()? {
            let (idx, text): (usize, String) = (r.get(0)?, r.get(1)?);
            let start = if idx == from.section { from.offset } else { 0 };
            let end = if idx == to.section { to.offset } else { usize::MAX };
            next_page(&mut out);
            out.push_str(slice16(&text, start, end));
        }
        Ok(text::join_lines(&out))
    }

    /// The same text for an assistant, with `[Image: …]` where an image has a description.
    pub fn text_with_images(&self, id: &str, from: Pos, to: Pos) -> Result<String> {
        let db = self.db();
        let mut q = db.prepare(
            "SELECT idx, text, images FROM sections WHERE book = ?1 AND idx BETWEEN ?2 AND ?3 ORDER BY idx",
        )?;
        let mut rows = q.query(params![id, from.section, to.section])?;
        let mut out = String::new();
        while let Some(r) = rows.next()? {
            let (idx, text): (usize, String) = (r.get(0)?, r.get(1)?);
            let images: Vec<(usize, String)> = serde_json::from_str(&r.get::<_, String>(2)?)?;
            let mut at = if idx == from.section { from.offset } else { 0 };
            let end = if idx == to.section { to.offset } else { usize::MAX };
            let first = at;
            next_page(&mut out);
            for (offset, alt) in images.iter().filter(|(o, _)| *o >= first && *o < end) {
                out.push_str(slice16(&text, at, *offset));
                out.push_str(&format!("[Image: {alt}]"));
                at = *offset;
            }
            out.push_str(slice16(&text, at, end));
        }
        Ok(text::join_lines(&out))
    }

    /// Finds a quote between two places, ignoring case, spacing and punctuation.
    /// The result is a section with offsets, ready for [`Core::add_highlight`].
    pub fn find_quote(&self, id: &str, from: Pos, to: Pos, quote: &str) -> Result<Option<(usize, usize, usize)>> {
        let count = self.sections(id)?.len();
        for section in from.section..count.min(to.section + 1) {
            let text = self.section_text(id, section)?;
            let start = if section == from.section { from.offset } else { 0 };
            let end = if section == to.section { to.offset } else { usize::MAX };
            if let Some((a, b)) = find_loose(slice16(&text, start, end), quote) {
                return Ok(Some((section, start + a, start + b)));
            }
        }
        Ok(None)
    }

    pub fn search(&self, id: &str, query: &str, scope: Scope, limit: usize) -> Result<Vec<Hit>> {
        let words: Vec<String> = query.split_whitespace().map(word_pattern).collect();
        if words.is_empty() {
            return Ok(vec![]);
        }
        let pattern = words.join(r"\s+");
        let pattern = regex::RegexBuilder::new(&pattern).case_insensitive(true).build()?;
        let chapters = self.chapters(id)?;
        let count = self.sections(id)?.len();
        let ranges = self.read_ranges(id)?;
        let mut hits = vec![];
        for section in 0..count {
            let text = self.section_text(id, section)?;
            for m in pattern.find_iter(&text) {
                let start = len16(&text[..m.start()]);
                let end = start + len16(m.as_str());
                let read = ranges.iter().any(|&(s, a, b)| s == section && a <= start && end <= b);
                if (scope == Scope::Read && !read) || (scope == Scope::Unread && read) {
                    continue;
                }
                hits.push(Hit {
                    section,
                    start,
                    end,
                    before: tidy_edges(slice16(&text, start.saturating_sub(50), start)),
                    exact: tidy(m.as_str()),
                    after: tidy_edges(slice16(&text, end, end + 70)),
                    chapter: chapter_at(&chapters, Pos { section, offset: start }).map(|c| c.title.clone()),
                });
                if hits.len() == limit {
                    return Ok(hits);
                }
            }
        }
        Ok(hits)
    }

    // ---- Reading -----------------------------------------------------------------------

    pub fn position(&self, id: &str) -> Result<Option<Pos>> {
        let db = self.db();
        let row = db.query_row("SELECT section, start FROM positions WHERE book = ?1", [id], |r| {
            Ok(Pos { section: r.get(0)?, offset: r.get(1)? })
        });
        Ok(row.optional()?)
    }

    pub fn set_position(&self, id: &str, pos: Pos) -> Result<()> {
        let text = self.section_text(id, pos.section)?;
        let context = slice16(&text, pos.offset, pos.offset + POSITION_CONTEXT);
        self.db().execute(
            "INSERT OR REPLACE INTO positions (book, section, start, context, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, pos.section, pos.offset, context, now()],
        )?;
        Ok(())
    }

    /// Reports that a stretch of text was on screen for a while. It counts as read only if
    /// that was long enough, so flipping through pages does not. Returns whether it counted.
    pub fn record_reading(&self, id: &str, section: usize, start: usize, end: usize, ms: u64) -> Result<bool> {
        let text = self.section_text(id, section)?;
        let words = slice16(&text, start, end).split_whitespace().count();
        let end = end.min(len16(&text));
        if start >= end || ms < (words * 60_000 / SKIM_WPM).max(700) as u64 {
            return Ok(false);
        }
        let mut db = self.db();
        let tx = db.transaction()?;
        // Join every stored range that touches the new one.
        let (from, to): (Option<usize>, Option<usize>) = tx.query_row(
            "SELECT MIN(start), MAX(end) FROM read_ranges
             WHERE book = ?1 AND section = ?2 AND start <= ?4 + 2 AND end + 2 >= ?3",
            params![id, section, start, end],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let from = from.map_or(start, |f| f.min(start));
        let to = to.map_or(end, |t| t.max(end));
        tx.execute(
            "DELETE FROM read_ranges WHERE book = ?1 AND section = ?2 AND start >= ?3 AND end <= ?4",
            params![id, section, from, to],
        )?;
        tx.execute("INSERT INTO read_ranges VALUES (?1, ?2, ?3, ?4)", params![id, section, from, to])?;
        tx.commit()?;
        Ok(true)
    }

    /// Marks everything up to a place as read, for when the reader knows the book already.
    pub fn mark_read(&self, id: &str, to: Pos) -> Result<()> {
        let sections = self.sections(id)?;
        let mut db = self.db();
        let tx = db.transaction()?;
        for (i, s) in sections.iter().enumerate().take(to.section + 1) {
            let mut end = if i == to.section { to.offset.min(s.len) } else { s.len };
            // Keep whatever was already read past this place.
            let past: Option<usize> = tx.query_row(
                "SELECT MAX(end) FROM read_ranges WHERE book = ?1 AND section = ?2 AND start <= ?3",
                params![id, i, end],
                |r| r.get(0),
            )?;
            end = end.max(past.unwrap_or(0));
            tx.execute("DELETE FROM read_ranges WHERE book = ?1 AND section = ?2 AND start <= ?3", params![id, i, end])?;
            if end > 0 {
                tx.execute("INSERT INTO read_ranges VALUES (?1, ?2, 0, ?3)", params![id, i, end])?;
            }
        }
        Ok(tx.commit()?)
    }

    /// `(section, start, end)` of everything read so far, in reading order.
    pub fn read_ranges(&self, id: &str) -> Result<Vec<(usize, usize, usize)>> {
        let db = self.db();
        let mut q = db.prepare("SELECT section, start, end FROM read_ranges WHERE book = ?1 ORDER BY section, start")?;
        let rows = q.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Share of the text between two places that has been read, from 0 to 1.
    pub fn read_share(&self, id: &str, from: Pos, to: Pos) -> Result<f64> {
        let sections = self.sections(id)?;
        let window = |section: usize| {
            let start = if section == from.section { from.offset } else { 0 };
            let end = if section == to.section { to.offset } else { sections[section].len };
            (start, end)
        };
        let last = to.section.min(sections.len().saturating_sub(1));
        let total: usize = (from.section..=last).map(window).map(|(a, b)| b.saturating_sub(a)).sum();
        let read: usize = self
            .read_ranges(id)?
            .into_iter()
            .filter(|(s, ..)| (from.section..=last).contains(s))
            .map(|(s, a, b)| {
                let (start, end) = window(s);
                b.min(end).saturating_sub(a.max(start))
            })
            .sum();
        Ok(if total == 0 { 0.0 } else { read as f64 / total as f64 })
    }

    // ---- Highlights --------------------------------------------------------------------

    pub fn add_highlight(&self, id: &str, section: usize, start: usize, end: usize, color: &str, note: &str) -> Result<Highlight> {
        let text = self.section_text(id, section)?;
        let (start, end) = trim_range(&text, start, end);
        if start == end {
            bail!("There is no text to highlight here");
        }
        let existing: Option<String> = self
            .db()
            .query_row(
                "SELECT id FROM highlights WHERE book = ?1 AND section = ?2 AND start = ?3 AND end = ?4 AND color NOT LIKE 'page%'",
                params![id, section, start, end],
                |r| r.get(0),
            )
            .optional()?;
        // Any number of notes can stand beside one line of the page.
        if let Some(hid) = existing.filter(|_| !on_page(color)) {
            // A comment on a highlighted passage does not take its colour away.
            return self.update_highlight(&hid, (color != BARE).then_some(color), (!note.is_empty()).then_some(note));
        }
        let quote = Quote::capture(&text, start, end);
        let hid = uuid::Uuid::new_v4().to_string();
        self.db().execute(
            "INSERT INTO highlights VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![hid, id, section, start, end, quote.exact, quote.prefix, quote.suffix, color, note, now()],
        )?;
        self.highlight(&hid)
    }

    pub fn update_highlight(&self, hid: &str, color: Option<&str>, note: Option<&str>) -> Result<Highlight> {
        self.db().execute(
            "UPDATE highlights SET color = COALESCE(?2, color), note = COALESCE(?3, note) WHERE id = ?1",
            params![hid, color, note],
        )?;
        self.highlight(hid)
    }

    pub fn delete_highlight(&self, hid: &str) -> Result<()> {
        self.db().execute("DELETE FROM highlights WHERE id = ?1", [hid])?;
        Ok(())
    }

    pub fn highlight(&self, hid: &str) -> Result<Highlight> {
        self.query_highlights("h.id = ?1", [hid])?.pop().context("This highlight no longer exists")
    }

    /// Highlights of one book, or of all books, in book order. `query` searches text and notes.
    pub fn highlights(&self, book: Option<&str>, query: &str) -> Result<Vec<Highlight>> {
        let all = self.query_highlights("?1 IS NULL OR h.book = ?1", [book])?;
        // SQLite only lowercases ASCII, and Russian needs more than that.
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        Ok(all
            .into_iter()
            .filter(|h| {
                // `==` stands around words that the reader highlighted in the note.
                let hay = format!("{} {} {}", h.text, h.note.replace("==", ""), h.book_title).to_lowercase();
                words.iter().all(|w| hay.contains(w))
            })
            .collect())
    }

    /// Highlights as a Markdown document, grouped by book and chapter.
    pub fn highlights_markdown(&self, book: Option<&str>) -> Result<String> {
        let mut out = String::new();
        let (mut in_book, mut in_chapter) = (String::new(), None);
        for h in self.highlights(book, "")? {
            if h.book != in_book {
                let author = self.book(&h.book)?.author;
                let by = if author.is_empty() { String::new() } else { format!("\n\n{author}") };
                out.push_str(&format!("# {}{by}\n\n", h.book_title));
                (in_book, in_chapter) = (h.book.clone(), None);
            }
            if h.chapter != in_chapter {
                if let Some(title) = &h.chapter {
                    out.push_str(&format!("## {title}\n\n"));
                }
                in_chapter = h.chapter.clone();
            }
            if !h.text.is_empty() {
                out.push_str(&format!("> {}\n\n", h.text));
            }
            if !h.note.is_empty() {
                out.push_str(&format!("{}\n\n", h.note));
            }
        }
        Ok(out)
    }

    fn query_highlights(&self, filter: &str, args: impl rusqlite::Params) -> Result<Vec<Highlight>> {
        let db = self.db();
        let mut q = db.prepare(&format!(
            "SELECT h.id, h.book, b.title, h.section, h.start, h.end, h.exact, h.color, h.note, h.created_at,
                (SELECT t.title FROM toc t WHERE t.book = h.book AND (t.section, t.start) <= (h.section, h.start)
                 ORDER BY t.section DESC, t.start DESC, t.idx DESC LIMIT 1)
             FROM highlights h JOIN books b ON b.id = h.book
             WHERE b.removed = 0 AND ({filter})
             ORDER BY b.title, h.book, h.section, h.start"
        ))?;
        let rows = q.query_map(args, |r: &Row| {
            let color: String = r.get(7)?;
            Ok(Highlight {
                id: r.get(0)?,
                book: r.get(1)?,
                book_title: r.get(2)?,
                section: r.get(3)?,
                start: r.get(4)?,
                end: r.get(5)?,
                text: if on_page(&color) { String::new() } else { tidy(&r.get::<_, String>(6)?) },
                color,
                note: r.get(8)?,
                created_at: r.get(9)?,
                chapter: r.get(10)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    // ---- Settings ----------------------------------------------------------------------

    pub fn setting(&self, key: &str) -> Result<Option<serde_json::Value>> {
        let raw: Option<String> = self
            .db()
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
            .optional()?;
        Ok(raw.map(|s| serde_json::from_str(&s)).transpose()?)
    }

    pub fn set_setting(&self, key: &str, value: &serde_json::Value) -> Result<()> {
        self.db().execute("INSERT OR REPLACE INTO settings VALUES (?1, ?2)", params![key, value.to_string()])?;
        Ok(())
    }
}

/// How a PDF looks as a book. The rest comes from the reader, as for an EPUB.
const PDF_STYLE: &str = "
p { margin: 0; text-indent: 1.5em; }
:is(h1, h2, h3, h4, figure, table, blockquote, pre, .center, .caption) + p { text-indent: 0; }
h1 { font-size: 1.7em; margin: 0 0 1em; }
h2 { font-size: 1.35em; margin: 1.6em 0 .7em; }
h3 { font-size: 1.12em; margin: 1.4em 0 .5em; }
h4 { font-size: 1em; margin: 1.2em 0 .4em; }
h1 + h2, h2 + h3, h3 + h4 { margin-top: 0; }
.center { text-align: center; text-indent: 0; }
p.item { padding-left: 1.5em; text-indent: -1.5em; margin: .35em 0; }
p.note { font-size: .84em; margin: .9em 0; padding-left: 1em; border-left: 2px solid; border-color: color-mix(in srgb, currentColor 25%, transparent); text-indent: 0; }
p.note + p.note { margin-top: -.4em; }
blockquote { margin: 1em 1.5em; }
figure { margin: 1.4em 0 .6em; text-align: center; }
p.caption { font-size: .84em; text-align: center; text-indent: 0; margin: 0 0 1.4em; }
table { border-collapse: collapse; margin: 1.2em 0; font-size: .86em; }
td { padding: .35em .7em .35em 0; vertical-align: top; border-bottom: 1px solid color-mix(in srgb, currentColor 20%, transparent); }
pre { margin: 1em 0; }
sup { font-size: .7em; line-height: 0; }
u { text-decoration: underline; text-decoration-thickness: .13em; text-underline-offset: .2em; text-decoration-color: color-mix(in srgb, #e0b400 75%, transparent); }
";

/// Names that the web view gives to pictures from PDF pages, such as "12-1.png".
fn is_image_name(name: &str) -> bool {
    name.strip_suffix(".png").is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '-'))
}

/// The entry a place belongs to: the last one that starts at or before it.
pub fn chapter_at(chapters: &[Chapter], pos: Pos) -> Option<&Chapter> {
    chapters.iter().filter(|c| c.start <= pos).max_by_key(|c| (c.start, c.index))
}

fn is_notes(title: &str) -> bool {
    let title = title.to_lowercase();
    ["note", "index", "bibliograph", "reference", "source", "works cited", "примечани", "сноск", "указател", "литератур", "библиограф", "источник"]
        .iter()
        .any(|w| title.contains(w))
}

pub fn hash(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// Recognises parts nobody reads front to back, by their usual English and Russian titles.
fn is_side_matter(title: &str) -> bool {
    static TITLES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?ix)^\W*(
            (front\s|back\s)?cover | (half[\s-]?)?title(\s?page)? | copyright.* | (table\sof\s)?contents | dedication
            | (end|foot)?notes | notes\s(on|and)\s(sources|references|further).* | a?\s?note\son\s(the\s)?(sources|type).*
            | (subject\s|name\s|general\s)?index | (selected\s)?bibliography | references | works\scited | sources
            | acknowledge?ments? | about\sthe\s(authors?|publisher|translator) | (also|other\s(books|titles|works))(\sby.*)?
            | further\sreading | glossary | (illustration|image|photo|text|picture)?\s?(credits|permissions)
            | discover\smore | praise\sfor.* | newsletter.*
            | обложка | титул(ьный\sлист)? | (содержание|оглавление) | посвящение | примечания | сноски | комментарии
            | (предметный\s|именной\s|алфавитный\s)?указатель | (список\sлитературы|литература|библиография|источники)
            | благодарност[иь] | об\sавтор(е|ах) | глоссарий | выходные\sданные
            )\W*$",
        )
        .unwrap()
    });
    TITLES.is_match(title)
}

/// Matches a word as books print it: curly quotes, "е" for "ё", and hyphens at line ends.
fn word_pattern(word: &str) -> String {
    let letter = |c: char| match c {
        '\'' | '’' => "['’]".to_string(),
        '"' | '“' | '”' | '«' | '»' | '„' => "[\"“”«»„]".to_string(),
        'е' | 'ё' | 'Е' | 'Ё' => "[её]".to_string(),
        '-' | '‑' => r"[-\u{2010}\u{2011}]\s*".to_string(),
        c => regex::escape(&c.to_string()),
    };
    word.chars().map(letter).collect::<Vec<_>>().join(r"(?:\u{AD}\s*)?")
}

/// Keeps the last word of a page apart from the first of the next.
fn next_page(out: &mut String) {
    if !out.is_empty() && !out.ends_with(char::is_whitespace) {
        out.push('\n');
    }
}

/// Collapses whitespace but keeps a single space at the ends, where a match touches a word.
fn tidy_edges(s: &str) -> String {
    let mut out = tidy(s);
    if s.starts_with(char::is_whitespace) {
        out.insert(0, ' ');
    }
    if s.ends_with(char::is_whitespace) && !out.ends_with(' ') {
        out.push(' ');
    }
    out
}

fn index_epub(epub: &mut Epub) -> Index {
    let spine = epub.spine.clone();
    // A missing or broken file becomes an empty section, so the rest stays readable.
    let mut rendered: Vec<Rendered> = spine
        .iter()
        .map(|p| epub.read_text(p).map(|s| render::render(&s, p, "")).unwrap_or_default())
        .collect();
    let mut toc: Vec<(usize, String, Pos)> = epub
        .toc()
        .into_iter()
        .filter_map(|t| {
            let section = spine.iter().position(|p| *p == t.path)?;
            let offset = t.fragment.and_then(|f| rendered[section].ids.get(&f).copied()).unwrap_or(0);
            Some((t.depth, t.title, Pos { section, offset }))
        })
        .collect();
    if toc.is_empty() {
        toc = rendered
            .iter()
            .enumerate()
            .filter_map(|(section, r)| Some((0, r.heading.clone()?, Pos { section, offset: 0 })))
            .collect();
    }
    let sections = spine
        .into_iter()
        .zip(rendered.drain(..))
        .map(|(path, r)| IndexedSection { path, text: r.text, images: r.images })
        .collect();
    Index { sections, toc }
}

fn write_index(tx: &Transaction, id: &str, index: &Index) -> Result<()> {
    tx.execute("DELETE FROM sections WHERE book = ?1", [id])?;
    tx.execute("DELETE FROM toc WHERE book = ?1", [id])?;
    for (i, IndexedSection { path, text, images }) in index.sections.iter().enumerate() {
        // A file can hold several entries; the one at its middle speaks for it.
        let len = len16(text);
        let middle = Pos { section: i, offset: len / 2 };
        let entry = index.toc.iter().filter(|t| t.2 <= middle).max_by_key(|t| t.2);
        let main = !entry.is_some_and(|t| is_side_matter(&t.1));
        tx.execute("INSERT INTO sections VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)", params![id, i, path, len, text, serde_json::to_string(images)?, main])?;
    }
    for (i, (depth, title, pos)) in index.toc.iter().enumerate() {
        tx.execute("INSERT INTO toc VALUES (?1, ?2, ?3, ?4, ?5, ?6)", params![id, i, depth, title, pos.section, pos.offset])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::is_side_matter;

    #[test]
    fn tells_side_matter_from_chapters() {
        for t in ["Notes", "INDEX", "A Note on Sources and Methods", "About the Author", "Other Titles", "Also by Debra Fine", "Примечания", "Copyright © 2024"] {
            assert!(is_side_matter(t), "{t}");
        }
        for t in ["Afterword", "Notes from Underground", "Chapter 2: Index Funds", "Prologue", "Введение", "Sources of Power"] {
            assert!(!is_side_matter(t), "{t}");
        }
    }
}
