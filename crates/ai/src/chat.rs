//! Talking about the book without giving away what the reader has not reached.
//!
//! The conversation only ever receives text the reader has seen. An answer from further ahead is
//! made in a copy of the conversation, so the original never learns it.

use crate::claude::Stop;
use crate::prompts::{self, esc};
use crate::provider::{lock, AiError, Done, Keep, Provider, Result, Spec, Talk};
use crate::reading::{self, Page, Range};
use crate::store::{Chat, Message, Quote};
use crate::{Assistant, Out};
use cho_core::store::{chapter_at, hash, Kind};
use cho_core::text::tidy;
use cho_core::Pos;
use serde::Deserialize;
use serde_json::{json, Value};

/// A conversation this large starts over from the messages we keep.
const MOST_TOKENS: u64 = 200_000;
/// Characters of book text a conversation starts with. Older chapters beyond it are summarised.
const MOST_TEXT: usize = 330_000;
/// The same with an API key, where the reader pays for each start of a conversation.
const MOST_TEXT_PAID: usize = 150_000;
const PASSAGES: usize = 14_000;

#[derive(Deserialize)]
pub struct Ask {
    book: String,
    page: Page,
    text: String,
    quote: Option<QuoteAt>,
    /// The line beside a comment that the reader wrote on the page, about no passage.
    beside: Option<QuoteAt>,
    /// What cho said about the passage before, such as a translation or its own comment.
    about: Option<String>,
    /// The text is the reader's own comment on the passage or the page, and they want to know what cho thinks of it.
    #[serde(default)]
    comment: bool,
    /// Asked in the small card, where every answer is short.
    #[serde(default)]
    small: bool,
    /// The chapter whose question the reader answers. `about` is the question.
    thought: Option<usize>,
    /// The reader lifted the spoiler limit.
    #[serde(default)]
    ahead: bool,
}

#[derive(Deserialize)]
struct QuoteAt {
    section: usize,
    start: usize,
    end: usize,
}

#[derive(Debug, PartialEq)]
enum Mark {
    Later(String),
    Spoil(String),
}

/// Splits the hidden mark off an answer.
fn split_mark(text: &str) -> (&str, Option<Mark>) {
    let Some(at) = ["[[later", "[[spoil"].iter().filter_map(|m| text.find(m)).min() else {
        return (text.trim(), None);
    };
    let mark = &text[at..];
    let words = mark.split_once(':').map_or("", |(_, w)| w.split("]]").next().unwrap_or("")).trim().to_string();
    (text[..at].trim(), Some(if mark.starts_with("[[later") { Mark::Later(words) } else { Mark::Spoil(words) }))
}

/// How much of a growing answer can be shown without showing the start of a mark.
fn showable(text: &str) -> usize {
    ["[[later", "[[spoil"]
        .iter()
        .map(|m| match text.find(m) {
            Some(at) => at,
            None => (1..m.len()).rev().find(|n| text.ends_with(&m[..*n])).map_or(text.len(), |n| text.len() - n),
        })
        .min()
        .unwrap_or(text.len())
}

/// Passes text on as it arrives, holding marks back.
fn relay<'a>(out: Out<'a>) -> impl FnMut(&str) + 'a {
    let (mut all, mut shown) = (String::new(), 0);
    move |text| {
        all.push_str(text);
        let until = showable(&all);
        if until > shown {
            out(json!({ "text": all[shown..until] }));
            shown = until;
        }
    }
}

fn from_reader(text: &str, quote: Option<Quote>) -> Message {
    Message { id: 0, who: "reader".into(), text: text.into(), quote, later: None, spoiler: None }
}

fn from_cho(text: &str) -> Message {
    Message { id: 0, who: "cho".into(), text: text.into(), quote: None, later: None, spoiler: None }
}

