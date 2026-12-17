//! `fopen($url, 'r')` of an `http://` URL against PHP's: each recorded
//! case (`tests/data/plain_fopen.json`, `scripts/record.sh
//! http-client-plain-fopen`) is opened again on a server that answers
//! with the same canned bytes, and gives the same requests, warnings,
//! meta data, positions, seeks and reads.
//!
//! Not compared: `unread_bytes` (PHP's read buffer, which php-value does
//! not copy) and `fstat()` (php-value has none; `normalizeBody()` reads
//! `seekable` instead).
//!
//! Upstream: none

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Mutex, PoisonError};
use std::thread;

use php_value::stream::{self, Resource};
use php_value::{PhpArray, Value};
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_http_client::internal::plain_fopen;

const RECORDED: &str = include_str!("data/plain_fopen.json");

/// One test at a time on the recorder's port.
static PORT: Mutex<()> = Mutex::new(());

fn base64(text: &str) -> Vec<u8> {
    php_value::base64::decode(text.as_bytes())
}

/// The recorder's server for `connections` requests: it gives each
/// request back and writes the answer for its path.
fn serve(
    listener: TcpListener,
    answers: serde_json::Map<String, Json>,
    connections: usize,
) -> thread::JoinHandle<Vec<String>> {
    thread::spawn(move || {
        let mut requests = Vec::new();
        for _ in 0..connections {
            let Ok((mut c, _)) = listener.accept() else {
                break;
            };
            let mut request = Vec::new();
            let mut byte = [0];
            while !request.ends_with(b"\r\n\r\n") && c.read(&mut byte).unwrap_or(0) == 1 {
                request.push(byte[0]);
            }
            let text = String::from_utf8_lossy(&request).into_owned();
            let path = text
                .split(' ')
                .nth(1)
                .unwrap_or("/")
                .split('?')
                .next()
                .unwrap_or("/")
                .to_owned();
            let answer = answers
                .get(&path)
                .or_else(|| answers.get("/"))
                .and_then(Json::as_str)
                .map_or_else(Vec::new, base64);
            drop(c.write_all(&answer));
            requests.push(php_value::base64::encode(&request));
        }
        requests
    })
}

/// A PHP value as the recorder's JSON shows it.
fn json(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
        Value::String(s) => json!(String::from_utf8_lossy(s.as_bytes())),
        Value::Array(array) => meta_json(array, &[]),
        other => json!(format!("{other:?}")),
    }
}

/// An array as JSON (a list when its keys are 0, 1, ...), without `skip`.
fn meta_json(array: &PhpArray, skip: &[&str]) -> Json {
    let list = array
        .keys()
        .enumerate()
        .all(|(i, k)| *k == php_value::Key::Int(i64::try_from(i).unwrap_or(-1)));
    if list && !array.is_empty() {
        return Json::Array(array.values().map(json).collect());
    }
    let mut map = serde_json::Map::new();
    for (key, value) in array.iter() {
        let key = match key {
            php_value::Key::Int(i) => i.to_string(),
            php_value::Key::Str(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
        };
        if !skip.contains(&key.as_str()) {
            map.insert(key, json(value));
        }
    }
    Json::Object(map)
}

fn warnings() -> Json {
    Json::Array(
        stream::take_warnings()
            .into_iter()
            .map(|w| json!([2, w]))
            .collect(),
    )
}

/// What the recorder keeps of a case, from this port.
fn run(path: &str, connections: usize) -> Json {
    let recorded: Json = serde_json::from_str(RECORDED).unwrap();
    let port = recorded["port"].as_u64().unwrap();
    let listener = TcpListener::bind(("127.0.0.1", u16::try_from(port).unwrap())).unwrap();
    let server = serve(
        listener,
        recorded["answers"].as_object().unwrap().clone(),
        connections,
    );

    plain_fopen::register();
    stream::take_warnings();
    let url = format!("http://127.0.0.1:{port}{path}");
    let h: Option<Resource> = stream::fopen(url.as_bytes(), b"r").unwrap();
    let mut case = json!({"path": path, "opened": h.is_some(), "open_warnings": warnings()});
    if let Some(h) = h {
        let meta = stream::stream_get_meta_data(&h).unwrap();
        case["meta_keys"] = Json::Array(meta.keys().map(|k| json(&k.to_value())).collect());
        case["meta"] = meta_json(&meta, &["unread_bytes"]);
        case["ftell"] = json!(stream::ftell(&h).unwrap());
        case["feof"] = json!(stream::feof(&h).unwrap());
        case["fseek_end"] = json!(stream::fseek(&h, 0, stream::SEEK_END).unwrap());
        case["fseek_end_warnings"] = warnings();
        case["fseek_start"] = json!(stream::fseek(&h, 0, stream::SEEK_SET).unwrap());
        case["fseek_start_warnings"] = warnings();
        let mut reads = Vec::new();
        while !stream::feof(&h).unwrap() {
            let data = stream::fread(&h, 8192).unwrap();
            reads.push(data.map_or(Json::Bool(false), |d| {
                json!(php_value::base64::encode(d.as_bytes()))
            }));
        }
        case["reads"] = Json::Array(reads);
        case["ftell_after"] = json!(stream::ftell(&h).unwrap());
        let meta = stream::stream_get_meta_data(&h).unwrap();
        case["meta_after"] = meta_json(&meta, &["wrapper_data", "unread_bytes"]);
        case["fwrite"] = json!(stream::fwrite(&h, b"x").unwrap());
        case["fwrite_warnings"] = warnings();
        stream::fclose(&h).unwrap();
    }
    case["requests"] = json!(server.join().unwrap());
    case
}

/// The recorded case, with what is not compared left out.
fn recorded(path: &str) -> Json {
    let recorded: Json = serde_json::from_str(RECORDED).unwrap();
    let mut case = recorded["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["path"] == path)
        .unwrap()
        .clone();
    if let Some(case) = case.as_object_mut() {
        case.remove("fstat");
        for meta in ["meta", "meta_after"] {
            if let Some(Json::Object(meta)) = case.get_mut(meta) {
                meta.remove("unread_bytes");
            }
        }
    }
    case
}

#[rstest]
#[case::root("/", 1)]
#[case::file_path("/a/b.png", 1)]
#[case::query("/a/b.png?x=1", 1)]
#[case::chunked("/chunked", 1)]
#[case::not_found("/404", 1)]
#[case::server_error("/500", 1)]
#[case::redirect("/301", 2)]
#[case::http_1_0("/http10", 1)]
#[case::gzip("/gzip", 1)]
fn plain_fopen_case(#[case] path: &str, #[case] connections: usize) {
    let _port = PORT.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(recorded(path), run(path, connections));
}
