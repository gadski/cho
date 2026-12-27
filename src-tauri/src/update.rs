//! New versions of cho: finding, downloading and installing them.
//!
//! cho looks for a new version by itself, and does the rest only when the reader asks.
//! The updater refuses a download that was not signed with the key whose public half is in tauri.conf.json.

use anyhow::{bail, Context, Result};
use cho_ai::keys::Keys;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// What was found, and its bytes once they are downloaded and their signature is checked.
#[derive(Default)]
pub struct Updates(Mutex<Option<(Update, Option<Vec<u8>>)>>);

/// Returns the number of the new version, if there is one.
#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Option<String>, String> {
    check(&app).await.map_err(|e| format!("{e:#}"))
}

/// Downloads the version that was found. Sends the share that has arrived, from 0 to 1.
#[tauri::command]
pub async fn update_download(app: AppHandle, on: Channel<f64>) -> Result<(), String> {
    download(&app, |share| drop(on.send(share))).await.map_err(|e| format!("{e:#}"))
}

/// Puts the downloaded version in place of this one and starts it. Returns only if that failed.
#[tauri::command(async)]
pub fn update_install(app: AppHandle) -> Result<(), String> {
    install(&app).map_err(|e| format!("{e:#}"))?;
    app.restart()
}

async fn check(app: &AppHandle) -> Result<Option<String>> {
    let updater = app
        .updater_builder()
        // For each wait, and not for the whole download, which may be slow.
        .configure_client(|client| client.connect_timeout(Duration::from_secs(20)).read_timeout(Duration::from_secs(30)))
        .build()?;
    let found = updater.check().await?;
    let updates: State<Updates> = app.state();
    let mut kept = updates.0.lock().unwrap();
    let version = found.as_ref().map(|update| update.version.clone());
    // What is already downloaded stays, unless something newer came out.
    if kept.as_ref().map(|(update, _)| &update.version) != version.as_ref() {
        *kept = found.map(|update| (update, None));
    }
    Ok(version)
}

async fn download(app: &AppHandle, mut progress: impl FnMut(f64)) -> Result<()> {
    can_be_replaced(&std::env::current_exe()?)?;
    let updates: State<Updates> = app.state();
    let update = updates.0.lock().unwrap().as_ref().map(|(update, _)| update.clone()).context("There is no new version")?;
    let mut arrived = 0;
    let bytes = update
        .download(
            |more, total| {
                arrived += more;
                if let Some(total) = total.filter(|total| *total > 0) {
                    progress(arrived as f64 / total as f64);
                }
            },
            || {},
        )
        .await?;
    *updates.0.lock().unwrap() = Some((update, Some(bytes)));
    Ok(())
}

fn install(app: &AppHandle) -> Result<()> {
    let updates: State<Updates> = app.state();
    let kept = updates.0.lock().unwrap();
    let Some((update, Some(bytes))) = kept.as_ref() else { bail!("The new version is not downloaded yet") };
    let program = std::env::current_exe()?;
    // Read before the change: macOS may not recognise this process once its files are gone.
    // Without a key, or without leave to read it, there is nothing to hand over.
    let key = crate::keychain().get().ok().flatten();
    update.install(bytes)?;
    if let Some(key) = key {
        if let Err(e) = hand_over(&program, &key) {
            // The new version still works. macOS asks the reader before it may use the key.
            eprintln!("cho: the API key was not handed over: {e:#}");
            let keys = crate::keychain();
            if matches!(keys.get(), Ok(None)) {
                let _ = keys.set(Some(&key));
            }
        }
    }
    Ok(())
}

/// macOS runs an app that was opened from its disk image, or never moved out of Downloads, from a
/// place that cannot be changed.
fn can_be_replaced(program: &Path) -> Result<()> {
    let path = program.to_string_lossy();
    if path.contains("/AppTranslocation/") || path.starts_with("/Volumes/") {
        bail!("Move cho to your Applications folder and open it there, then update");
    }
    Ok(())
}

/// cho has no Apple certificate, so the Keychain knows it only by the fingerprint of its exact build.
/// A new version would be a stranger to the key that this one saved, and macOS would ask for the
/// password of the Mac. So the new version saves the key again itself. It gets it through a pipe,
/// which other programs cannot read.
pub const TAKE_KEY: &str = "--take-key";

fn hand_over(program: &Path, key: &str) -> Result<()> {
    let mut new = Command::new(program).arg(TAKE_KEY).stdin(Stdio::piped()).spawn()?;
    // Dropping the pipe tells the other side that the key is complete.
    let sent = new.stdin.take().context("no pipe")?.write_all(key.as_bytes());
    let start = Instant::now();
    let status = loop {
        if let Some(status) = new.try_wait()? {
            break status;
        }
        if start.elapsed() > Duration::from_secs(15) {
            new.kill()?;
            new.wait()?;
            bail!("the new version did not answer");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    sent?;
    if !status.success() {
        bail!("the new version could not save it");
    }
    Ok(())
}

/// The other side of `hand_over`. Returns the exit code.
pub fn take_key() -> i32 {
    let take = || -> Result<()> {
        let mut key = String::new();
        std::io::stdin().read_to_string(&mut key)?;
        if key.is_empty() {
            bail!("no key came");
        }
        let keys = crate::keychain();
        // Changing the old entry would need the reader's leave. Replacing it does not.
        keys.set(None)?;
        keys.set(Some(&key))?;
        if keys.get()?.as_deref() != Some(key.as_str()) {
            bail!("the Keychain did not keep it");
        }
        Ok(())
    };
    match take() {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("cho: {e:#}");
            1
        }
    }
}

/// Does what the reader does with the button, on a library and a key made for the test.
#[cfg(feature = "rehearse-update")]
pub fn rehearse(app: AppHandle) {
    std::thread::spawn(move || {
        let go = || -> Result<()> {
            if std::env::var_os("CHO_DATA").is_none() {
                bail!("the test needs CHO_DATA, to leave the reader's own library and key alone");
            }
            let core: State<std::sync::Arc<cho_core::Core>> = app.state();
            cho_core::api::call(&core, "settings.set", serde_json::json!({ "key": "rehearsal", "value": "kept" }))?;
            crate::keychain().set(Some("not-a-key"))?;
            let version = tauri::async_runtime::block_on(async {
                let version = check(&app).await?.context("no new version was found")?;
                download(&app, |_| {}).await?;
                anyhow::Ok(version)
            })?;
            eprintln!("cho: installing {version}");
            install(&app)
        };
        match go() {
            Ok(()) => app.restart(),
            Err(e) => {
                eprintln!("cho: the update failed: {e:#}");
                std::process::exit(1);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_where_an_app_cannot_be_replaced() {
        for path in ["/Volumes/cho/cho.app/Contents/MacOS/cho", "/private/var/folders/x/AppTranslocation/1/d/cho.app/Contents/MacOS/cho"] {
            assert!(can_be_replaced(Path::new(path)).is_err(), "{path}");
        }
        for path in ["/Applications/cho.app/Contents/MacOS/cho", "/Users/reader/Applications/cho.app/Contents/MacOS/cho"] {
            assert!(can_be_replaced(Path::new(path)).is_ok(), "{path}");
        }
    }
}