impl Assistant {
    pub(crate) fn chat_list(&self, book: &str, page: Page) -> Result<Value> {
        self.store.chat(book)?;
        let parts = self.parts(book)?;
        let empty = parts.iter().all(|p| p.words == 0);
        let (knows, gaps) = if empty {
            ("This PDF holds pictures of pages, not text, so cho cannot read it".to_string(), false)
        } else {
            reading::knowledge(&self.core, book, &parts, page)?
        };
        Ok(json!({ "messages": self.store.messages(book)?, "knows": knows, "gaps": gaps }))
    }

    /// Answers a question. Returns the new messages: the question, the answer, and an answer
    /// from further ahead if the reader asked for one.
    pub(crate) fn ask(&self, ask: &Ask, stop: &Stop, out: Out) -> Result<Vec<Message>> {
        let book = ask.book.as_str();
        let quote = ask.quote.as_ref().map(|q| self.quoted(book, q)).transpose()?;
        let thought = match (ask.thought, &ask.about) {
            (Some(index), Some(question)) => Some((self.part(book, index)?.text_hash, question)),
            _ => None,
        };
        // Kept before cho replies, so that it is not lost when there is no connection.
        if let Some((hash, question)) = &thought {
            self.store.save_thought(book, hash, question, ask.text.trim())?;
        }
        let slot = self.slot(&format!("chat:{book}"));
        let mut talk = lock(&slot);
        let mut chat = self.current_chat(book)?;
        let seen = reading::seen(&self.core, book, ask.page)?;
        let memory = self.memory_text(book)?;
        let told = if memory.is_empty() { String::new() } else { hash(memory.as_bytes()) };

        if told.is_empty() && !self.store.told(book)?.is_empty() {
            // The memories were switched off or deleted while an answer was under way.
            self.drop_session(&mut chat);
        }

        let mut again = false;
        let done = loop {
            if talk.as_mut().is_some_and(|t| !t.alive()) || chat.session.is_none() {
                *talk = None;
            }
            let message = self.message(ask, quote.as_ref(), &chat, &seen, if chat.session.is_none() || self.store.told(book)? != told { &memory } else { "" })?;
            let open = match talk.as_mut() {
                Some(open) => open,
                None => talk.insert(self.open_chat(chat.session.as_deref(), false)?),
            };
            let result = open.turn(&message, stop, &mut relay(out));
            match result {
                Ok(done) => break done,
                Err(e) => {
                    *talk = None;
                    if again || !matches!(e, AiError::Ended { .. }) {
                        return Err(e);
                    }
                    // Start over from our own copy of the conversation.
                    again = true;
                    self.drop_session(&mut chat);
                    out(json!({ "reset": true }));
                }
            }
        };

        self.remember(book, &mut chat, &seen, &done)?;
        self.store.set_told(book, if chat.session.is_some() { &told } else { "" })?;
        if chat.session.is_none() {
            *talk = None;
        }
        drop(talk);

        let (text, mark) = split_mark(&done.text);
        let mut new = vec![];
        if let Some((hash, question)) = &thought {
            new.push(self.store.add_message(book, chat.chat, from_cho(question))?);
            if !text.is_empty() {
                self.store.save_reply(book, hash, question, text)?;
            }
        }
        new.push(self.store.add_message(book, chat.chat, from_reader(&ask.text, quote))?);
        let marked = mark.is_some();
        let (words, follow) = match mark {
            Some(Mark::Spoil(words)) => (words, true),
            Some(Mark::Later(words)) => (words, ask.ahead),
            None => (String::new(), false),
        };
        let words = if words.is_empty() { ask.text.clone() } else { words };
        if !text.is_empty() {
            let answer = Message { later: (marked && !follow).then(|| words.clone()), ..from_cho(text) };
            new.push(self.store.add_message(book, chat.chat, answer)?);
        }
        if follow && !stop.pressed() {
            if !text.is_empty() {
                out(json!({ "next": true }));
            }
            new.push(self.spoiler(book, ask.page, &ask.text, &words, ask.small, stop, out)?);
        }
        Ok(new)
    }

