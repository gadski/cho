//! What the two ways to reach Claude have in common: the reader's Claude Code and the API.

use crate::{api, claude};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

/// An answer with no sign of life for this long is given up.
pub const SILENCE: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    #[default]
    ClaudeCode,
    Api,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AiError {
    // Claude Code
    NotInstalled,
    OldVersion { found: String },
    SignedOut,
    #[serde(rename_all = "camelCase")]
    Limit { resets_at: Option<i64> },
    // The API
    NoKey,
    BadKey,
    /// No credit left, or the account's own spending limit is reached.
    Billing,
    Busy,
    // Both
    Offline,
    /// The conversation went away in the middle. The caller may start it once more.
    Ended { message: String },
    Other { message: String },
}

impl AiError {
    pub fn other(message: impl Into<String>) -> Self {
        AiError::Other { message: message.into() }
    }

    pub fn no_answer() -> Self {
        AiError::other("The model gave no answer to this. Try asking in another way.")
    }
}

impl From<anyhow::Error> for AiError {
    fn from(e: anyhow::Error) -> Self {
        AiError::other(format!("{e:#}"))
    }
}

pub type Result<T> = std::result::Result<T, AiError>;

/// How long a conversation is remembered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Keep {
    /// Every message stands alone. Claude Code still remembers them while the process runs.
    Nothing,
    /// While the talk is open.
    Open,
    /// It can be resumed by its id.
    Resumable,
}

pub struct Spec<'a> {
    pub model: &'a str,
    pub effort: &'a str,
    pub system: &'a str,
    pub schema: Option<&'a Value>,
    /// The id of an earlier conversation.
    pub resume: Option<&'a str>,
    /// Continue in a copy, and leave the resumed conversation as it was.
    pub fork: bool,
    pub keep: Keep,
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

/// One running conversation.
pub enum Talk {
    Code(claude::Talk),
    Api(api::Talk),
}

impl Talk {
    pub fn alive(&mut self) -> bool {
        match self {
            Talk::Code(t) => t.alive(),
            Talk::Api(_) => true,
        }
    }

    pub fn idle(&self) -> Duration {
        match self {
            Talk::Code(t) => t.used.elapsed(),
            Talk::Api(t) => t.used.elapsed(),
        }
    }

    /// How many earlier messages this one still remembers.
    pub fn burden(&self) -> u32 {
        match self {
            Talk::Code(t) => t.turns,
            Talk::Api(_) => 0,
        }
    }

    /// Sends a message and waits for the whole answer, handing over text as it arrives.
    /// `text` must start with a tag, because a leading `/` would be a Claude Code command.
    pub fn turn(&mut self, text: &str, stop: &claude::Stop, on: &mut dyn FnMut(&str)) -> Result<Done> {
        debug_assert!(text.starts_with('<'));
        match self {
            Talk::Code(t) => t.turn(text, stop, on),
            Talk::Api(t) => t.turn(text, stop, on),
        }
    }
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
