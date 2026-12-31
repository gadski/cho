//! The assistant: explains and translates passages, talks about the book, prepares chapters.
//!
//! Everything goes through [`Assistant::call`], which hands over text while it arrives and
//! returns the finished result. `docs/ARCHITECTURE.md` lists the methods.

mod api;
mod chapters;
mod chat;
mod claude;
pub mod dictionary;
pub mod keys;
mod memory;
mod prompts;
mod provider;
mod reading;
mod repair;
mod store;
mod words;

pub use provider::{AiError, Provider};

use api::Api;
use claude::{Claude, Stop};
use keys::Keys;
use provider::{lock, Done, Keep, Result, Spec, Talk};
use cho_core::store::Part;
use cho_core::{Core, Pos};
use prompts::esc;
use reading::Page;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use store::{Quote, Store, Word};

/// Receives `{"text": …}` while an answer is written, `{"reset": true}` when it starts again
/// from the beginning, and `{"next": true}` when a second answer follows the first.
pub type Out<'a> = &'a mut dyn FnMut(Value);

type Slot = Arc<Mutex<Option<Talk>>>;

const SETTINGS: &str = "assistant";
/// Processes that nobody talked to for this long are closed. Chats are resumed from disk.
const IDLE: Duration = Duration::from_secs(600);
/// The passage process forgets what it said after this many requests.
const PASSAGE_TURNS: u32 = 20;
const LONGEST_PASSAGE: usize = 8000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub provider: Provider,
    pub model: String,
    pub translate_to: String,
    pub explain_in: String,
    /// Whether the charm shows itself and its comments.
    pub charm: bool,
    /// Whether chapters are prepared without being asked.
    pub prepare: bool,
    /// Whether cho remembers the reader across books. Only the reader switches this on.
    pub memory: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            provider: Provider::default(),
            model: "claude-opus-5-6".into(),
            translate_to: "Russian".into(),
            explain_in: "the language of the book".into(),
            charm: true,
            prepare: true,
            memory: false,
        }
    }
}

pub struct Assistant {
    core: Arc<Core>,
    store: Store,
    claude: Arc<Claude>,
    api: Arc<Api>,
    /// Running conversations: `passage`, `chat:<book>` and `debate:<chapter hash>`.
    talks: Mutex<HashMap<String, Slot>>,
    /// Requests that can be stopped, by the id the web view gave them.
    jobs: Mutex<HashMap<String, Arc<Stop>>>,
    parts: Mutex<HashMap<String, Arc<Vec<Part>>>>,
    preparing: Mutex<HashSet<String>>,
    failed: Mutex<HashMap<String, (AiError, Instant)>>,
    /// Whether the vocabulary has the words from before it existed.
    words_ready: Mutex<bool>,
    /// Whether new notes are being looked at for the memories.
    remembering: AtomicBool,
    /// Grows when the reader changes the memories, so that nothing made from the old ones is kept.
    memory_version: AtomicU64,
    /// Held while memories change.
    memory_writing: Mutex<()>,
}

fn arg<T: DeserializeOwned>(params: &Value, name: &str) -> Result<T> {
    serde_json::from_value(params[name].clone()).map_err(|e| AiError::other(format!("Bad value for {name}: {e}")))
}

impl Assistant {
    /// `dir` is the library's folder. `CHO_API_URL` points at a stand-in for the API on this
    /// computer. Any other address is ignored, because the key would go there.
    pub fn open(core: Arc<Core>, dir: &Path, keys: Box<dyn Keys>) -> anyhow::Result<Arc<Self>> {
        let url = std::env::var("CHO_API_URL").ok().filter(|u| u.starts_with("http://127.0.0.1:") && !u.contains('@'));
        let this = Arc::new(Assistant {
            core,
            store: Store::open(dir)?,
            claude: Arc::new(Claude::new(dir.join("claude"))),
            api: Arc::new(Api::new(url.unwrap_or_else(|| api::URL.into()), keys)),
            talks: Mutex::default(),
            jobs: Mutex::default(),
            parts: Mutex::default(),
            preparing: Mutex::default(),
            failed: Mutex::default(),
            words_ready: Mutex::default(),
            remembering: AtomicBool::default(),
            memory_version: AtomicU64::default(),
            memory_writing: Mutex::default(),
        });
        let weak = Arc::downgrade(&this);
        let moving = weak.clone();
        this.core.on_moved(move |book, moves| {
            let Some(this) = moving.upgrade() else { return };
            lock(&this.parts).remove(book);
            let chapters = this.parts(book).map(|p| p.iter().map(|p| (p.start, p.end, p.text_hash.clone())).collect());
            let _still = lock(&this.words_ready); // Old words must not be saved with old places meanwhile.
            if let Err(e) = chapters.and_then(|c: Vec<_>| Ok(this.store.move_places(book, moves, &c)?)) {
                eprintln!("The assistant could not follow the changed text of a book: {e:?}");
            }
        });
        std::thread::spawn(move || {
            if let Some(this) = weak.upgrade() {
                let _ = this.ready_words().map_err(|e| eprintln!("The old words are not in the vocabulary yet: {e:?}"));
            }
            while let Some(this) = weak.upgrade() {
                this.close_idle();
                drop(this);
                std::thread::sleep(Duration::from_secs(60));
            }
        });
        Ok(this)
    }

