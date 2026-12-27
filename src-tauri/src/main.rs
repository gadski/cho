#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "macos")]
mod speech;
#[cfg(not(target_os = "macos"))]
#[path = "silence.rs"]
mod speech;
mod update;

use cho_ai::keys::Keychain;
use cho_ai::{AiError, Assistant};
use cho_core::{api, Core};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::http::Response;
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/// Books opened from Finder that the window has not picked up yet.
#[derive(Default)]
struct Opened(Mutex<Vec<PathBuf>>);

#[tauri::command(async)]
fn call(core: State<'_, Arc<Core>>, method: String, params: Value) -> Result<Value, String> {
    api::call(&core, &method, params).map_err(|e| format!("{e:#}"))
}

/// Talks to the assistant. Text goes through the channel while it is written.
#[tauri::command(async)]
fn assist(assistant: State<'_, Arc<Assistant>>, method: String, params: Value, on: Channel<Value>) -> Result<Value, AiError> {
    assistant.call(&method, params, &mut |event| {
        let _ = on.send(event);
    })
}

#[tauri::command(async)]
fn pick_books(app: AppHandle) -> Vec<PathBuf> {
    app.dialog()
        .file()
        .add_filter("Books", &["epub", "pdf"])
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|f| f.into_path().ok())
        .collect()
}

/// Asks where to save, then writes. Returns false if the reader cancelled.
#[tauri::command(async)]
fn save_text(app: AppHandle, name: String, text: String) -> Result<bool, String> {
    let Some(file) = app.dialog().file().set_file_name(name).blocking_save_file() else {
        return Ok(false);
    };
    let path = file.into_path().map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command]
fn take_opened(opened: State<'_, Opened>) -> Vec<PathBuf> {
    std::mem::take(&mut opened.0.lock().unwrap())
}

#[tauri::command]
fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    if !["https://", "http://", "mailto:"].iter().any(|s| url.to_ascii_lowercase().starts_with(s)) {
        return Err("This link cannot be opened".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// A library that was moved for a test does not share the reader's key.
fn keychain() -> Keychain {
    Keychain(if std::env::var_os("CHO_DATA").is_some() { "cho test" } else { "cho" }.into())
}

/// Keeps macOS from changing words while the reader types. The web view reads this setting once, when it
/// is created. It is only a default: "Correct Spelling Automatically" in the menu of a text field still works.
#[cfg(target_os = "macos")]
fn no_autocorrect() {
    use objc2_foundation::{ns_string, NSDictionary, NSNumber, NSUserDefaults};
    let off = NSNumber::new_bool(false);
    let defaults = NSDictionary::from_slices(&[ns_string!("WebAutomaticSpellingCorrectionEnabled")], &[off.as_ref()]);
    // SAFETY: the values are numbers, which user defaults can hold.
    unsafe { NSUserDefaults::standardUserDefaults().registerDefaults(&defaults) };
}

fn main() {
    if std::env::args_os().nth(1).is_some_and(|arg| arg == update::TAKE_KEY) {
        std::process::exit(update::take_key());
    }
    #[cfg(target_os = "macos")]
    no_autocorrect();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Opened::default())
        .manage(update::Updates::default())
        .manage(speech::Speech::default())
        .setup(|app| {
            let dir = match std::env::var_os("CHO_DATA") {
                Some(dir) => PathBuf::from(dir),
                None => app.path().app_data_dir()?,
            };
            let core = Arc::new(Core::open(&dir, "book://localhost")?);
            app.manage(Assistant::open(core.clone(), &dir, Box::new(keychain()))?);
            app.manage(core);
            #[cfg(feature = "rehearse-update")]
            update::rehearse(app.handle().clone());
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol("book", |ctx, request, responder| {
            let core = ctx.app_handle().state::<Arc<Core>>().inner().clone();
            std::thread::spawn(move || {
                let (status, media, body) = match core.resource(request.uri().path()) {
                    Ok((data, media)) => (200, media, data),
                    Err(_) => (404, "text/plain", vec![]),
                };
                let response = Response::builder()
                    .status(status)
                    .header("Content-Type", media)
                    // Fonts and PDF files are fetched across origins from the app's own page.
                    .header("Access-Control-Allow-Origin", "*")
                    .body(body)
                    .unwrap();
                responder.respond(response);
            });
        })
        .invoke_handler(tauri::generate_handler![
            call,
            assist,
            pick_books,
            save_text,
            take_opened,
            open_url,
            speech::speak,
            speech::hush,
            update::update_check,
            update::update_download,
            update::update_install
        ])
        .build(tauri::generate_context!())
        .expect("cho could not start");

    app.run(|app, event| {
        if let RunEvent::Opened { urls } = event {
            let paths = urls.into_iter().filter_map(|u| u.to_file_path().ok());
            app.state::<Opened>().0.lock().unwrap().extend(paths);
            let _ = app.emit("books-opened", ());
        }
    });
}
