//! Talks to the Claude API with the reader's own key.
//!
//! Written against plain HTTP because the official Rust crate needs a newer Rust than this
//! project. The API remembers nothing, so conversations are kept here, in memory only. After
//! a restart the chat begins a new one from the messages in our own store.

use crate::claude::Stop;
use crate::keys::Keys;
use crate::provider::{lock, AiError, Done, Keep, Result, Spec, SILENCE};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::Agent;

pub const URL: &str = "https://api.anthropic.com";
const VERSION: &str = "2026-10-21";
/// Lets another model answer when a safety check declines a harmless passage by mistake.
const FALLBACK: &str = "server-side-fallback-2026-07-01";
/// Room for the thinking too, which counts as output.
const MOST_OUTPUT: u32 = 32_000;
const TRIES: u32 = 3;
/// Waits longer than this are the reader's to decide.
const LONGEST_WAIT: Duration = Duration::from_secs(20);
/// Marks our conversation ids, so they are never taken for Claude Code's.
const PREFIX: &str = "api:";

pub struct Api {
    agent: Agent,
    url: String,
    keys: Box<dyn Keys>,
    /// The key, once it was read. The Keychain may ask the reader each time.
    key: Mutex<Option<String>>,
    sessions: Mutex<HashMap<String, Arc<Vec<Value>>>>,
    /// Ids are not used twice, because the store remembers them after a restart.
    next: AtomicU64,
}

impl Api {
    pub fn new(url: String, keys: Box<dyn Keys>) -> Self {
        let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
        let config = Agent::config_builder()
            .http_status_as_error(false)
            .tls_config(tls)
            .timeout_connect(Some(Duration::from_secs(15)))
            // The key must not follow a redirect to another host.
            .max_redirects(0)
            .build();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64;
        Api { agent: config.into(), url, keys, key: Mutex::default(), sessions: Mutex::default(), next: AtomicU64::new(now) }
    }

    fn key(&self) -> Result<String> {
        let mut key = lock(&self.key);
        if key.is_none() {
            *key = self.keys.get()?;
        }
        key.clone().ok_or(AiError::NoKey)
    }

    /// The last characters of the key, so the reader can tell which one it is.
    pub fn key_end(&self) -> Option<String> {
        let key = self.key().ok()?;
        Some(key.chars().skip(key.chars().count().saturating_sub(4)).collect())
    }

    /// Whether there is a key at all.
    pub fn ready(&self) -> Result<()> {
        self.key().map(drop)
    }

    /// Asks for the description of the model, which costs nothing.
    pub fn check(&self, model: &str) -> Result<()> {
        self.try_key(&self.key()?, model)
    }

    fn try_key(&self, key: &str, model: &str) -> Result<()> {
        let sent = self.agent.get(format!("{}/v1/models/{model}", self.url))
            .header("x-api-key", key)
            .header("anthropic-version", VERSION)
            .config().timeout_global(Some(Duration::from_secs(20))).build()
            .call();
        let mut response = sent.map_err(unreachable)?;
        match response.status().as_u16() {
            200 => Ok(()),
            status => Err(explain(status, &response.body_mut().read_to_string().unwrap_or_default())),
        }
    }

