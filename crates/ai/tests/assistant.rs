//! Runs the assistant against a stand-in for Claude Code, found through HOME.
mod common;

use cho_ai::AiError;
use common::{Desk, PAGE};
use serde_json::{json, Value};

// One test, because HOME belongs to the whole process.
#[test]
fn talks_to_claude_code() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir_all(home.join(".local/bin")).unwrap();
    std::env::set_var("HOME", &home);
    std::env::set_var("ANTHROPIC_API_KEY", "must not get through");
    let desk = Desk::new(dir.path(), home);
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

    // A word is kept with its sentence, and a whole sentence is not a word.
    let words = |query: &str| desk.call("words.list", json!({ "query": query })).unwrap().0;
    assert_eq!(words(""), json!([]));
    let before = desk.heard("message").len();
    assert_eq!(desk.translate(6, 10).unwrap().0["word"], true);
    let list = words("BETA test");
    let word = &list[0];
    assert_eq!((&word["word"], &word["before"], &word["after"]), (&json!("beta"), &json!("Alpha "), &json!(" gamma.")));
    assert_eq!((&word["translation"], &word["bookTitle"], &word["chapter"]), (&json!("An answer"), &json!("Test Book"), &json!("First")));
    assert_eq!(words("nothing"), json!([]));
    // The word is found without the marks around it, and a sentence is no word.
    let define = |start: usize, end: usize| desk.call("words.define", json!({ "section": 0, "start": start, "end": end })).unwrap().0;
    assert_eq!(define(11, 17)["word"], "gamma");
    assert_eq!(define(18, 44), Value::Null);
    // Removed, it is gone until it is asked again, which costs nothing.
    desk.call("words.remove", json!({ "id": word["id"] })).unwrap();
    assert_eq!(words(""), json!([]));
    desk.translate(6, 10).unwrap();
    assert_eq!((words("").as_array().unwrap().len(), desk.heard("message").len()), (1, before + 1));
    let file = desk.call("words.export", json!({ "format": "csv" })).unwrap().0;
    assert!(file.as_str().unwrap().contains("beta,An answer,,Alpha beta gamma.,Test Book,A. Writer,First,"), "{file}");

    // The library of an older cho has its words among the answers, some at places that moved since.
    let library = dir.path().join("lib");
    let db = rusqlite::Connection::open(library.join("assistant.db")).unwrap();
    db.execute_batch("DROP TABLE words").unwrap();
    for (passage, start, end) in [("rest", 49, 53), ("gamma", 40, 45), ("a", 1, 2), ("omega", 3, 8), ("Then rest a while.", 44, 62)] {
        db.execute(
            "INSERT INTO answers VALUES (?1, 'translate', 'Russian', ?2, 0, ?3, ?4, 'отдых — покой', 1)",
            rusqlite::params![desk.book, passage, start, end],
        )
        .unwrap();
    }
    let ai = cho_ai::Assistant::open(desk.core.clone(), &library, Box::<cho_ai::keys::InMemory>::default()).unwrap();
    let list = ai.call("words.list", json!({}), &mut |_| {}).unwrap();
    let mut found: Vec<_> = list.as_array().unwrap().iter().map(|w| [&w["word"], &w["before"], &w["after"], &w["note"]].map(|v| v.as_str().unwrap())).collect();
    found.sort();
    assert_eq!(found, [["a", "Then rest ", " while.", "покой"], ["gamma", "Alpha beta ", ".", "покой"], ["omega", "", "", "покой"], ["rest", "Then ", " a while.", "покой"]]);
    let gamma = list.as_array().unwrap().iter().find(|w| w["word"] == "gamma").unwrap();
    assert_eq!(gamma["start"], 11);

    // Chapters that were prepared can be found again.
    let ready = || desk.call("chapter.ready", json!({})).unwrap().0;
    assert_eq!(ready(), json!([]));
    let hash = &desk.core.parts(&desk.book).unwrap()[0].text_hash;
    db.execute("INSERT INTO chapters (book, hash, prompt, model, material, points, created_at) VALUES (?1, ?2, 1, 'm', '{}', '[]', 1)", [&desk.book, hash]).unwrap();
    assert_eq!(ready(), json!([0]));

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

    assert!(sent.iter().all(|m| m.to_string().contains("<length>")), "a question asks for a short answer");

    // In the small card an answer stays short, also when the reader asks for more.
    desk.call("chat.ask", json!({ "page": PAGE, "text": "Tell me more", "small": true, "ahead": false })).unwrap();
    let small = "also if the message below asks for more";
    assert!(desk.heard("message").last().unwrap().to_string().contains(small) && !sent[0].to_string().contains(small));

    // A comment goes with its passage and the request for an opinion, and is kept as the reader wrote it.
    let opinion = json!({ "page": PAGE, "text": "Beta <matters> most", "quote": { "section": 0, "start": 0, "end": 17 }, "comment": true, "ahead": false });
    let (said, _) = desk.call("chat.ask", opinion).unwrap();
    assert_eq!((said[0]["text"].as_str(), said[0]["quote"]["text"].as_str()), (Some("Beta <matters> most"), Some("Alpha beta gamma.")));
    let sent = desk.heard("message").last().unwrap().as_str().unwrap().to_string();
    assert!(sent.contains("<selection>\nAlpha beta gamma.") && sent.contains("<task>") && !sent.contains("<length>") && sent.ends_with("Beta &lt;matters> most"), "{sent}");

    // A note on the page has no passage. The line beside it goes along, but is not kept as what the note is about.
    let note = json!({ "page": PAGE, "text": "Read again", "beside": { "section": 0, "start": 0, "end": 17 }, "comment": true, "ahead": false });
    let (said, _) = desk.call("chat.ask", note).unwrap();
    assert_eq!((said[0]["text"].as_str(), &said[0]["quote"]), (Some("Read again"), &json!(null)));
    let sent = desk.heard("message").last().unwrap().as_str().unwrap().to_string();
    assert!(sent.contains("<beside>\nAlpha beta gamma.") && !sent.contains("<selection>\n") && sent.contains("about no single passage"), "{sent}");

    // Asked to tell anyway, a copy of the conversation gets the unread passage.
    let runs = desk.heard("args").len();
    let (told, _) = desk.call("chat.tell", json!({ "page": PAGE, "message": new[1]["id"], "small": true })).unwrap();
    assert!(told["spoiler"].is_string(), "{told}");
    let run = desk.heard("args")[runs].to_string();
    assert!(run.contains("--fork-session") && run.contains("--no-session-persistence"));
    let sent = desk.heard("message").last().unwrap().to_string();
    assert!(sent.contains("butler") && sent.contains(small));
    ask("And beta?").unwrap();
    assert!(!desk.heard("message").last().unwrap().to_string().contains("butler"));

    // Claude Code's copy of the book text goes away with the conversation.
    let kept = || std::fs::read_dir(desk.home.join(".claude/projects/x")).unwrap().count();
    assert_eq!(kept(), 1);
    desk.call("chat.clear", json!({})).unwrap();
    assert_eq!(kept(), 0);
    assert_eq!(desk.call("chat.list", json!({ "page": PAGE })).unwrap().0["messages"], json!([]));
}
