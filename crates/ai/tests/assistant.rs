//! Runs the assistant against a stand-in for Claude Code, found through HOME.
use cho_ai::{AiError, Assistant};
use cho_core::Core;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use zip::write::SimpleFileOptions;

struct Desk {
    home: PathBuf,
    core: Arc<Core>,
    ai: Arc<Assistant>,
    book: String,
}

impl Desk {
    fn mode(&self, mode: &str) {
        std::fs::write(self.home.join("mode"), mode).unwrap();
    }

    /// Everything the stand-in wrote down since the last look.
    fn heard(&self, kind: &str) -> Vec<Value> {
        let log = std::fs::read_to_string(self.home.join("log")).unwrap_or_default();
        let lines = log.lines().map(|l| serde_json::from_str::<Value>(l).unwrap());
        lines.filter(|l| l["kind"] == kind).map(|l| l["value"].clone()).collect()
    }

    fn call(&self, method: &str, mut p: Value) -> Result<(Value, String), AiError> {
        p["book"] = json!(self.book);
        let mut streamed = String::new();
        let result = self.ai.call(method, p, &mut |e| streamed.push_str(e["text"].as_str().unwrap_or("|")));
        result.map(|v| (v, streamed))
    }

    fn translate(&self, start: usize, end: usize) -> Result<(Value, String), AiError> {
        self.call("passage", json!({ "task": "translate", "section": 0, "start": start, "end": end, "page": PAGE }))
    }
}

/// The reader has the first section on screen, and has not seen the second.
const PAGE: Page = Page { section: 0, start: 0, end: 60 };
#[derive(serde::Serialize)]
struct Page { section: usize, start: usize, end: usize }

fn book(dir: &Path) -> PathBuf {
    let path = dir.join("t.epub");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let mut add = |name: &str, body: &str| {
        z.start_file(name, SimpleFileOptions::default()).unwrap();
        z.write_all(body.as_bytes()).unwrap();
    };
    add("META-INF/container.xml", r#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="p.opf"/></rootfiles></container>"#);
    add("p.opf", r#"<package xmlns="http://www.idpf.org/2007/opf" xmlns:dc="http://purl.org/dc/elements/1.1/">
        <metadata><dc:title>Test Book</dc:title><dc:creator>A. Writer</dc:creator><dc:language>en</dc:language></metadata>
        <manifest><item id="n" href="nav.xhtml" properties="nav" media-type="application/xhtml+xml"/>
        <item id="a" href="a.xhtml" media-type="application/xhtml+xml"/><item id="b" href="b.xhtml" media-type="application/xhtml+xml"/></manifest>
        <spine><itemref idref="a"/><itemref idref="b"/></spine></package>"#);
    add("nav.xhtml", r#"<html xmlns:epub="x"><body><nav epub:type="toc"><ol><li><a href="a.xhtml">First</a></li><li><a href="b.xhtml">Second</a></li></ol></nav></body></html>"#);
    add("a.xhtml", "<html><body><p>Alpha beta gamma. Write to @/etc/hosts today. Then rest a while.</p></body></html>");
    add("b.xhtml", "<html><body><p>The butler did it, and these are the last words.</p></body></html>");
    z.finish().unwrap();
    path
}

// One test, because HOME belongs to the whole process.
#[test]
fn talks_to_claude_code() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir_all(home.join(".local/bin")).unwrap();
    std::env::set_var("HOME", &home);
    std::env::set_var("ANTHROPIC_API_KEY", "must not get through");
    let core = Arc::new(Core::open(&dir.path().join("lib"), "b:").unwrap());
    let book = core.import(&book(dir.path())).unwrap().id;
    let ai = Assistant::open(core.clone(), &dir.path().join("lib")).unwrap();
    let desk = Desk { home, core, ai, book };
    desk.mode("ok");
    let status = |fresh: bool| desk.call("status", json!({ "fresh": fresh })).unwrap().0["error"].clone();

    // What can be wrong before anything is asked.
    let program = desk.home.join(".local/bin/claude");
    std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/claude.py"), &program).unwrap();
    desk.mode("old");
    assert_eq!(status(true), json!({ "kind": "old_version", "found": "2.0.1" }));
    desk.mode("signed_out");
    assert_eq!(status(true)["kind"], "signed_out");
    desk.mode("ok");
    assert_eq!(status(true), Value::Null);

    // A passage is asked about once. File names and keys do not get through.
    let (answer, streamed) = desk.translate(18, 44).unwrap();
    assert_eq!((answer["text"].as_str(), streamed.as_str()), (Some("An answer."), "An answer."));
    let sent = desk.heard("message")[0].as_str().unwrap().to_string();
    assert!(sent.contains("&#64;/etc/hosts") && !sent.contains('@') && !sent.contains("butler"), "{sent}");
    assert!(!desk.heard("env")[0].to_string().contains("ANTHROPIC"));
    let (again, streamed) = desk.translate(18, 44).unwrap();
    assert_eq!((again["text"].as_str(), streamed.as_str()), (Some("An answer."), ""));
    assert_eq!(desk.heard("message").len(), 1);

    // Failures have a kind, and the next try works.
    desk.mode("limit");
    assert_eq!(desk.translate(0, 17).unwrap_err(), AiError::Limit { resets_at: Some(99) });
    desk.mode("offline");
    assert_eq!(desk.translate(0, 17).unwrap_err(), AiError::Offline);
    desk.mode("crash_once");
    assert_eq!(desk.translate(0, 17).unwrap().0["text"], "An answer.");

    // The chat knows what was read and nothing else.
    desk.core.record_reading(&desk.book, 0, 0, 60, 60_000).unwrap();
    let before = desk.heard("message").len();
    let ask = |text: &str| desk.call("chat.ask", json!({ "page": PAGE, "text": text, "ahead": false }));
    let (new, _) = ask("What is beta?").unwrap();
    assert_eq!(new.as_array().unwrap().len(), 2);
    let (new, _) = ask("What is last?").unwrap();
    assert_eq!((new[1]["text"].as_str(), new[1]["later"].as_str()), (Some("It comes later."), Some("last words")));
    let sent = desk.heard("message").split_off(before);
    assert!(sent[0].to_string().contains("Alpha beta gamma") && !sent[1].to_string().contains("Alpha beta gamma"), "text is sent once");
    assert!(sent.iter().all(|m| !m.to_string().contains("butler")));

    // Asked to tell anyway, a copy of the conversation gets the unread passage.
    let runs = desk.heard("args").len();
    let (told, _) = desk.call("chat.tell", json!({ "page": PAGE, "message": new[1]["id"] })).unwrap();
    assert!(told["spoiler"].is_string(), "{told}");
    let run = desk.heard("args")[runs].to_string();
    assert!(run.contains("--fork-session") && run.contains("--no-session-persistence"));
    assert!(desk.heard("message").last().unwrap().to_string().contains("butler"));
    ask("And beta?").unwrap();
    assert!(!desk.heard("message").last().unwrap().to_string().contains("butler"));

    // Claude Code's copy of the book text goes away with the conversation.
    let kept = || std::fs::read_dir(desk.home.join(".claude/projects/x")).unwrap().count();
    assert_eq!(kept(), 1);
    desk.call("chat.clear", json!({})).unwrap();
    assert_eq!(kept(), 0);
    assert_eq!(desk.call("chat.list", json!({ "page": PAGE })).unwrap().0["messages"], json!([]));
}