    /// The reader pressed "Tell me anyway" under an answer.
    pub(crate) fn tell(&self, book: &str, page: Page, id: i64, small: bool, stop: &Stop, out: Out) -> Result<Message> {
        let words = self.store.message(id)?.later.unwrap_or_default();
        let messages = self.store.messages(book)?;
        let question = messages.iter().rev().find(|m| m.id < id && m.who == "reader").map(|m| m.text.clone()).unwrap_or_default();
        let answer = self.spoiler(book, page, &question, &words, small, stop, out)?;
        self.store.answered_later(id)?;
        Ok(answer)
    }

    pub(crate) fn clear_chat(&self, book: &str) -> Result<()> {
        self.end_chat_session(book)?;
        let mut chat = self.store.chat(book)?;
        chat.chat += 1;
        Ok(self.store.save_chat(book, &chat)?)
    }

    /// Ends the conversation with Claude and deletes its copy of the book text. Our own copy of
    /// the messages stays, and the next question starts a new conversation from it.
    pub(crate) fn end_chat_session(&self, book: &str) -> Result<()> {
        let slot = self.slot(&format!("chat:{book}"));
        *lock(&slot) = None;
        let mut chat = self.store.chat(book)?;
        self.drop_session(&mut chat);
        Ok(self.store.save_chat(book, &chat)?)
    }

    /// The chat, without a conversation that cannot go on, such as one with the other provider.
    fn current_chat(&self, book: &str) -> Result<Chat> {
        let mut chat = self.store.chat(book)?;
        let lost = match &chat.session {
            Some(id) => !self.can_resume(id)?,
            None => false,
        };
        if lost {
            self.drop_session(&mut chat);
            self.store.save_chat(book, &chat)?;
        }
        Ok(chat)
    }

    fn drop_session(&self, chat: &mut Chat) {
        if let Some(old) = chat.session.take() {
            self.forget_session(&old);
        }
        chat.sent.clear();
        chat.highlights.clear();
    }

    fn open_chat(&self, resume: Option<&str>, copy: bool) -> Result<Talk> {
        let model = self.settings()?.model;
        let keep = if copy { Keep::Open } else { Keep::Resumable };
        self.connect(&Spec { model: &model, effort: "low", system: prompts::CHAT, schema: None, resume, fork: copy, keep })
    }

    fn remember(&self, book: &str, chat: &mut Chat, seen: &[Range], done: &Done) -> Result<()> {
        if done.session.is_none() || done.tokens > MOST_TOKENS {
            chat.session = chat.session.take().or(done.session.clone());
            self.drop_session(chat);
        } else {
            chat.session = done.session.clone();
            chat.sent = seen.to_vec();
            chat.highlights = self.core.highlights(Some(book), "")?.into_iter().map(|h| h.id).collect();
        }
        Ok(self.store.save_chat(book, chat)?)
    }

    fn quoted(&self, book: &str, q: &QuoteAt) -> Result<Quote> {
        let at = |offset| Pos { section: q.section, offset };
        let text = tidy(&self.core.text(book, at(q.start), at(q.end))?);
        Ok(Quote { section: q.section, start: q.start, end: q.end, text })
    }

