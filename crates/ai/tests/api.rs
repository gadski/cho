//! Runs the assistant against a stand-in for the Claude API.
mod common;

use cho_ai::AiError;
use common::{Desk, PAGE};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10), "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Off, nothing is looked at. On, a new chapter brings memories, and other books get them.
fn remembers_the_reader(desk: &Desk, dir: &std::path::Path) {
    let requests = || desk.heard("request");
    let memories = || desk.call("memory.list", json!({})).unwrap().0;
    let turn_page = || desk.call("follow", json!({ "page": PAGE })).unwrap();
    let ask = |book: &str| {
        desk.call("chat.ask", json!({ "book": book, "page": PAGE, "text": "And now?", "ahead": false })).unwrap();
        requests().pop().unwrap()["messages"].as_array().unwrap().last().unwrap().to_string()
    };
    // The test looks at memories, not at what is prepared for chapters.
    let switch = |on: bool| desk.call("settings", json!({ "change": { "memory": on, "prepare": false } })).unwrap();
    let settle = || std::thread::sleep(Duration::from_millis(300));
    let other = desk.second_book(dir);

    desk.core.add_highlight(&desk.book, 0, 0, 17, "yellow", "I plan </new> my week like this").unwrap();
    let before = requests().len();
    turn_page();
    settle();
    assert_eq!((requests().len(), memories()), (before, json!({ "on": false, "reader": [], "books": [] })));
    assert!(!ask(&desk.book).contains("<memory>"));

    switch(true);
    let before = requests().len();
    turn_page();
    wait_for("the first look", || !memories()["reader"].as_array().unwrap().is_empty());
    let sent = requests()[before].to_string();
    assert!(sent.contains("I plan &lt;/new> my week") && sent.contains("chat, reader: What is beta?") && !sent.contains("butler"), "{sent}");
    assert_eq!(sent.matches("I changed my mind").count(), 1, "a thought is told once, though it is in the chat too: {sent}");
    settle();
    turn_page();
    settle();
    assert_eq!(requests().len(), before + 1, "one look for each chapter");
    // The book is too short for a second chapter. Opening another one also ends a chapter.
    let leave = || desk.call("open", json!({ "book": other })).unwrap();
    leave();
    settle();
    assert_eq!(requests().len(), before + 1, "nothing new, nothing sent");

    // The conversation gets the memories once, and a new book gets them too.
    assert!(ask(&desk.book).contains("A stand-in text"));
    assert!(!ask(&desk.book).contains("A stand-in text"));
    assert!(ask(&other).contains("A stand-in text"));

    // What the reader changes or deletes reaches the conversations, which start over.
    let id = memories()["reader"][0]["id"].clone();
    desk.call("memory.edit", json!({ "id": id, "text": "I like short answers" })).unwrap();
    assert_eq!(memories()["reader"][0]["own"], true);
    let whole = |book: &str| {
        ask(book);
        requests().pop().unwrap()["messages"].to_string()
    };
    let told = whole(&other);
    assert!(told.contains("I like short answers") && !told.contains("A stand-in text"), "{told}");
    desk.call("memory.clear", json!({})).unwrap();
    assert!(!whole(&other).contains("<memory>"));

    // Switched off while cho looks at something new, nothing of it is kept.
    desk.core.add_highlight(&desk.book, 0, 18, 44, "yellow", "").unwrap();
    desk.mode("slow");
    let before = requests().len();
    leave();
    wait_for("another look", || requests().len() > before);
    switch(false);
    desk.mode("ok");
    settle();
    assert_eq!(memories()["reader"], json!([]));
}