    pub fn call(self: &Arc<Self>, method: &str, p: Value, out: Out) -> Result<Value> {
        let id = arg::<Option<String>>(&p, "job")?;
        let stop = Arc::new(Stop::default());
        if let Some(id) = &id {
            lock(&self.jobs).insert(id.clone(), stop.clone());
        }
        let result = self.dispatch(method, &p, &stop, out);
        if let Some(id) = &id {
            lock(&self.jobs).remove(id);
        }
        result
    }

    fn dispatch(self: &Arc<Self>, method: &str, p: &Value, stop: &Stop, out: Out) -> Result<Value> {
        let book = || arg::<String>(p, "book");
        Ok(match method {
            "status" => {
                let settings = self.settings()?;
                let fresh = arg::<Option<bool>>(p, "fresh")?.unwrap_or(false);
                match settings.provider {
                    Provider::ClaudeCode => json!({ "error": self.claude.check(fresh).err(), "settings": settings, "limits": self.claude.limits() }),
                    Provider::Api => {
                        let error = if fresh { self.api.check(&settings.model).err() } else { self.api.ready().err() };
                        json!({ "error": error, "settings": settings, "keyEnd": self.api.key_end() })
                    }
                }
            }
            "settings" => json!(self.change_settings(&p["change"])?),
            // The key only ever goes in. The interface never gets it back.
            "key.set" => {
                self.api.set_key(&arg::<String>(p, "key")?, &self.settings()?.model)?;
                self.reconnect();
                Value::Null
            }
            "key.delete" => {
                self.api.delete_key()?;
                self.reconnect();
                Value::Null
            }
            "stop" => {
                if let Some(stop) = lock(&self.jobs).get(&arg::<String>(p, "id")?).cloned() {
                    stop.press();
                }
                Value::Null
            }
            "open" => {
                lock(&self.parts).remove(&book()?);
                let _ = self.finish_memories(&book()?).map_err(|e| eprintln!("The memories were not updated: {e:?}"));
                let this = self.clone();
                std::thread::spawn(move || this.warm_up());
                Value::Null
            }
            "forget" => {
                self.end_chat_session(&book()?)?;
                Value::Null
            }

            "passage" => {
                let range = (arg(p, "section")?, arg(p, "start")?, arg(p, "end")?);
                self.passage(&book()?, &arg::<String>(p, "task")?, range, arg(p, "page")?, stop, out)?
            }

            "words.define" => {
                let quote = Quote { section: arg(p, "section")?, start: arg(p, "start")?, end: arg(p, "end")?, text: String::new() };
                json!(self.define(&book()?, quote)?)
            }
            "words.list" => json!(self.words(None, &arg::<Option<String>>(p, "query")?.unwrap_or_default())?),
            "words.remove" => {
                self.store.show_word(&arg::<String>(p, "id")?, false)?;
                Value::Null
            }
            "words.restore" => {
                self.store.show_word(&arg::<String>(p, "id")?, true)?;
                Value::Null
            }
            "words.export" => json!(self.export_words(arg::<Option<String>>(p, "book")?.as_deref(), arg(p, "format")?)?),

            "chat.list" => self.chat_list(&book()?, arg(p, "page")?)?,
            "chat.ask" => json!(self.ask(&serde_json::from_value(p.clone()).map_err(|e| AiError::other(e.to_string()))?, stop, out)?),
            "chat.tell" => json!(self.tell(&book()?, arg(p, "page")?, arg(p, "message")?, p["small"] == true, stop, out)?),
            "chat.clear" => {
                self.clear_chat(&book()?)?;
                Value::Null
            }

            "follow" => self.follow(&book()?, arg(p, "page")?)?,
            "chapter.ready" => json!(self.ready(&book()?)?),
            "chapter.get" => self.chapter(&book()?, arg(p, "part")?)?,
            "chapter.prepare" => {
                self.prepare(&book()?, arg(p, "part")?)?;
                self.chapter(&book()?, arg(p, "part")?)?
            }
            "thoughts.prepare" => self.ask_thoughts(&book()?, arg(p, "part")?, stop)?,
            "points.edit" => self.edit_point(&book()?, arg(p, "part")?, &arg::<String>(p, "id")?, &arg::<String>(p, "text")?)?,
            "points.debate" => self.debate(&book()?, arg(p, "part")?, &arg::<String>(p, "id")?, &arg::<String>(p, "text")?, arg(p, "said")?, stop)?,
            "points.accept" => self.accept(&book()?, arg(p, "part")?, arg(p, "edits")?)?,
            "points.undo" => self.undo(&book()?, arg(p, "part")?)?,
            "quiz.record" => {
                let (question, answer, verdict): (String, String, String) = (arg(p, "question")?, arg(p, "answer")?, arg(p, "verdict")?);
                self.store.save_quiz_answer(&book()?, &self.part(&book()?, arg(p, "part")?)?.text_hash, &question, &answer, &verdict)?;
                Value::Null
            }
            "memory.list" => self.memory_list()?,
            "memory.edit" => self.edit_memory(arg(p, "id")?, &arg::<String>(p, "text")?)?,
            "memory.clear" => self.clear_memory()?,
            "pdf.check" => json!(self.check_page(&book()?, arg(p, "page")?, &arg::<HashMap<usize, String>>(p, "sketches")?, stop)?),
            "quiz.grade" => self.grade(&book()?, arg(p, "part")?, &arg::<String>(p, "answer")?, stop)?,
            "moment.shown" => {
                self.store.moment_shown(&book()?, &self.part(&book()?, arg(p, "part")?)?.text_hash, arg(p, "index")?, arg(p, "opened")?)?;
                Value::Null
            }
            _ => return Err(AiError::other(format!("Unknown method {method}"))),
        })
    }

