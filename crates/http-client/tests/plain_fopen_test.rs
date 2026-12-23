//! `fopen($url, 'r')` of an `http://` URL, which
//! `php2rust_http_stream::register()` adds, against PHP's: each recorded
//! case (`tests/data/plain_fopen.json`, `scripts/record.sh
//! http-client-plain-fopen`) is opened again on a server that answers
//! with the same canned bytes, and gives the same requests, warnings,
//! meta data, positions, seeks and reads.
//!
//! Not compared: `unread_bytes`, which depends on how the answer arrives.
//!
//! Upstream: none

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use php_value::error_handler::{self, E_ALL, Error};
use php_value::stream::{self, Resource};
use php_value::{PhpArray, Value};
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_http_client::contracts::HttpClientInterface as _;
use symfony_http_client::response::stream_wrapper::StreamWrapper;
use symfony_http_client::{MockHttpClient, MockResponse, ResponseFactory};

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

/// The errors an installed handler got, until they are taken.
#[derive(Clone, Default)]
struct Errors(Arc<Mutex<Vec<Error>>>);

impl Errors {
    /// Runs `f` with the recorder's error handler.
    fn collecting<R>(f: impl FnOnce(&Self) -> R) -> R {
        let errors = Self::default();
        let raised = errors.clone();
        error_handler::with_handler(
            E_ALL,
            move |error| {
                raised
                    .0
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(error.clone());
                Ok(true)
            },
            || f(&errors),
        )
    }

    fn take(&self) -> Json {
        let mut errors = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *errors)
            .iter()
            .map(|e| json!([e.level.constant(), e.message.to_string_lossy()]))
            .collect()
    }
}

/// What the recorder keeps of a case, from this port.
fn run(path: &str, connections: usize) -> Json {
    Errors::collecting(|errors| run_collecting(path, connections, errors))
}

fn run_collecting(path: &str, connections: usize, errors: &Errors) -> Json {
    let recorded: Json = serde_json::from_str(RECORDED).unwrap();
    let port = recorded["port"].as_u64().unwrap();
    let listener = TcpListener::bind(("127.0.0.1", u16::try_from(port).unwrap())).unwrap();
    let server = serve(
        listener,
        recorded["answers"].as_object().unwrap().clone(),
        connections,
    );

    php2rust_http_stream::register();
    let url = format!("http://127.0.0.1:{port}{path}");
    let h: Option<Resource> = stream::fopen(url.as_bytes(), b"r").unwrap();
    let mut case = json!({"path": path, "opened": h.is_some(), "open_warnings": errors.take()});
    if let Some(h) = h {
        let meta = stream::stream_get_meta_data(&h).unwrap();
        case["meta_keys"] = Json::Array(meta.keys().map(|k| json(&k.to_value())).collect());
        case["meta"] = meta_json(&meta, &["unread_bytes"]);
        case["fstat"] = match stream::fstat(&h).unwrap() {
            Some(stat) => meta_json(&stat, &[]),
            None => Json::Bool(false),
        };
        case["ftell"] = json!(stream::ftell(&h).unwrap());
        case["feof"] = json!(stream::feof(&h).unwrap());
        case["fseek_end"] = json!(stream::fseek(&h, 0, stream::SEEK_END).unwrap());
        case["fseek_end_warnings"] = errors.take();
        case["fseek_start"] = json!(stream::fseek(&h, 0, stream::SEEK_SET).unwrap());
        case["fseek_start_warnings"] = errors.take();
        let mut reads = Vec::new();
        while !stream::feof(&h).unwrap() {
            let data = stream::fread(&h, 8192).unwrap();
            reads.push(data.map_or(Json::Bool(false), |d| {
                json!(php_value::base64::encode(d.as_bytes()))
            }));
        }
        drop_last_empty_read(&mut reads);
        case["reads"] = Json::Array(reads);
        case["ftell_after"] = json!(stream::ftell(&h).unwrap());
        let meta = stream::stream_get_meta_data(&h).unwrap();
        case["meta_after"] = meta_json(&meta, &["wrapper_data", "unread_bytes"]);
        case["fflush"] = json!(stream::fflush(&h).unwrap());
        case["fflush_warnings"] = errors.take();
        case["fwrite"] = json!(stream::fwrite(&h, b"x").unwrap());
        case["fwrite_warnings"] = errors.take();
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
        for meta in ["meta", "meta_after"] {
            if let Some(Json::Object(meta)) = case.get_mut(meta) {
                meta.remove("unread_bytes");
            }
        }
        if let Some(Json::Array(reads)) = case.get_mut("reads") {
            drop_last_empty_read(reads);
        }
    }
    case
}

/// Leaves out an empty read at the end: whether `feof()` sees the server's
/// close before that read depends on timing, in PHP too.
fn drop_last_empty_read(reads: &mut Vec<Json>) {
    if reads.last() == Some(&json!("")) {
        reads.pop();
    }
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

/// `fstat()` and `fflush()` of a stream of symfony's `StreamWrapper`: PHP
/// gives what `stream_stat()` answers by position, then by name (the
/// recorded `user_space` shape), and `false` for a wrapper without
/// `stream_flush()`.
#[test]
fn a_response_stream_is_statted_by_its_wrapper() {
    let mut headers = PhpArray::new();
    headers.insert(
        "response_headers",
        Value::Array(PhpArray::list([Value::from("content-length: 5")])),
    );
    let client = MockHttpClient::with_factory(ResponseFactory::sequence(vec![
        MockResponse::new("hello", headers).into(),
    ]));
    let response = client
        .request("GET", b"http://example.com/", PhpArray::new())
        .unwrap();
    let h = StreamWrapper::into_resource(response.to_stream(true).unwrap().unwrap());

    let recorded: Json = serde_json::from_str(RECORDED).unwrap();
    let recorded = &recorded["user_space"];
    let stat = stream::fstat(&h).unwrap().unwrap();
    let keys = |stat: &Json| {
        stat.as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(&recorded["fstat"]), keys(&meta_json(&stat, &[])));
    for (position, name, value) in [(2, "mode", 33060), (7, "size", 5), (9, "mtime", 0)] {
        assert_eq!(
            stat.get(&php_value::Key::Int(position)),
            Some(&Value::Int(value))
        );
        assert_eq!(
            stat.get(&php_value::Key::from(name)),
            Some(&Value::Int(value))
        );
    }
    Errors::collecting(|errors| {
        let flushed = stream::fflush(&h).unwrap();
        assert_eq!(recorded["fflush"], json!([flushed, errors.take()]));
    });
}
