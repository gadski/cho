//! Reads a word or a passage aloud with a voice of the Mac. Nothing leaves the computer.

use cho_ai::dictionary::language_of;
use objc2::rc::{autoreleasepool, Retained};
use objc2_avf_audio::{AVSpeechBoundary, AVSpeechSynthesisVoice, AVSpeechSynthesizer, AVSpeechUtterance};
use objc2_foundation::NSString;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::time::Duration;

/// What to say and in which language, or None to be silent.
type Order = Option<(String, String)>;

/// The thread that speaks, started when it is first needed. A synthesizer has to stay on one thread.
#[derive(Default)]
pub struct Speech(Mutex<Option<Sender<Order>>>);

impl Speech {
    fn send(&self, order: Order) {
        let mut thread = self.0.lock().unwrap();
        if thread.is_none() && order.is_none() {
            return;
        }
        let sender = thread.get_or_insert_with(|| {
            let (tx, rx) = channel();
            std::thread::spawn(move || run(rx));
            tx
        });
        let _ = sender.send(order);
    }
}

/// Reads aloud. The same text again, while it is being read, stops it.
#[tauri::command]
pub fn speak(speech: tauri::State<'_, Speech>, text: String, book_language: Option<String>) {
    let language = language_of(&text, book_language.as_deref());
    speech.send(Some((text, language)));
}

#[tauri::command]
pub fn hush(speech: tauri::State<'_, Speech>) {
    speech.send(None);
}

fn run(orders: Receiver<Order>) {
    // SAFETY: only this thread touches the synthesizer.
    let synthesizer = unsafe { AVSpeechSynthesizer::new() };
    let mut last = String::new();
    for order in orders {
        autoreleasepool(|_| unsafe {
            let speaking = synthesizer.isSpeaking();
            if speaking {
                synthesizer.stopSpeakingAtBoundary(AVSpeechBoundary::Immediate);
            }
            let Some((text, language)) = order else { return };
            if speaking && text == last {
                return;
            }
            let utterance = AVSpeechUtterance::speechUtteranceWithString(&NSString::from_str(&text));
            utterance.setVoice(voice(&language).as_deref());
            synthesizer.speakUtterance(&utterance);
            last = text;
            // It takes a moment to start. Until then it can be neither stopped nor replaced.
            for _ in 0..100 {
                if synthesizer.isSpeaking() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        });
    }
}

/// The best voice for a language: one the reader downloaded, else the one macOS uses. Without any,
/// macOS takes its own default voice.
unsafe fn voice(language: &str) -> Option<Retained<AVSpeechSynthesisVoice>> {
    let usual = AVSpeechSynthesisVoice::voiceWithLanguage(Some(&NSString::from_str(language)));
    // "en" alone means American English for macOS, and so do voices that were downloaded for it.
    let locale = usual.as_ref().map(|v| v.language().to_string());
    let better = AVSpeechSynthesisVoice::speechVoices()
        .iter()
        .filter(|v| Some(v.language().to_string()) == locale)
        .max_by_key(|v| v.quality().0)
        .filter(|v| usual.as_ref().is_none_or(|u| v.quality().0 > u.quality().0));
    better.or(usual)
}
