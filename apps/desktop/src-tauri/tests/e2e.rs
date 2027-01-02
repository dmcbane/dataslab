//! Drives the real screens in Chrome, with the real commands and a real campaign file. Only the window is
//! missing: this test answers the page's messages over HTTP. What it does is in `apps/desktop/e2e/run.mjs`.

#[path = "../../../../crates/import/tests/made/mod.rs"]
mod sheets;

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use tauri::WebviewWindowBuilder;
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
};
use tauri::webview::InvokeRequest;

type Window = tauri::WebviewWindow<MockRuntime>;

/// Where Tauri serves the app's own pages. Only those may call its commands.
const PAGE: &str = if cfg!(windows) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

fn call(window: &Window, body: &[u8]) -> (u16, Vec<u8>) {
    let request: Value = serde_json::from_slice(body).unwrap();
    let request = InvokeRequest {
        cmd: request["cmd"].as_str().unwrap().to_owned(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: PAGE.parse().unwrap(),
        body: InvokeBody::Json(request["args"].clone()),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_string(),
    };
    match get_ipc_response(window, request) {
        Ok(InvokeResponseBody::Json(body)) => (200, body.into_bytes()),
        Ok(InvokeResponseBody::Raw(body)) => (200, body),
        Err(error) => (500, error.to_string().into_bytes()),
    }
}

/// `/invoke` runs a command; anything else is a file of the built screens.
fn answer(mut stream: TcpStream, window: &Window, dist: &Path, policy: &str) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap() == 0 {
        return;
    }
    let path = line.split_whitespace().nth(1).unwrap().to_owned();
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).unwrap();
        if let Some(value) = header.to_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap();
        }
        if header.trim().is_empty() {
            break;
        }
    }
    let (status, kind, body) = if path == "/invoke" {
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        let (status, body) = call(window, &body);
        (status, "application/json", body)
    } else {
        let file = if path == "/" {
            "index.html"
        } else {
            &path[1..]
        };
        let kind = match Path::new(file).extension().and_then(|e| e.to_str()) {
            Some("html") => "text/html",
            Some("js") => "text/javascript",
            Some("css") => "text/css",
            Some("webp") => "image/webp",
            Some("svg") => "image/svg+xml",
            _ => "application/octet-stream",
        };
        match std::fs::read(dist.join(file)) {
            Ok(body) => (200, kind, body),
            Err(_) => (404, "text/plain", vec![]),
        }
    };
    let sent = write!(
        stream,
        "HTTP/1.1 {status} -\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Content-Security-Policy: {policy}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .and_then(|()| stream.write_all(&body));
    // The browser drops connections it no longer needs, such as when a page closes.
    if let Err(e) = sent
        && !matches!(e.kind(), ErrorKind::BrokenPipe | ErrorKind::ConnectionReset)
    {
        panic!("{path}: {e}");
    }
}

#[test]
#[ignore = "needs Chrome, Node and the built screens: run `make test-app`"]
fn characters_are_made_in_the_app() {
    drive("e2e/run.mjs", "en");
}

#[test]
#[ignore = "needs Chrome, Node and the built screens: run `make test-app`"]
fn everything_can_be_translated() {
    drive("e2e/run.mjs", "x-marked");
}

/// The same character, made in each language.
#[test]
#[ignore = "needs Chrome, Node and the built screens: run `make test-app`"]
fn every_language_stores_the_same() {
    let languages = include_str!("../../src/lang/languages.json");
    for language in serde_json::from_str::<Vec<Value>>(languages).unwrap() {
        drive("e2e/languages.mjs", language["code"].as_str().unwrap());
    }
}

fn drive(script: &str, language: &str) {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dist = here.join("../dist");
    let config: Value =
        serde_json::from_slice(&std::fs::read(here.join("tauri.conf.json")).unwrap()).unwrap();
    // The app's own policy, so the browser refuses here what the window would refuse.
    let policy = config["app"]["security"]["csp"]
        .as_str()
        .unwrap()
        .to_owned();

    let app = dataslab_desktop::configure(mock_builder())
        .build(mock_context(noop_assets()))
        .unwrap();
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let (window, dist, policy): (Window, PathBuf, String) =
                (window.clone(), dist.clone(), policy.clone());
            std::thread::spawn(move || answer(stream.unwrap(), &window, &dist, &policy));
        }
    });

    let temp = tempfile::tempdir().unwrap();
    let sheet = sheets::printed(&[sheets::PAGE]);
    std::fs::write(temp.path().join("sheet.pdf"), sheet).unwrap();
    let letter = sheets::form(&[("Address", "Somewhere")]);
    std::fs::write(temp.path().join("letter.pdf"), letter).unwrap();
    let result = Command::new("node")
        .arg(script)
        .arg(url)
        .arg(temp.path())
        .env("E2E_LANGUAGE", language)
        .current_dir(here.join(".."))
        .status()
        .unwrap();
    assert!(result.success(), "see the messages of {script} above");
}