    /// Keeps a key that works. One that does not is refused, and the old one stays.
    pub fn set_key(&self, key: &str, model: &str) -> Result<()> {
        let key = key.trim();
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_graphic()) {
            return Err(AiError::BadKey);
        }
        self.try_key(key, model)?;
        self.keys.set(Some(key))?;
        *lock(&self.key) = Some(key.to_string());
        Ok(())
    }

    pub fn delete_key(&self) -> Result<()> {
        self.keys.set(None)?;
        *lock(&self.key) = None;
        Ok(())
    }

    pub fn open(self: &Arc<Self>, spec: &Spec) -> Result<Talk> {
        self.key()?;
        let messages = match spec.resume {
            Some(id) => lock(&self.sessions).get(id).cloned().ok_or(AiError::Ended { message: String::new() })?,
            None => Arc::default(),
        };
        let id = match spec.resume {
            Some(id) if !spec.fork => id.to_string(),
            _ => format!("{PREFIX}{}", self.next.fetch_add(1, Ordering::Relaxed)),
        };
        let mut body = json!({
            "model": spec.model, "max_tokens": MOST_OUTPUT, "stream": true, "system": spec.system,
            "output_config": { "effort": spec.effort }, "fallbacks": "default",
        });
        if let Some(schema) = spec.schema {
            body["output_config"]["format"] = json!({ "type": "json_schema", "schema": schema });
        }
        // Questions while reading come minutes apart, so the book text is cached for an hour.
        match spec.keep {
            Keep::Nothing => {}
            Keep::Open if !spec.fork => body["cache_control"] = json!({ "type": "ephemeral" }),
            _ => body["cache_control"] = json!({ "type": "ephemeral", "ttl": "1h" }),
        }
        Ok(Talk { api: self.clone(), id, body, messages, keep: spec.keep, schema: spec.schema.is_some(), used: Instant::now() })
    }

    pub fn knows(&self, session: &str) -> bool {
        lock(&self.sessions).contains_key(session)
    }

    pub fn owns(session: &str) -> bool {
        session.starts_with(PREFIX)
    }

    pub fn forget(&self, session: &str) {
        lock(&self.sessions).remove(session);
    }

    /// Sends a request and reads it in another thread, so that waiting can be cut short.
    /// Dropping the receiver closes the connection, which ends the answer.
    fn send(&self, body: String) -> Result<Receiver<Heard>> {
        let request = self.agent.post(format!("{}/v1/messages", self.url))
            .header("content-type", "application/json")
            .header("x-api-key", self.key()?)
            .header("anthropic-version", VERSION)
            .header("anthropic-beta", FALLBACK);
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let response = match request.send(body) {
                Ok(r) => r,
                Err(e) => return drop(tx.send(Heard::Failed(unreachable(e), None))),
            };
            let status = response.status().as_u16();
            if status != 200 {
                let wait = response.headers().get("retry-after").and_then(|v| v.to_str().ok()?.parse().ok()).map(Duration::from_secs);
                let mut text = String::new();
                let _ = response.into_body().into_reader().take(20_000).read_to_string(&mut text);
                return drop(tx.send(Heard::Failed(explain(status, &text), wait)));
            }
            for line in BufReader::new(response.into_body().into_reader()).lines() {
                let Ok(line) = line else { break };
                let event = line.strip_prefix("data:").and_then(|d| serde_json::from_str(d.trim()).ok()).unwrap_or(Value::Null);
                if tx.send(Heard::Event(event)).is_err() {
                    break;
                }
            }
        });
        Ok(rx)
    }
}

enum Heard {
    /// Also sent for lines that carry nothing, as a sign of life.
    Event(Value),
    /// With the time the API asks to wait.
    Failed(AiError, Option<Duration>),
}

pub struct Talk {
    api: Arc<Api>,
    id: String,
    body: Value,
    /// Only ever added to: the API refuses a conversation whose past was changed.
    messages: Arc<Vec<Value>>,
    keep: Keep,
    schema: bool,
    pub used: Instant,
}

/// An answer as it grows.
#[derive(Default)]
struct Answer {
    blocks: Vec<Value>,
    stop_reason: String,
    usage: Value,
    over: bool,
}

impl Answer {
    /// Takes one event of the stream. Returns new text to show.
    fn take(&mut self, v: &Value) -> Result<Option<String>> {
        match v["type"].as_str().unwrap_or_default() {
            "message_start" => self.usage = v["message"]["usage"].clone(),
            "content_block_start" => self.blocks.push(v["content_block"].clone()),
            "content_block_delta" => {
                let Some(block) = self.blocks.last_mut() else { return Ok(None) };
                let delta = &v["delta"];
                let field = match delta["type"].as_str().unwrap_or_default() {
                    "text_delta" => "text",
                    "thinking_delta" => "thinking",
                    "signature_delta" => "signature",
                    _ => return Ok(None),
                };
                let new = delta[field].as_str().unwrap_or_default();
                block[field] = json!(format!("{}{new}", block[field].as_str().unwrap_or_default()));
                if field == "text" {
                    return Ok(Some(new.to_string()));
                }
            }
            "message_delta" => {
                self.stop_reason = v["delta"]["stop_reason"].as_str().unwrap_or_default().to_string();
                for (k, n) in v["usage"].as_object().into_iter().flatten().filter(|(_, n)| !n.is_null()) {
                    self.usage[k] = n.clone();
                }
            }
            "message_stop" => self.over = true,
            "error" => return Err(named(v["error"]["type"].as_str().unwrap_or_default(), &v["error"], 0)),
            _ => {}
        }
        Ok(None)
    }