    // ---- Settings ----------------------------------------------------------------------

    pub fn settings(&self) -> Result<Settings> {
        Ok(self.core.setting(SETTINGS)?.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default())
    }

    fn change_settings(&self, change: &Value) -> Result<Settings> {
        let old = self.settings()?;
        let mut all = json!(old);
        for (k, v) in change.as_object().into_iter().flatten() {
            all[k] = v.clone();
        }
        let new: Settings = serde_json::from_value(all).map_err(|e| AiError::other(e.to_string()))?;
        let save = || Ok(self.core.set_setting(SETTINGS, &json!(new))?);
        // Switched off, conversations must lose the memories too.
        if old.memory && !new.memory { self.reader_changes_memory(save)? } else { save()? }
        if (new.provider, &new.model) != (old.provider, &old.model) {
            self.reconnect();
        }
        Ok(new)
    }

    /// Starts new conversations from here on, and tries again what failed. Running requests finish.
    fn reconnect(&self) {
        lock(&self.talks).clear();
        lock(&self.failed).clear();
    }

    // ---- Processes ---------------------------------------------------------------------

    fn slot(&self, name: &str) -> Slot {
        lock(&self.talks).entry(name.to_string()).or_default().clone()
    }

    fn close_idle(&self) {
        lock(&self.talks).retain(|_, slot| match slot.try_lock() {
            Ok(talk) => talk.as_ref().is_some_and(|t| t.idle() < IDLE),
            Err(_) => true, // In the middle of an answer.
        });
    }

    /// Starts the process for passages, so the first request does not wait for it.
    fn warm_up(&self) {
        let slot = self.slot("passage");
        let mut talk = lock(&slot);
        if talk.is_none() {
            *talk = self.open_passage().ok();
        }
    }

    fn connect(&self, spec: &Spec) -> Result<Talk> {
        Ok(match self.settings()?.provider {
            Provider::ClaudeCode => Talk::Code(self.claude.open(spec)?),
            Provider::Api => Talk::Api(self.api.open(spec)?),
        })
    }

    /// Whether a conversation can go on where it was. Claude Code keeps its own on disk.
    fn can_resume(&self, session: &str) -> Result<bool> {
        Ok(match self.settings()?.provider {
            Provider::ClaudeCode => !Api::owns(session),
            Provider::Api => self.api.knows(session),
        })
    }

    fn forget_session(&self, session: &str) {
        match Api::owns(session) {
            true => self.api.forget(session),
            false => self.claude.forget(session),
        }
    }

    fn open_passage(&self) -> Result<Talk> {
        let model = self.settings()?.model;
        self.connect(&Spec {
            model: &model, effort: "low", system: prompts::PASSAGE,
            schema: None, resume: None, fork: false, keep: Keep::Nothing,
        })
    }