    /// Writes the question with whatever the conversation does not know yet.
    fn message(&self, ask: &Ask, quote: Option<&Quote>, chat: &Chat, seen: &[Range], memory: &str) -> Result<String> {
        let book = ask.book.as_str();
        let fresh = chat.session.is_none();
        let chapters = self.core.chapters(book)?;
        let mut m = String::new();
        let mut tag = |name: &str, body: &str| {
            if !body.is_empty() {
                m.push_str(&format!("<{name}>\n{body}\n</{name}>\n"));
            }
        };
        if fresh {
            let info = self.core.book(book)?;
            tag("book", &format!("{}, {}", esc(&info.title), esc(&info.author)));
            let titles: Vec<String> = chapters.iter().filter(|c| c.kind != Kind::Notes).map(|c| esc(&tidy(&c.title))).collect();
            tag("contents", &titles.join("\n"));
            self.start(ask, quote, seen, &mut tag)?;
        } else {
            tag("read_more", &reading::write_out(&self.core, book, &chapters, &reading::without(seen, &chat.sent))?);
        }
        let highlights: Vec<String> = self
            .core
            .highlights(Some(book), "")?
            .iter()
            .filter(|h| !chat.highlights.contains(&h.id))
            .map(|h| {
                let note = if h.note.is_empty() { String::new() } else { format!(" | the reader's note: {}", esc(&h.note)) };
                let text = if h.text.is_empty() { "(on the page, about no single passage)".into() } else { esc(&h.text) };
                format!("[{}] {text}{note}", esc(h.chapter.as_deref().unwrap_or("")))
            })
            .collect();
        tag("highlights", &highlights.join("\n"));
        if !memory.is_empty() {
            tag("memory", &format!("{}\n{memory}", prompts::MEMORY));
        }
        if let Some(c) = chapter_at(&chapters, ask.page.last()) {
            let share = self.core.text(book, c.start, ask.page.last())?.len() * 100 / self.core.text(book, c.start, c.end)?.len().max(1);
            tag("position", &format!("{}, {share}%", esc(&tidy(&c.title))));
        } else {
            tag("position", "in the book");
        }
        if let Some(q) = quote {
            tag("selection", &esc(&q.text));
        }
        let about = if ask.thought.is_some() { "your_question" } else { "earlier_answer" };
        tag(about, &esc(ask.about.as_deref().unwrap_or("")));
        if ask.thought.is_some() {
            tag("task", prompts::THOUGHT);
        }
        if ask.comment {
            if let Some(line) = &ask.beside {
                tag("beside", &esc(&self.quoted(book, line)?.text));
            }
            tag("task", &prompts::opinion(quote.is_some()));
        }
        if ask.thought.is_none() && !ask.comment {
            tag("length", if ask.small { prompts::SMALL } else { prompts::BRIEF });
        }
        m.push('\n');
        m.push_str(&esc(ask.text.trim()));
        Ok(m)
    }

    /// The text read so far, for the first message of a conversation.
    fn start(&self, ask: &Ask, quote: Option<&Quote>, seen: &[Range], tag: &mut dyn FnMut(&str, &str)) -> Result<()> {
        let book = ask.book.as_str();
        let chapters = self.core.chapters(book)?;
        let parts = self.parts(book)?;

        // The newest chapters fit first. Older ones that do not are left as their main points.
        let most = match self.settings()?.provider {
            Provider::ClaudeCode => MOST_TEXT,
            Provider::Api => MOST_TEXT_PAID,
        };
        let mut room = most;
        let cut = seen.iter().rposition(|r| {
            let size = r.2 - r.1;
            let over = size > room;
            room = room.saturating_sub(size);
            over
        });
        let (old, new) = seen.split_at(cut.map_or(0, |i| i + 1));
        // A single file can hold the whole book, so its end is kept rather than nothing.
        let (old, new) = match (new, old.last()) {
            ([], Some(&(section, start, end))) if end - start > most => {
                let mut head = old[..old.len() - 1].to_vec();
                head.push((section, start, end - most));
                (head, vec![(section, end - most, end)])
            }
            _ => (old.to_vec(), new.to_vec()),
        };
        if !old.is_empty() {
            let query = format!("{} {}", ask.text, quote.map_or("", |q| &q.text));
            let found = reading::find(&self.core, book, &parts, &old, &query, PASSAGES)?;
            let found: Vec<String> = found.iter().map(|p| format!("[{}] {}", esc(&parts[p.part].title), esc(&p.text))).collect();
            tag("read_long_ago", "The reader has read the chapters before the text below. They are too long to send. <summaries> and <passages> hold what is known of them.");
            tag("passages", &found.join("\n"));
        }
        tag("read", &reading::write_out(&self.core, book, &chapters, &new)?);

        let mut summaries = vec![];
        for p in parts.iter().filter(|p| p.kind == Kind::Body && p.end <= ask.page.last()) {
            if let Some(ready) = self.store.prepared(book, &p.text_hash)? {
                let points: Vec<String> = ready.points.iter().map(|p| format!("- {}{}", if p.basis == "reader_view" { "(the reader's own view) " } else { "" }, esc(&p.text))).collect();
                summaries.push(format!("[{}]\n{}", esc(&p.title), points.join("\n")));
            }
        }
        tag("summaries", &summaries.join("\n"));

        // Answers from further ahead must not come back into the conversation.
        let messages = self.store.messages(book)?;
        let said: Vec<String> = messages
            .iter()
            .filter(|m| m.spoiler.is_none())
            .map(|m| format!("{}: {}", m.who, esc(&m.text)))
            .collect();
        tag("earlier_conversation", &said[said.len().saturating_sub(30)..].join("\n"));
        Ok(())
    }

