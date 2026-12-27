//! Serves the core over HTTP so the interface can run in an ordinary browser during
//! development. It is never part of the app. `npm run dev` proxies to it.

use anyhow::Result;
use cho_ai::keys::Keychain;
use cho_ai::Assistant;
use cho_core::{api, Core};
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use tiny_http::{Header, Method, Request, Response, Server};

fn main() -> Result<()> {
    let dir = std::env::var_os("CHO_DATA").map_or_else(|| PathBuf::from(".dev-data"), PathBuf::from);
    let core = Arc::new(Core::open(&dir, "/book")?);
    for path in std::env::args().skip(1) {
        println!("Imported {}", core.import(&PathBuf::from(path))?.title);
    }
    let assistant = Assistant::open(core.clone(), &dir, Box::new(Keychain("cho development".into())))?;
    let server = Server::http("127.0.0.1:4711").map_err(anyhow::Error::from_boxed)?;
    println!("cho dev bridge on http://127.0.0.1:4711, library in {}", dir.display());
    for request in server.incoming_requests() {
        let (core, assistant) = (core.clone(), assistant.clone());
        std::thread::spawn(move || handle(&core, &assistant, request));
    }
    Ok(())
}

/// Answers with one JSON value on each line: `event`s, then a `result` or an `error`.
/// Written by hand because tiny_http holds back small chunks.
fn assist(assistant: &Arc<Assistant>, method: &str, mut request: Request) -> std::io::Result<()> {
    let params = serde_json::from_reader::<_, Value>(request.as_reader()).unwrap_or_default();
    let mut to = request.into_writer();
    write!(to, "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nTransfer-Encoding: chunked\r\n\r\n")?;
    let mut send = |v: Value| {
        let line = format!("{v}\n");
        write!(to, "{:x}\r\n{line}\r\n", line.len())?;
        to.flush()
    };
    let result = assistant.call(method, params, &mut |event| {
        let _ = send(json!({ "event": event }));
    });
    send(match result {
        Ok(value) => json!({ "result": value }),
        Err(error) => json!({ "error": error }),
    })?;
    write!(to, "0\r\n\r\n")?;
    to.flush()
}

fn handle(core: &Core, assistant: &Arc<Assistant>, mut request: Request) {
    let url = request.url().to_string();
    // Other websites cannot send this header without a CORS preflight, which always fails.
    let ours = request.headers().iter().any(|h| h.field.equiv("X-Cho"));
    if let (Some(method), Method::Post, true) = (url.strip_prefix("/api/assist/"), request.method(), ours) {
        let _ = assist(assistant, method, request);
        return;
    }
    let (status, media, body) = if let Some(path) = url.strip_prefix("/book") {
        match core.resource(path) {
            Ok((data, media)) => (200, media, data),
            Err(e) => (404, "text/plain", e.to_string().into_bytes()),
        }
    } else if let (Some(method), Method::Post, true) = (url.strip_prefix("/api/"), request.method(), ours) {
        let result = serde_json::from_reader::<_, Value>(request.as_reader())
            .map_err(Into::into)
            .and_then(|params| api::call(core, method, params));
        match result {
            Ok(value) => (200, "application/json", value.to_string().into_bytes()),
            Err(e) => (400, "application/json", json!(format!("{e:#}")).to_string().into_bytes()),
        }
    } else {
        (404, "text/plain", vec![])
    };
    let header = Header::from_bytes("Content-Type", media).unwrap();
    let _ = request.respond(Response::from_data(body).with_status_code(status).with_header(header));
}
