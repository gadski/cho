//! Runs the reader's own Claude Code as a child process and speaks its line protocol.
//!
//! The app never touches the login. It gives the process an empty folder, no tools and none of
//! the reader's Claude Code settings, so it can only answer.

use serde::Serialize;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The first version that knows the models below.
const MIN_VERSION: [u32; 3] = [2, 1, 354];
/// A turn with no sign of life for this long is given up.
const SILENCE: Duration = Duration::from_secs(120);
/// How long an interrupted turn may take to end by itself.
const STOP_GRACE: Duration = Duration::from_secs(5);
const CHECK_KEPT: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AiError {
    NotInstalled,
    OldVersion { found: String },
    SignedOut,
    #[serde(rename_all = "camelCase")]
    Limit { resets_at: Option<i64> },
    Offline,
    /// The process went away in the middle. The caller may start it once more.
    Ended { message: String },
    Other { message: String },
}

impl AiError {
    pub fn other(message: impl Into<String>) -> Self {
        AiError::Other { message: message.into() }
    }
}

impl From<anyhow::Error> for AiError {
    fn from(e: anyhow::Error) -> Self {
        AiError::other(format!("{e:#}"))
    }
}

pub type Result<T> = std::result::Result<T, AiError>;

pub struct Spec<'a> {
    pub model: &'a str,
    pub effort: &'a str,
    pub system: &'a str,
    pub schema: Option<&'a Value>,
    /// Claude Code's own id of an earlier conversation.
    pub resume: Option<&'a str>,
    /// Continue in a copy, and leave the resumed conversation as it was.
    pub fork: bool,
    /// Whether Claude Code keeps the conversation on disk, so it can be resumed.
    pub persist: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Done {
    pub text: String,
    pub json: Option<Value>,
    pub session: Option<String>,
    /// Size of the conversation so far.
    pub tokens: u64,
    /// The reader pressed stop. Not an error.
    pub stopped: bool,
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Claude {
    dir: PathBuf,
    /// The program found by the last check that passed.
    ready: Mutex<Option<(PathBuf, Instant)>>,
    /// Used share of the plan's limits, as last reported.
    limits: Mutex<Option<Value>>,
}

impl Claude {
    /// `dir` is an empty folder that the processes run in.
    pub fn new(dir: PathBuf) -> Self {
        Claude { dir, ready: Mutex::new(None), limits: Mutex::new(None) }
    }

    pub fn limits(&self) -> Option<Value> {
        lock(&self.limits).clone()
    }

    /// Finds Claude Code, and checks its version and that somebody is signed in.
    pub fn check(&self, fresh: bool) -> Result<PathBuf> {
        let mut ready = lock(&self.ready);
        if let Some((bin, at)) = ready.as_ref().filter(|(_, at)| !fresh && at.elapsed() < CHECK_KEPT) {
            let _ = at;
            return Ok(bin.clone());
        }
        *ready = None;
        let bin = find().ok_or(AiError::NotInstalled)?;
        let run = |args: &[&str]| -> Result<String> {
            let out = self.command(&bin).args(args).stdin(Stdio::null()).output();
            let out = out.map_err(|e| AiError::other(format!("Claude Code did not start: {e}")))?;
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        };
        let version = run(&["--version"])?;
        let version = version.split_whitespace().next().unwrap_or_default();
        if parse_version(version).is_none_or(|v| v < MIN_VERSION) {
            return Err(AiError::OldVersion { found: version.to_string() });
        }
        let auth: Value = serde_json::from_str(&run(&["auth", "status"])?).unwrap_or_default();
        if auth["loggedIn"] != true {
            return Err(AiError::SignedOut);
        }
        *ready = Some((bin.clone(), Instant::now()));
        Ok(bin)
    }

    fn command(&self, bin: &Path) -> Command {
        let _ = std::fs::create_dir_all(&self.dir);
        let mut c = Command::new(bin);
        // An API key in the environment would be billed instead of the reader's plan, so only
        // what the program needs goes through.
        c.env_clear().current_dir(&self.dir);
        let beside = bin.parent().map(|p| p.display().to_string()).unwrap_or_default();
        c.env("PATH", format!("{beside}:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"));
        for k in ["HOME", "USER", "LOGNAME", "TMPDIR", "HTTPS_PROXY", "HTTP_PROXY", "NO_PROXY"] {
            if let Some(v) = std::env::var_os(k) {
                c.env(k, v);
            }
        }
        c
    }

    pub fn open(self: &Arc<Self>, spec: &Spec) -> Result<Talk> {
        let bin = self.check(false)?;
        let mut c = self.command(&bin);
        c.args(["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose"])
            .args(["--include-partial-messages", "--tools", "", "--strict-mcp-config", "--setting-sources", ""])
            // Compaction would replace the book text with a summary behind our back.
            .args(["--settings", r#"{"idleCompaction":false}"#])
            .args(["--model", spec.model, "--effort", spec.effort, "--system-prompt", spec.system]);
        if let Some(schema) = spec.schema {
            c.args(["--json-schema", &schema.to_string()]);
        }
        if let Some(id) = spec.resume {
            c.args(["--resume", id]);
        }
        if spec.fork {
            c.arg("--fork-session");
        }
        if !spec.persist {
            c.arg("--no-session-persistence");
        }
        c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = c.spawn().map_err(|e| AiError::other(format!("Claude Code did not start: {e}")))?;
        let stdin = Arc::new(Mutex::new(child.stdin.take().expect("piped")));
        let stdout = child.stdout.take().expect("piped");
        let mut stderr = child.stderr.take().expect("piped");
        let (tx, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(std::result::Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let complaint = Arc::new(Mutex::new(String::new()));
        let heard = complaint.clone();
        std::thread::spawn(move || {
            let mut buf = [0; 1024];
            while let Ok(n @ 1..) = stderr.read(&mut buf) {
                let mut all = lock(&heard);
                all.push_str(&String::from_utf8_lossy(&buf[..n]));
                let cut = all.len().saturating_sub(2000);
                let cut = (cut..=all.len()).find(|i| all.is_char_boundary(*i)).unwrap_or(0);
                all.drain(..cut);
            }
        });
        Ok(Talk { child, stdin, lines, complaint, claude: self.clone(), turns: 0, used: Instant::now() })
    }

    /// Deletes Claude Code's own copy of a conversation, which holds book text.
    pub fn forget(&self, session: &str) {
        let Some(home) = std::env::var_os("HOME") else { return };
        if !is_uuid(session) {
            return;
        }
        let Ok(projects) = std::fs::read_dir(Path::new(&home).join(".claude/projects")) else { return };
        for project in projects.flatten() {
            let _ = std::fs::remove_file(project.path().join(format!("{session}.jsonl")));
        }
    }
}

fn is_uuid(s: &str) -> bool {
    s.len() == 36 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// An app started from Finder does not get the PATH of the reader's Terminal.
fn find() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let known = [
        home.join(".local/bin/claude"),
        "/opt/homebrew/bin/claude".into(),
        "/usr/local/bin/claude".into(),
        home.join(".claude/local/claude"),
    ];
    known.into_iter().find(|p| p.is_file()).or_else(|| {
        let out = Command::new("/bin/zsh").args(["-lc", "command -v claude"]).stdin(Stdio::null()).output().ok()?;
        let path = PathBuf::from(String::from_utf8_lossy(&out.stdout).lines().last()?.trim());
        path.is_file().then_some(path)
    })
}

fn parse_version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.split('.').map(|p| p.parse().ok());
    Some([parts.next()??, parts.next()??, parts.next()??])
}

/// Lets another thread end a turn.
#[derive(Default)]
pub struct Stop {
    pressed: AtomicBool,
    stdin: Mutex<Option<Arc<Mutex<ChildStdin>>>>,
}

impl Stop {
    pub fn press(&self) {
        self.pressed.store(true, Ordering::SeqCst);
        if let Some(stdin) = lock(&self.stdin).as_ref() {
            interrupt(stdin);
        }
    }

    pub fn pressed(&self) -> bool {
        self.pressed.load(Ordering::SeqCst)
    }
}

fn interrupt(stdin: &Mutex<ChildStdin>) {
    let line = json!({ "type": "control_request", "request_id": "stop", "request": { "subtype": "interrupt" } });
    let mut stdin = lock(stdin);
    let _ = writeln!(stdin, "{line}").and_then(|_| stdin.flush());
}

/// One running conversation.
pub struct Talk {
    child: Child,
    stdin: Arc<Mutex<ChildStdin>>,
    lines: Receiver<String>,
    complaint: Arc<Mutex<String>>,
    claude: Arc<Claude>,
    pub turns: u32,
    pub used: Instant,
}

impl Talk {
    pub fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Sends a message and waits for the whole answer, handing over text as it arrives.
    /// `text` must start with a tag, because a leading `/` would be a Claude Code command.
    pub fn turn(&mut self, text: &str, stop: &Stop, on: &mut dyn FnMut(&str)) -> Result<Done> {
        debug_assert!(text.starts_with('<'));
        self.used = Instant::now();
        self.turns += 1;
        let line = json!({ "type": "user", "message": { "role": "user", "content": text } });
        {
            let mut stdin = lock(&self.stdin);
            writeln!(stdin, "{line}").and_then(|_| stdin.flush()).map_err(|_| AiError::Ended { message: String::new() })?;
        }
        *lock(&stop.stdin) = Some(self.stdin.clone());
        if stop.pressed() {
            interrupt(&self.stdin);
        }
        let result = self.listen(stop, on);
        *lock(&stop.stdin) = None;
        self.used = Instant::now();
        // After a failure the state of the process is unknown.
        if result.is_err() {
            let _ = self.child.kill();
        }
        if matches!(result, Err(AiError::SignedOut)) {
            *lock(&self.claude.ready) = None;
        }
        result
    }

    fn listen(&mut self, stop: &Stop, on: &mut dyn FnMut(&str)) -> Result<Done> {
        let mut heard = Instant::now();
        let mut stopping: Option<Instant> = None;
        let mut said = String::new();
        let mut blocked: Option<Option<i64>> = None;
        loop {
            if stop.pressed() && stopping.is_none() {
                stopping = Some(Instant::now());
            }
            if stopping.is_some_and(|at| at.elapsed() > STOP_GRACE) {
                let _ = self.child.kill();
                return Ok(Done { text: said, stopped: true, ..Done::default() });
            }
            let line = match self.lines.recv_timeout(Duration::from_millis(500)) {
                Ok(line) => line,
                Err(RecvTimeoutError::Timeout) if heard.elapsed() > SILENCE => {
                    return Err(AiError::other("There was no answer for two minutes"));
                }
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(AiError::Ended { message: lock(&self.complaint).trim().to_string() });
                }
            };
            heard = Instant::now();
            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
            match v["type"].as_str().unwrap_or_default() {
                "stream_event" if v["event"]["delta"]["type"] == "text_delta" => {
                    let text = v["event"]["delta"]["text"].as_str().unwrap_or_default();
                    said.push_str(text);
                    on(text);
                }
                // Claude Code would keep trying for minutes. A reader wants to know sooner.
                "system" if v["subtype"] == "api_retry" && v["error_status"].is_null() && v["attempt"].as_u64() >= Some(2) => {
                    return Err(AiError::Offline);
                }
                "rate_limit_event" => {
                    let info = &v["rate_limit_info"];
                    if info["status"] == "rejected" {
                        blocked = Some(info["resetsAt"].as_i64());
                    }
                    *lock(&self.claude.limits) = Some(info["unifiedWindows"].clone());
                }
                "result" => return finish(&v, said, stopping.is_some() || stop.pressed(), blocked),
                _ => {}
            }
        }
    }
}

impl Drop for Talk {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn finish(v: &Value, said: String, stopping: bool, blocked: Option<Option<i64>>) -> Result<Done> {
    let text = v["result"].as_str().unwrap_or_default().to_string();
    let session = v["session_id"].as_str().map(str::to_owned);
    let count = |k: &str| v["usage"][k].as_u64().unwrap_or(0);
    let tokens = ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens"].map(count).iter().sum();
    // `subtype` can say "success" for a failure, so only `is_error` counts.
    if v["is_error"] == true {
        if stopping {
            return Ok(Done { text: said, session, tokens, stopped: true, json: None });
        }
        let errors = v["errors"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(" ");
        return Err(explain(if text.is_empty() { errors } else { text }, v["api_error_status"].as_u64(), blocked));
    }
    let json = Some(&v["structured_output"]).filter(|j| !j.is_null()).cloned();
    if v["stop_reason"] == "refusal" || (text.is_empty() && json.is_none() && !stopping) {
        return Err(AiError::other("The model gave no answer to this. Try asking in another way."));
    }
    Ok(Done { text, json, session, tokens, stopped: false })
}

fn explain(message: String, status: Option<u64>, blocked: Option<Option<i64>>) -> AiError {
    let m = message.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| m.contains(w));
    if let Some(resets_at) = blocked {
        AiError::Limit { resets_at }
    } else if has(&["not logged in", "/login", "oauth token"]) || status == Some(401) {
        AiError::SignedOut
    } else if has(&["limit reached", "hit your limit", "usage limit"]) {
        AiError::Limit { resets_at: None }
    } else if has(&["unable to connect", "connection error", "econnrefused", "enotfound", "network"]) {
        AiError::Offline
    } else {
        AiError::other(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopping_is_not_an_error() {
        let v = json!({ "type": "result", "subtype": "error_during_execution", "is_error": true, "session_id": "a", "usage": {} });
        let done = finish(&v, "half".into(), true, None).unwrap();
        assert!(done.stopped && done.text == "half");
        assert!(finish(&v, String::new(), false, None).is_err());
    }

    #[test]
    fn tells_errors_apart() {
        let out = json!({ "is_error": true, "subtype": "success", "result": "Not logged in · Please run /login" });
        assert_eq!(finish(&out, String::new(), false, None).unwrap_err(), AiError::SignedOut);
        let limit = json!({ "is_error": true, "result": "You've hit your limit" });
        assert_eq!(finish(&limit, String::new(), false, Some(Some(5))).unwrap_err(), AiError::Limit { resets_at: Some(5) });
        assert_eq!(serde_json::to_value(AiError::Limit { resets_at: Some(5) }).unwrap(), json!({ "kind": "limit", "resetsAt": 5 }));
    }

    #[test]
    fn compares_versions() {
        assert_eq!(parse_version("2.1.358"), Some([2, 1, 358]));
        assert!(parse_version("2.2.0").unwrap() > MIN_VERSION);
        assert_eq!(parse_version("claude"), None);
    }
}