    /// Answers one question from unread text, in a copy of the conversation.
    fn spoiler(&self, book: &str, page: Page, question: &str, words: &str, small: bool, stop: &Stop, out: Out) -> Result<Message> {
        let parts = self.parts(book)?;
        let sections = self.core.sections(book)?;
        let whole: Vec<Range> = sections.iter().enumerate().map(|(i, s)| (i, 0, s.len)).filter(|r| r.2 > 0).collect();
        let unread = reading::without(&whole, &reading::seen(&self.core, book, page)?);
        let found = reading::find(&self.core, book, &parts, &unread, &format!("{words} {question}"), PASSAGES)?;
        let best = found.first().map(|p| tidy(&parts[p.part].title));

        let mut m = String::from("<spoilers allowed=\"this question\"/>\n");
        let messages = self.store.messages(book)?;
        let told: Vec<String> = messages.iter().filter(|m| m.spoiler.is_some()).map(|m| esc(&m.text)).collect();
        if !told.is_empty() {
            m.push_str(&format!("<already_told>\n{}\n</already_told>\n", told[told.len().saturating_sub(3)..].join("\n")));
        }
        let mut ordered: Vec<_> = found.iter().collect();
        ordered.sort_by_key(|p| p.part);
        for p in ordered {
            m.push_str(&format!("<passages>\n[{}]\n{}</passages>\n", esc(&tidy(&parts[p.part].title)), esc(&p.text)));
        }
        m.push_str(&format!("<length>\n{}\n</length>\n", if small { prompts::SMALL } else { prompts::BRIEF }));
        m.push_str(&format!("\nAnswer this question, using the passages. If they do not answer it, say that you did not find it in the rest of the book. {}", esc(question)));

        let chat = self.current_chat(book)?;
        if chat.session.is_none() {
            m = format!("<book>{}</book>\n{m}", esc(&self.core.book(book)?.title));
        }
        let done = self.open_chat(chat.session.as_deref(), chat.session.is_some())?.turn(&m, stop, &mut relay(out))?;
        if chat.session.is_none() {
            // Without a conversation to copy, this was a new one. It holds a spoiler.
            if let Some(id) = &done.session {
                self.forget_session(id);
            }
        }
        let label = best.map_or("From further ahead".to_string(), |title| format!("From “{title}”, ahead of you"));
        let answer = Message { spoiler: Some(label), ..from_cho(split_mark(&done.text).0) };
        Ok(self.store.add_message(book, chat.chat, answer)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_marks_off() {
        assert_eq!(split_mark("Yes. a[[1]]"), ("Yes. a[[1]]", None));
        assert_eq!(split_mark("Later.\n[[later: loop, cue]]"), ("Later.", Some(Mark::Later("loop, cue".into()))));
        assert_eq!(split_mark("[[spoil]]"), ("", Some(Mark::Spoil(String::new()))));
    }

    #[test]
    fn never_shows_part_of_a_mark() {
        let mut shown = String::new();
        let mut out = |v: Value| shown.push_str(v["text"].as_str().unwrap());
        let mut on = relay(&mut out);
        for piece in ["It comes ", "x[[1]] later.", "\n", "[", "[la", "ter: cue", "]]"] {
            on(piece);
        }
        drop(on);
        assert_eq!(shown, "It comes x[[1]] later.\n");
    }
}