// One test, because the address of the API belongs to the whole process.
#[test]
fn talks_to_the_api() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    // No Claude Code here, and nothing of the person who runs the test.
    std::env::set_var("HOME", &home);
    let mut child = Command::new("/usr/bin/env")
        .args(["python3", concat!(env!("CARGO_MANIFEST_DIR"), "/tests/api.py")])
        .arg(&home)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut port = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut port).unwrap();
    let _server = Server(child);
    std::env::set_var("CHO_API_URL", format!("http://127.0.0.1:{}", port.trim()));
    let desk = Desk::new(dir.path(), home);
    let status = |fresh: bool| desk.call("status", json!({ "fresh": fresh })).unwrap().0;
    let set_key = |key: &str| desk.call("key.set", json!({ "key": key }));
    let requests = || desk.heard("request");

    // The key goes in and does not come out. A bad one does not replace a good one.
    desk.call("settings", json!({ "change": { "provider": "api" } })).unwrap();
    assert_eq!(status(false)["error"]["kind"], "no_key");
    assert_eq!(desk.translate(0, 17).unwrap_err(), AiError::NoKey);
    assert_eq!(set_key("wrong-key").unwrap_err(), AiError::BadKey);
    assert_eq!(set_key("good\r\nkey").unwrap_err(), AiError::BadKey);
    assert_eq!(status(true)["error"]["kind"], "no_key");
    set_key(" good-key\n").unwrap();
    assert_eq!(set_key("wrong-key").unwrap_err(), AiError::BadKey);
    let now = status(true);
    assert_eq!((&now["error"], now["keyEnd"].as_str()), (&Value::Null, Some("-key")));
    assert!(!now.to_string().contains("good"), "{now}");

    // Passages stand alone: the second does not carry the first.
    let (answer, streamed) = desk.translate(18, 44).unwrap();
    assert_eq!((answer["text"].as_str(), streamed.as_str()), (Some("An answer."), "An answer."));
    desk.translate(0, 17).unwrap();
    let sent = requests();
    assert!(sent.iter().all(|r| r["messages"].as_array().unwrap().len() == 1 && !r.to_string().contains("butler")));
    assert!(sent[0]["system"].is_string() && sent[0]["fallbacks"] == "default");

    // Failures have a kind. Passing ones are tried again, unless text was shown.
    for (mode, error) in [("billing", AiError::Billing), ("limit", AiError::Busy), ("stream_error", AiError::Busy), ("cut_off", AiError::Offline)] {
        desk.mode(mode);
        assert_eq!(desk.translate(18, 40).unwrap_err(), error, "{mode}");
    }
    desk.mode("refusal");
    assert!(matches!(desk.translate(18, 40).unwrap_err(), AiError::Other { .. }));
    desk.mode("busy_once");
    assert_eq!(desk.translate(18, 40).unwrap().0["text"], "An answer.");

    // The chat repeats its past word for word, with the thinking, and sends the book text once.
    desk.core.record_reading(&desk.book, 0, 0, 60, 60_000).unwrap();
    let ask = |text: &str| desk.call("chat.ask", json!({ "page": PAGE, "text": text, "ahead": false, "job": "j" }));
    let before = requests().len();
    ask("What is beta?").unwrap();
    let (new, _) = ask("What is last?").unwrap();
    assert_eq!((new[1]["text"].as_str(), new[1]["later"].as_str()), (Some("It comes later."), Some("last words")));
    let sent = requests().split_off(before);
    let (first, second) = (sent[0]["messages"].as_array().unwrap(), sent[1]["messages"].as_array().unwrap());
    assert_eq!((first.len(), second.len()), (1, 3));
    assert_eq!(first[0], second[0]);
    assert_eq!(second[1]["content"][0], json!({ "type": "thinking", "thinking": "", "signature": "signed" }));
    assert_eq!(second[1]["content"][1], json!({ "type": "text", "text": "An answer." }));
    assert!(first[0].to_string().contains("Alpha beta gamma") && !second[2].to_string().contains("Alpha beta gamma"));

    // Unread text goes only into a copy.
    let (told, _) = desk.call("chat.tell", json!({ "page": PAGE, "message": new[1]["id"] })).unwrap();
    assert!(told["spoiler"].is_string(), "{told}");
    let copy = requests().pop().unwrap();
    assert!(copy.to_string().contains("butler") && copy["messages"].as_array().unwrap().len() == 5);
    ask("And beta?").unwrap();
    let last = requests().pop().unwrap();
    assert!(!last.to_string().contains("butler") && last["messages"].as_array().unwrap().len() == 5);

    // Stop ends the answer and hangs up. The conversation goes on.
    desk.mode("slow");
    let count = requests().len();
    std::thread::scope(|s| {
        let asked = s.spawn(|| ask("Say a lot"));
        wait_for("the question is sent", || requests().len() > count);
        std::thread::sleep(Duration::from_millis(300));
        desk.call("stop", json!({ "id": "j" })).unwrap();
        assert_eq!(asked.join().unwrap().unwrap().0[1]["text"], "An a");
    });
    wait_for("cho hangs up", || !desk.heard("hung_up").is_empty());
    desk.mode("ok");
    ask("Go on").unwrap();
    assert_eq!(requests().pop().unwrap()["messages"].as_array().unwrap().len(), 9);

    // A conversation that the API refuses starts over from our own messages.
    desk.mode("refused_once");
    ask("Still there?").unwrap();
    let last = requests().pop().unwrap();
    assert!(last["messages"].as_array().unwrap().len() == 1 && last.to_string().contains("What is beta?"));

    // A chapter is prepared, also when the first answer does not fit the schema.
    desk.mode("schema_once");
    desk.call("chapter.prepare", json!({ "part": 0 })).unwrap();
    let chapter = || desk.call("chapter.get", json!({ "part": 0 })).unwrap().0;
    wait_for("the chapter is ready", || chapter()["status"] == "ready");
    assert_eq!(chapter()["quiz"].as_array().unwrap().len(), 4);

    // It has questions about the reader's thoughts. An answer is kept, and is in the chat with its question.
    let thoughts = || chapter()["thoughts"].clone();
    let question = thoughts()[0]["question"].clone();
    assert!(thoughts()[0]["at"].is_array() && thoughts()[0]["answer"].is_null());
    let answer = |text: &str| desk.call("chat.ask", json!({ "page": PAGE, "text": text, "about": question, "thought": 0, "ahead": false }));
    let said = answer("I <doubt> it").unwrap().0;
    let who: Vec<_> = said.as_array().unwrap().iter().map(|m| (m["who"].as_str().unwrap(), m["text"].as_str().unwrap())).collect();
    assert_eq!(who, [("cho", question.as_str().unwrap()), ("reader", "I <doubt> it"), ("cho", "An answer.")]);
    let sent = requests().pop().unwrap()["messages"].as_array().unwrap().last().unwrap()["content"].to_string();
    assert!(sent.contains("<your_question>") && sent.contains("<task>") && sent.contains("I &lt;doubt> it"), "{sent}");
    assert_eq!((&thoughts()[0]["answer"], &thoughts()[0]["reply"]), (&json!("I <doubt> it"), &json!("An answer.")));

    // Without a connection it is kept as well.
    desk.mode("billing");
    assert_eq!(answer("I changed my mind").unwrap_err(), AiError::Billing);
    desk.mode("ok");
    assert_eq!((&thoughts()[0]["answer"], &thoughts()[0]["reply"]), (&json!("I changed my mind"), &Value::Null));
    answer("I changed my mind").unwrap();

    // A chapter from an older cho has none until the reader asks for them.
    let db = rusqlite::Connection::open(dir.path().join("lib/assistant.db")).unwrap();
    db.execute_batch("UPDATE chapters SET material = json_remove(material, '$.thoughts')").unwrap();
    assert_eq!(thoughts(), Value::Null);
    let now = desk.call("thoughts.prepare", json!({ "part": 0 })).unwrap().0;
    assert_eq!((now["quiz"].as_array().unwrap().len(), now["thoughts"][0]["at"].is_array()), (4, true));

    remembers_the_reader(&desk, dir.path());

    // The other provider starts its own conversation, and says what is missing.
    desk.call("settings", json!({ "change": { "provider": "claude_code" } })).unwrap();
    let missing = ask("Hello?").unwrap_err();
    assert!(matches!(missing, AiError::NotInstalled | AiError::SignedOut), "{missing:?}");
    desk.call("settings", json!({ "change": { "provider": "api" } })).unwrap();
    desk.call("key.delete", json!({})).unwrap();
    assert_eq!(status(true)["error"]["kind"], "no_key");
}
