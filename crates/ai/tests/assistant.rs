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