    fn texts(&self) -> impl DoubleEndedIterator<Item = &str> {
        self.blocks.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str())
    }

    fn tokens(&self) -> u64 {
        let count = |k: &str| self.usage[k].as_u64().unwrap_or(0);
        ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens"].map(count).iter().sum()
    }

    /// The answer as the next request has to repeat it. When a second model took over, the
    /// thinking of the first is left out and the place of the change stays marked.
    fn to_repeat(&self) -> Vec<Value> {
        let change = self.blocks.iter().rposition(|b| b["type"] == "fallback").unwrap_or(0);
        let keep = |(i, b): &(usize, &Value)| {
            let kind = b["type"].as_str().unwrap_or_default();
            // The API refuses empty text.
            if kind == "text" { b["text"] != "" } else { *i >= change || kind == "fallback" }
        };
        self.blocks.iter().enumerate().filter(keep).map(|(_, b)| b.clone()).collect()
    }
}

impl Talk {
    pub fn turn(&mut self, text: &str, stop: &Stop, on: &mut dyn FnMut(&str)) -> Result<Done> {
        self.used = Instant::now();
        let question = json!({ "role": "user", "content": text });
        let mut body = self.body.clone();
        body["messages"] = json!(self.messages.iter().chain([&question]).collect::<Vec<_>>());
        let body = body.to_string();

        let mut tries = 1;
        let answer = loop {
            let mut answer = Answer::default();
            let failed = match self.listen(&body, stop, on, &mut answer) {
                Ok(()) if answer.stop_reason == "schema_enforcement_failed" => (AiError::other("The answer had no usable content"), None),
                Ok(()) => break answer,
                // With no past that could be at fault, starting over would not help.
                Err((AiError::Ended { message }, _)) if self.messages.is_empty() => return Err(AiError::Other { message }),
                Err(failed) => failed,
            };
            // Text that is already on screen is not taken back.
            let shown = !self.schema && answer.texts().any(|t| !t.is_empty());
            let wait = failed.1.unwrap_or(Duration::from_secs(1 << tries));
            let passing = matches!(failed.0, AiError::Busy | AiError::Offline) || answer.stop_reason == "schema_enforcement_failed";
            // Without a connection a second try is enough. A reader wants to know sooner.
            let most = if failed.0 == AiError::Offline { 2 } else { TRIES };
            if shown || !passing || tries >= most || wait > LONGEST_WAIT {
                return Err(failed.0);
            }
            tries += 1;
            let until = Instant::now() + wait;
            while Instant::now() < until && !stop.pressed() {
                std::thread::sleep(Duration::from_millis(50));
            }
        };
        self.used = Instant::now();

        let said: String = answer.texts().collect();
        if !answer.over {
            // Stopped. The question stays, because it carries text the book will not send again.
            let half = if said.trim().is_empty() { "(The reader stopped this answer.)" } else { said.as_str() };
            self.add(question, vec![json!({ "type": "text", "text": half })]);
            return Ok(Done { tokens: 0, text: said, session: self.session(), stopped: true, json: None });
        }
        if answer.stop_reason == "refusal" || said.trim().is_empty() {
            return Err(AiError::no_answer());
        }
        let json = match self.schema {
            true => {
                let whole = answer.stop_reason == "end_turn";
                let json = answer.texts().next_back().filter(|_| whole).and_then(|t| serde_json::from_str(t).ok());
                Some(json.ok_or_else(|| AiError::other("The answer had no usable content"))?)
            }
            false => None,
        };
        self.add(question, answer.to_repeat());
        Ok(Done { text: said, json, session: self.session(), tokens: answer.tokens(), stopped: false })
    }

    fn session(&self) -> Option<String> {
        (self.keep == Keep::Resumable).then(|| self.id.clone())
    }

    fn add(&mut self, question: Value, answer: Vec<Value>) {
        if self.keep == Keep::Nothing {
            return;
        }
        Arc::make_mut(&mut self.messages).extend([question, json!({ "role": "assistant", "content": answer })]);
        if self.keep == Keep::Resumable {
            lock(&self.api.sessions).insert(self.id.clone(), self.messages.clone());
        }
    }

