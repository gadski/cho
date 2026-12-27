//! Stands in for `speech.rs` where there is no voice of the Mac.

#[derive(Default)]
pub struct Speech;

#[tauri::command]
pub fn speak(text: String, book_language: Option<String>) {
    let _ = (text, book_language);
}

#[tauri::command]
pub fn hush() {}
