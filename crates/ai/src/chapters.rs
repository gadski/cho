//! Main points, quiz and the charm's comments, prepared once for each chapter.

use crate::claude::Stop;
use crate::provider::{lock, AiError, Keep, Result, Spec};
use crate::prompts::{self, esc, PREP_VERSION};
use crate::reading::Page;
use crate::store::Point;
use crate::Assistant;
use cho_core::store::{Kind, Part};
use cho_core::Pos;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Preparation starts when this share of a chapter has been read.
const START_AT: f64 = 0.1;
/// Chapters outside these sizes, in words, are not prepared.
const WORDS: std::ops::RangeInclusive<usize> = 300..=40_000;
/// After a failure the app tries by itself again only after this long.
const RETRY: Duration = Duration::from_secs(600);
/// The charm speaks up only for comments at least this good.
const WORTH_SAYING: i64 = 7;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Edit {
    op: String,
    id: String,
    claim: String,
    basis: String,
}

#[derive(Deserialize)]
pub struct Said {
    who: String,
    text: String,
}

fn apply(points: &[Point], edits: &[Edit]) -> Vec<Point> {
    let mut out = points.to_vec();
    let mut number = points.iter().filter_map(|p| p.id[1..].parse::<usize>().ok()).max().unwrap_or(0);
    for e in edits {
        let at = out.iter().position(|p| p.id == e.id);
        match (e.op.as_str(), at) {
            ("replace", Some(i)) => {
                let p = &mut out[i];
                p.original.get_or_insert(p.text.clone());
                p.text = e.claim.clone();
            }
            ("remove", Some(i)) => {
                out.remove(i);
            }
            ("add", at) => {
                number += 1;
                let new = Point { id: format!("p{number}"), text: e.claim.clone(), basis: e.basis.clone(), at: None, original: None };
                out.insert(at.map_or(out.len(), |i| i + 1), new);
            }
            _ => {}
        }
    }
    out
}

impl Assistant {
    /// Called as the reader turns pages. Starts the preparation of a chapter when it is time, and
    /// returns the comments whose sentence is on this page.
    pub(crate) fn follow(self: &Arc<Self>, book: &str, page: Page) -> Result<Value> {
        let _ = self.follow_memory(book, page).map_err(|e| eprintln!("The memories were not updated: {e:?}"));
        let parts = self.parts(book)?;
        let Some((index, part)) = parts.iter().enumerate().rfind(|(_, p)| p.start <= page.last()).filter(|(_, p)| p.kind == Kind::Body) else {
            return Ok(json!({ "part": null, "status": "none", "moments": [] }));
        };
        let settings = self.settings()?;
        let mut status = self.state(book, part)?;
        // Without contents a book is cut at arbitrary places, which make no good summary.
        let whole = !self.core.chapters(book)?.is_empty();
        if status == "none" && whole && settings.prepare && WORDS.contains(&part.words) && self.core.read_share(book, part.start, part.end)? >= START_AT {
            let waiting = lock(&self.failed).get(&part.text_hash).is_some_and(|(_, at)| at.elapsed() < RETRY);
            if !waiting {
                self.prepare(book, index)?;
                status = "preparing";
            }
        }
        let mut moments = vec![];
        if status == "ready" && settings.charm {
            let shown = self.store.moments_shown(book, &part.text_hash)?;
            let most = if self.store.moments_ignored()? { 1 } else { 2 };
            let ready = self.store.prepared(book, &part.text_hash)?;
            let all = ready.map(|r| r.material["moments"].clone()).unwrap_or_default();
            for (i, m) in all.as_array().into_iter().flatten().enumerate() {
                let Ok((section, start, end)) = serde_json::from_value::<(usize, usize, usize)>(m["at"].clone()) else { continue };
                let here = section == page.section && start >= page.start && end <= page.end;
                if here && shown.len() < most && !shown.contains(&i) && m["value"].as_i64() >= Some(WORTH_SAYING) {
                    let text = self.core.text(book, Pos { section, offset: start }, Pos { section, offset: end })?;
                    moments.push(json!({ "index": i, "section": section, "start": start, "end": end, "text": text, "comment": m["comment"], "ask": m["ask"] == true }));
                }
            }
        }
        Ok(json!({ "part": index, "status": status, "moments": moments }))
    }