    /// Reads one answer. It is not `over` when the reader pressed stop.
    fn listen(&self, body: &str, stop: &Stop, on: &mut dyn FnMut(&str), answer: &mut Answer) -> std::result::Result<(), (AiError, Option<Duration>)> {
        if stop.pressed() {
            return Ok(());
        }
        let events = self.api.send(body.to_string()).map_err(|e| (e, None))?;
        let mut heard = Instant::now();
        while !answer.over {
            if stop.pressed() {
                return Ok(());
            }
            match events.recv_timeout(Duration::from_millis(100)) {
                Ok(Heard::Event(v)) => {
                    heard = Instant::now();
                    if let Some(text) = answer.take(&v).map_err(|e| (e, None))? {
                        on(&text);
                    }
                }
                Ok(Heard::Failed(e, wait)) => return Err((e, wait)),
                Err(RecvTimeoutError::Timeout) if heard.elapsed() > SILENCE => {
                    return Err((AiError::other("There was no answer for two minutes"), None));
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err((AiError::Offline, None)),
            }
        }
        Ok(())
    }
}

fn unreachable(e: ureq::Error) -> AiError {
    match e {
        ureq::Error::Io(_) | ureq::Error::Timeout(_) | ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => AiError::Offline,
        e => AiError::other(format!("cho could not reach the Claude API: {e}")),
    }
}

fn explain(status: u16, body: &str) -> AiError {
    let v: Value = serde_json::from_str(body).unwrap_or_default();
    named(v["error"]["type"].as_str().unwrap_or_default(), &v["error"], status)
}

fn named(kind: &str, error: &Value, status: u16) -> AiError {
    if error["details"]["error_code"] == "enforced_spend_limit_reached" {
        return AiError::Billing;
    }
    match (kind, status) {
        ("authentication_error", _) | (_, 401) => AiError::BadKey,
        ("billing_error", _) | (_, 402) => AiError::Billing,
        ("rate_limit_error" | "overloaded_error" | "api_error" | "timeout_error", _) | (_, 429 | 500..) => AiError::Busy,
        _ => {
            let message = match error["message"].as_str() {
                Some(message) => format!("The Claude API answered: {message}"),
                None => format!("The Claude API answered with error {status}"),
            };
            // A conversation that is refused once would be refused for ever.
            match (kind, status) {
                ("invalid_request_error" | "request_too_large", _) | (_, 400 | 413) => AiError::Ended { message },
                _ => AiError::Other { message },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_out_the_thinking_of_a_model_that_was_replaced() {
        let blocks = [("thinking", "a"), ("text", "b"), ("fallback", ""), ("thinking", "c"), ("text", ""), ("text", "d")];
        let answer = Answer { blocks: blocks.iter().map(|(t, s)| json!({ "type": t, "text": s })).collect(), ..Answer::default() };
        let kinds: Vec<_> = answer.to_repeat().iter().map(|b| b["type"].as_str().unwrap().to_string()).collect();
        assert_eq!(kinds, ["text", "fallback", "thinking", "text"]);
    }

    /// Needs the internet, so it runs only when asked for.
    #[test]
    #[ignore]
    fn the_real_api_refuses_a_made_up_key() {
        let api = Arc::new(Api::new(URL.into(), Box::<crate::keys::InMemory>::default()));
        assert_eq!(api.set_key("made-up-key", "claude-opus-5-6"), Err(AiError::BadKey));
        api.keys.set(Some("made-up-key")).unwrap();
        let spec = Spec { model: "claude-opus-5-6", effort: "low", system: "s", schema: None, resume: None, fork: false, keep: Keep::Nothing };
        let answer = api.open(&spec).unwrap().turn("<a>Hello</a>", &Stop::default(), &mut |_| {});
        assert_eq!(answer.unwrap_err(), AiError::BadKey);
    }

    #[test]
    fn tells_errors_apart() {
        let body = |kind: &str| json!({ "type": "error", "error": { "type": kind, "message": "m" } }).to_string();
        assert_eq!(explain(401, &body("authentication_error")), AiError::BadKey);
        assert_eq!(explain(402, &body("billing_error")), AiError::Billing);
        assert_eq!(explain(529, "<html>"), AiError::Busy);
        assert_eq!(explain(400, &body("invalid_request_error")), AiError::Ended { message: "The Claude API answered: m".into() });
        let capped = json!({ "error": { "type": "rate_limit_error", "details": { "error_code": "enforced_spend_limit_reached" } } });
        assert_eq!(explain(429, &capped.to_string()), AiError::Billing);
    }
}