    /// One question with a JSON answer, in a process of its own.
    fn once(&self, system: &str, schema: &Value, effort: &str, text: &str, stop: &Stop) -> Result<(Value, String)> {
        let model = self.settings()?.model;
        let spec = Spec { model: &model, effort, system, schema: Some(schema), resume: None, fork: false, keep: Keep::Nothing };
        let done: Done = match self.connect(&spec)?.turn(text, stop, &mut |_| {}) {
            Err(AiError::Ended { .. }) => self.connect(&spec)?.turn(text, stop, &mut |_| {}),
            other => other,
        }?;
        Ok((done.json.ok_or_else(|| AiError::other("The answer had no usable content"))?, model))
    }

    // ---- Book --------------------------------------------------------------------------

    fn parts(&self, book: &str) -> Result<Arc<Vec<Part>>> {
        if let Some(parts) = lock(&self.parts).get(book) {
            return Ok(parts.clone());
        }
        let parts = Arc::new(self.core.parts(book)?);
        lock(&self.parts).insert(book.to_string(), parts.clone());
        Ok(parts)
    }

    fn part(&self, book: &str, index: usize) -> Result<Part> {
        self.parts(book)?.get(index).cloned().ok_or_else(|| AiError::other("This chapter does not exist"))
    }

    // ---- Passages ----------------------------------------------------------------------

    /// Explains or translates a passage. The same passage is answered from the store.
    fn passage(&self, book: &str, task: &str, (section, start, end): (usize, usize, usize), page: Page, stop: &Stop, out: Out) -> Result<Value> {
        let settings = self.settings()?;
        let language = match task {
            "translate" => settings.translate_to,
            "explain" => settings.explain_in,
            _ => return Err(AiError::other("Unknown task")),
        };
        let at = |offset| Pos { section, offset };
        let text = self.core.text(book, at(start), at(end))?.trim().to_string();
        if text.is_empty() || text.len() > LONGEST_PASSAGE {
            return Err(AiError::other(if text.is_empty() { "There is no text here" } else { "This passage is too long. Select a shorter one." }));
        }
        let quote = Quote { section, start, end, text };
        // A word means something else in another sentence, so it is kept with its sentence.
        let word = if task == "translate" { self.word_at(book, &language, &quote)? } else { None };
        let known = match &word {
            Some(word) => self.store.word_answer(&word.id)?,
            None => self.store.answer(book, task, &language, &quote.text)?,
        };
        if let Some(answer) = known {
            if let Some(word) = &word {
                self.store.show_word(&word.id, true)?;
            }
            return Ok(json!({ "text": answer, "stopped": false, "word": word.is_some() }));
        }

        let info = self.core.book(book)?;
        // Nothing past the page on screen, which the reader has not seen.
        let after = if page.section == section && end <= page.end { (end + 300).min(page.end) } else { end };
        let before = self.core.text(book, at(start.saturating_sub(600)), at(start))?;
        let after = self.core.text(book, at(end), at(after))?;
        let chapters = self.core.chapters(book)?;
        let chapter = cho_core::store::chapter_at(&chapters, at(start)).map(|c| c.title.as_str()).unwrap_or_default();
        let message = format!(
            "<book>{}, {}. Chapter: {}</book>\n<around>{}[the selection]{}</around>\n<selection>{}</selection>\n<task>{task}, in {}</task>",
            esc(&info.title), esc(&info.author), esc(chapter), esc(&before), esc(&after), esc(&quote.text), esc(&language),
        );

        let slot = self.slot("passage");
        let mut talk = lock(&slot);
        let mut again = false;
        let done = loop {
            if talk.as_mut().is_some_and(|t| !t.alive() || t.burden() >= PASSAGE_TURNS) {
                *talk = None;
            }
            let open = match talk.as_mut() {
                Some(open) => open,
                None => talk.insert(self.open_passage()?),
            };
            match open.turn(&message, stop, &mut |text| out(json!({ "text": text }))) {
                Ok(done) => break done,
                Err(e) => {
                    *talk = None;
                    if again || !matches!(e, AiError::Ended { .. }) {
                        return Err(e);
                    }
                    again = true;
                    out(json!({ "reset": true }));
                }
            }
        };
        if !done.stopped {
            let answer = done.text.trim();
            match &word {
                Some(word) => self.store.save_word(&Word { answer: answer.into(), ..word.clone() })?,
                None => self.store.save_answer(book, task, &language, &quote, answer)?,
            }
        }
        Ok(json!({ "text": done.text.trim(), "stopped": done.stopped, "word": word.is_some() && !done.stopped }))
    }
}