    fn state(&self, book: &str, part: &Part) -> Result<&'static str> {
        Ok(if self.store.prepared(book, &part.text_hash)?.is_some() {
            "ready"
        } else if lock(&self.preparing).contains(&part.text_hash) {
            "preparing"
        } else {
            "none"
        })
    }

    /// The chapters whose main points and quiz can be opened at once.
    pub(crate) fn ready(&self, book: &str) -> Result<Vec<usize>> {
        let done = self.store.prepared_chapters(book)?;
        Ok(self.parts(book)?.iter().enumerate().filter(|(_, p)| done.contains(&p.text_hash)).map(|(i, _)| i).collect())
    }

    pub(crate) fn chapter(&self, book: &str, index: usize) -> Result<Value> {
        let part = self.part(book, index)?;
        let mut out = json!({ "part": index, "title": part.title, "status": self.state(book, &part)? });
        if let Some(ready) = self.store.prepared(book, &part.text_hash)? {
            out["points"] = json!(ready.points);
            out["canUndo"] = json!(ready.can_undo);
            out["quiz"] = ready.material["quiz"].clone();
            out["open"] = ready.material["open"].clone();
            out["thoughts"] = self.thoughts(book, &part, &ready.material)?;
        } else if out["status"] == "none" {
            out["error"] = json!(lock(&self.failed).get(&part.text_hash).map(|(e, _)| e.clone()));
        }
        Ok(out)
    }

    /// Starts preparing in the background, unless it is done or under way.
    pub(crate) fn prepare(self: &Arc<Self>, book: &str, index: usize) -> Result<()> {
        let part = self.part(book, index)?;
        if self.store.prepared(book, &part.text_hash)?.is_some() || !lock(&self.preparing).insert(part.text_hash.clone()) {
            return Ok(());
        }
        lock(&self.failed).remove(&part.text_hash);
        let (this, book) = (self.clone(), book.to_string());
        std::thread::spawn(move || {
            // A panic must not leave the chapter "preparing" for ever.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| this.make(&book, &part)))
                .unwrap_or_else(|_| Err(AiError::other("The preparation broke off")));
            if let Err(e) = result {
                lock(&this.failed).insert(part.text_hash.clone(), (e, Instant::now()));
            }
            lock(&this.preparing).remove(&part.text_hash);
        });
        Ok(())
    }

    /// The questions about the reader's own thoughts, with the answers so far. Those that cho asked in the
    /// margin follow, once they are answered. Null for a chapter that was prepared without questions.
    fn thoughts(&self, book: &str, part: &Part, material: &Value) -> Result<Value> {
        let Some(asked) = material["thoughts"].as_array() else { return Ok(Value::Null) };
        let said = self.store.chapter_thoughts(book, &part.text_hash)?;
        let with = |question: &Value, at: &Value| {
            let said = said.iter().find(|t| t.question == *question);
            json!({ "question": question, "at": at, "answer": said.map(|t| &t.answer), "reply": said.and_then(|t| t.reply.as_ref()) })
        };
        let mut out: Vec<Value> = asked.iter().map(|q| with(&q["question"], &q["at"])).collect();
        for m in material["moments"].as_array().into_iter().flatten() {
            if said.iter().any(|t| t.question == m["comment"]) {
                out.push(with(&m["comment"], &m["at"]));
            }
        }
        Ok(json!(out))
    }

    /// Finds questions for a chapter that an older cho prepared.
    pub(crate) fn ask_thoughts(&self, book: &str, index: usize, stop: &Stop) -> Result<Value> {
        let part = self.part(book, index)?;
        let (mut found, _) = self.once(prompts::ASK_THOUGHTS, &prompts::thoughts_schema(), "low", &self.chapter_text(book, &part)?, stop)?;
        self.check(book, &part, &mut found)?;
        if found["thoughts"].as_array().is_none_or(|t| t.is_empty()) {
            return Err(AiError::other("cho did not find a good question"));
        }
        self.store.add_questions(book, &part.text_hash, &found["thoughts"])?;
        self.chapter(book, index)
    }

    fn chapter_text(&self, book: &str, part: &Part) -> Result<String> {
        Ok(format!("<chapter title=\"{}\">\n{}\n</chapter>\n", esc(&part.title).replace('"', "'"), esc(&self.core.text_with_images(book, part.start, part.end)?)))
    }

    fn make(&self, book: &str, part: &Part) -> Result<()> {
        let info = self.core.book(book)?;
        let saved: Vec<String> = self
            .core
            .highlights(Some(book), "")?
            .iter()
            .filter(|h| !h.text.is_empty() && (h.section, h.start) < (part.start.section, part.start.offset))
            .map(|h| format!("[{}] {}", esc(h.chapter.as_deref().unwrap_or("")), esc(&h.text)))
            .collect();
        let saved = saved[saved.len().saturating_sub(40)..].join("\n");
        let memory = match self.memory_text(book)? {
            m if m.is_empty() => m,
            m => format!("<memory>\n{}\n{m}\n</memory>\n", prompts::MEMORY_IN_COMMENTS),
        };
        let message = format!(
            "<book>{}, {}</book>\n<highlights>\n{saved}\n</highlights>\n{memory}{}",
            esc(&info.title), esc(&info.author), self.chapter_text(book, part)?,
        );
        let stop = Stop::default();
        for last in [false, true] {
            let (mut material, model) = self.once(prompts::PREPARE, &prompts::prepare_schema(), "medium", &message, &stop)?;
            let points = self.check(book, part, &mut material)?;
            let enough = material["quiz"].as_array().is_some_and(|q| q.len() >= 3) && !points.is_empty();
            if enough || (last && !points.is_empty()) {
                self.store.save_prepared(book, &part.text_hash, PREP_VERSION, &model, &material, &points)?;
                return Ok(());
            }
        }
        Err(AiError::other("The main points did not come out right"))
    }

    /// Finds every quote in the chapter and drops questions and comments that cannot be trusted.
    fn check(&self, book: &str, part: &Part, material: &mut Value) -> Result<Vec<Point>> {
        let find = |quote: &Value| self.core.find_quote(book, part.start, part.end, quote.as_str().unwrap_or_default());
        let mut points = vec![];
        for (i, p) in material["points"].as_array().into_iter().flatten().enumerate() {
            let text = p["claim"].as_str().unwrap_or_default().trim().to_string();
            if !text.is_empty() {
                points.push(Point { id: format!("p{}", i + 1), text, basis: "text".into(), at: find(&p["quote"])?, original: None });
            }
        }
        for (list, quote) in [("quiz", "quote"), ("moments", "after_quote"), ("thoughts", "quote")] {
            let mut kept = vec![];
            for item in material[list].as_array().into_iter().flatten() {
                let options = item["options"].as_array();
                let sound = options.is_none_or(|o| o.len() >= 3 && o.iter().filter(|o| o["correct"] == true).count() == 1);
                if let (true, Some(at)) = (sound, find(&item[quote])?) {
                    let mut item = item.clone();
                    item["at"] = json!(at);
                    kept.push(item);
                }
            }
            material[list] = json!(kept);
        }
        let at = find(&material["open"]["quote"])?;
        material["open"]["at"] = json!(at);
        Ok(points)
    }

    // ---- Main points -------------------------------------------------------------------

    fn points(&self, book: &str, part: &Part) -> Result<Vec<Point>> {
        self.store.prepared(book, &part.text_hash)?.map(|r| r.points).ok_or_else(|| AiError::other("This chapter has not been prepared"))
    }

    /// The reader's own wording. An empty text removes the point.
    pub(crate) fn edit_point(&self, book: &str, index: usize, id: &str, text: &str) -> Result<Value> {
        let part = self.part(book, index)?;
        let old = self.points(book, &part)?;
        let mut new = old.clone();
        let text = text.trim();
        if text.is_empty() {
            new.retain(|p| p.id != id);
        } else if let Some(p) = new.iter_mut().find(|p| p.id == id && p.text != text) {
            if p.basis != "reader_view" {
                p.original.get_or_insert(p.text.clone());
                p.basis = "edited".into();
            }
            p.text = text.to_string();
        }
        if new != old {
            self.store.change_points(book, &part.text_hash, &new)?;
        }
        self.chapter(book, index)
    }

    /// Discusses one point. Nothing changes until the reader accepts the edits it returns.
    pub(crate) fn debate(&self, book: &str, index: usize, id: &str, text: &str, said: Vec<Said>, stop: &Stop) -> Result<Value> {
        let part = self.part(book, index)?;
        let points = self.points(book, &part)?;
        let slot = self.slot(&format!("debate:{}", part.text_hash));
        let mut talk = lock(&slot);
        let mut again = false;
        let done = loop {
            let mut m = String::new();
            if talk.as_mut().is_none_or(|t| !t.alive()) {
                let model = self.settings()?.model;
                let schema = prompts::debate_schema();
                *talk = Some(self.connect(&Spec {
                    model: &model, effort: "low", system: prompts::DEBATE,
                    schema: Some(&schema), resume: None, fork: false, keep: Keep::Open,
                })?);
                m.push_str(&self.chapter_text(book, &part)?);
                let said: Vec<String> = said.iter().map(|s| format!("{}: {}", esc(&s.who), esc(&s.text))).collect();
                m.push_str(&format!("<earlier>\n{}\n</earlier>\n", said.join("\n")));
            }
            let list: Vec<String> = points.iter().map(|p| format!("{} ({}): {}", p.id, p.basis, esc(&p.text))).collect();
            m.push_str(&format!("<points>\n{}\n</points>\n<about>{}</about>\n\n{}", list.join("\n"), esc(id), esc(text)));
            match talk.as_mut().unwrap().turn(&m, stop, &mut |_| {}) {
                Ok(done) => break done,
                Err(e) => {
                    *talk = None;
                    if again || !matches!(e, AiError::Ended { .. }) {
                        return Err(e);
                    }
                    again = true;
                }
            }
        };
        let answer = done.json.ok_or_else(|| AiError::other("The answer had no usable content"))?;
        let mut edits: Vec<Edit> = serde_json::from_value(answer["edits"].clone()).unwrap_or_default();
        edits.retain(|e| points.iter().any(|p| p.id == e.id) && (e.op == "remove" || !e.claim.trim().is_empty()));
        Ok(json!({ "reply": answer["reply"], "edits": edits }))
    }

    pub(crate) fn accept(&self, book: &str, index: usize, edits: Vec<Edit>) -> Result<Value> {
        let part = self.part(book, index)?;
        self.store.change_points(book, &part.text_hash, &apply(&self.points(book, &part)?, &edits))?;
        self.chapter(book, index)
    }

    pub(crate) fn undo(&self, book: &str, index: usize) -> Result<Value> {
        self.store.undo_points(book, &self.part(book, index)?.text_hash)?;
        self.chapter(book, index)
    }

    // ---- Quiz --------------------------------------------------------------------------

    pub(crate) fn grade(&self, book: &str, index: usize, answer: &str, stop: &Stop) -> Result<Value> {
        let part = self.part(book, index)?;
        let ready = self.store.prepared(book, &part.text_hash)?.ok_or_else(|| AiError::other("This chapter has not been prepared"))?;
        let open = &ready.material["open"];
        let question = open["question"].as_str().unwrap_or_default();
        let ideas: Vec<String> = open["ideas"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|i| format!("- {}", esc(i))).collect();
        let message = format!("<question>{}</question>\n<expected>\n{}\n</expected>\n<answer>\n{}\n</answer>", esc(question), ideas.join("\n"), esc(answer));
        let (result, _) = self.once(prompts::GRADE, &prompts::grade_schema(), "low", &message, stop)?;
        self.store.save_quiz_answer(book, &part.text_hash, question, answer, result["verdict"].as_str().unwrap_or("partly"))?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(id: &str, text: &str) -> Point {
        Point { id: id.into(), text: text.into(), basis: "text".into(), at: None, original: None }
    }

    fn edit(op: &str, id: &str, claim: &str, basis: &str) -> Edit {
        Edit { op: op.into(), id: id.into(), claim: claim.into(), basis: basis.into() }
    }

    #[test]
    fn a_view_stands_under_the_authors_claim() {
        let points = [point("p1", "One."), point("p2", "Two.")];
        let new = apply(&points, &[edit("add", "p1", "I doubt it.", "reader_view"), edit("replace", "p2", "Two, mostly.", "text"), edit("remove", "p9", "", "text")]);
        let texts: Vec<_> = new.iter().map(|p| (p.id.as_str(), p.text.as_str(), p.basis.as_str())).collect();
        assert_eq!(texts, [("p1", "One.", "text"), ("p3", "I doubt it.", "reader_view"), ("p2", "Two, mostly.", "text")]);
        assert_eq!(new[2].original.as_deref(), Some("Two."));
    }
}
