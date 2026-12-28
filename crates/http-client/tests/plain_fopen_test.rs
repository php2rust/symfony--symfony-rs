//! `fopen($url, 'r')` of an `http://` URL against PHP's: each recorded
//! case (`tests/data/plain_fopen.json`, `scripts/record.sh
//! http-client-plain-fopen`) is opened again on a server that answers
//! with the same canned bytes, and gives the same requests, warnings,
//! meta data, positions, seeks, reads and end flags.
//!
//! What the reads give depends on when the server closes the connection.
//! The recorder fixes that order with waits: the server has done all its
//! steps before the reader goes on, after `fopen()` or after the first
//! read, or the server closes the connection after the reads (`waits`
//! in the recording). Here the reader waits for the server's thread at
//! the same places, so no case depends on how fast that thread runs.
//!
//! Not compared: `unread_bytes` (PHP's read buffer, which php-value does
//! not copy).
//!
//! Upstream: none

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Mutex, PoisonError, mpsc};
use std::thread;

use php2rs_compatibility_tools::value::stream::{self, Resource};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_http_client::contracts::HttpClientInterface as _;
use php2rs_rustfony_http_client::internal::plain_fopen;
use php2rs_rustfony_http_client::response::stream_wrapper::StreamWrapper;
use php2rs_rustfony_http_client::{MockHttpClient, MockResponse, ResponseFactory};
use rstest::rstest;
use serde_json::{Value as Json, json};

const RECORDED: &str = include_str!("data/plain_fopen.json");

/// One test at a time on the recorder's port.
static PORT: Mutex<()> = Mutex::new(());

fn base64(text: &str) -> Vec<u8> {
    php2rs_compatibility_tools::value::base64::decode(text.as_bytes())
}

/// The server's thread, and what lets it go on to its second step.
struct Server {
    go: mpsc::Sender<()>,
    thread: Option<thread::JoinHandle<Vec<String>>>,
    /// The requests, once the thread has ended.
    requests: Vec<String>,
}

impl Server {
    /// Lets the server do the rest of its steps and waits for its end,
    /// where the recorder's reader waits 300 ms: after this, the server
    /// has closed its connections. Before this, a server with a second
    /// step keeps its connection open.
    fn finish(&mut self) {
        if let Some(thread) = self.thread.take() {
            // A server with no second step does not wait for this.
            let _ = self.go.send(());
            self.requests = thread.join().unwrap();
        }
    }
}

/// The recorder's server for `connections` requests: it gives each
/// request back and writes the answer for its path. For a path with a
/// second step (`second`), it then waits for [`Server::finish()`], as the
/// recorder's server waits 100 ms, and writes that step. Then it closes
/// the connection.
fn serve(
    listener: TcpListener,
    answers: serde_json::Map<String, Json>,
    second: serde_json::Map<String, Json>,
    connections: usize,
) -> Server {
    let (go, wait) = mpsc::channel();
    let thread = thread::spawn(move || {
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
            if let Some(more) = second.get(&path).and_then(Json::as_str) {
                let _ = wait.recv();
                drop(c.write_all(&base64(more)));
            }
            requests.push(php2rs_compatibility_tools::value::base64::encode(&request));
        }
        requests
    });
    Server {
        go,
        thread: Some(thread),
        requests: Vec::new(),
    }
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
    let list = array.keys().enumerate().all(|(i, k)| {
        *k == php2rs_compatibility_tools::value::Key::Int(i64::try_from(i).unwrap_or(-1))
    });
    if list && !array.is_empty() {
        return Json::Array(array.values().map(json).collect());
    }
    let mut map = serde_json::Map::new();
    for (key, value) in array.iter() {
        let key = match key {
            php2rs_compatibility_tools::value::Key::Int(i) => i.to_string(),
            php2rs_compatibility_tools::value::Key::Str(s) => {
                String::from_utf8_lossy(s.as_bytes()).into_owned()
            }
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
    let mut server = serve(
        listener,
        recorded["answers"].as_object().unwrap().clone(),
        recorded["second"].as_object().unwrap().clone(),
        connections,
    );
    // Where the reader waits for the server: `after_open`, `after_read`
    // or `never` (the server closes the connection after the reads).
    let waits = recorded["waits"][path].as_str().unwrap().to_owned();

    plain_fopen::register();
    stream::take_warnings();
    let url = format!("http://127.0.0.1:{port}{path}");
    let h: Option<Resource> = stream::fopen(url.as_bytes(), b"r").unwrap();
    let mut case = json!({"path": path, "opened": h.is_some(), "open_warnings": warnings()});
    if waits == "after_open" {
        server.finish();
    }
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
        case["fseek_end_warnings"] = warnings();
        case["fseek_start"] = json!(stream::fseek(&h, 0, stream::SEEK_SET).unwrap());
        case["fseek_start_warnings"] = warnings();
        let mut reads = Vec::new();
        let mut eof_flags = Vec::new();
        while !stream::feof(&h).unwrap() {
            let data = stream::fread(&h, 8192).unwrap();
            reads.push(data.map_or(Json::Bool(false), |d| {
                json!(php2rs_compatibility_tools::value::base64::encode(
                    d.as_bytes()
                ))
            }));
            if waits == "after_read" {
                server.finish();
            }
            let meta = stream::stream_get_meta_data(&h).unwrap();
            eof_flags.push(
                meta.get(&php2rs_compatibility_tools::value::Key::from("eof"))
                    .map_or(Json::Null, json),
            );
        }
        case["reads"] = Json::Array(reads);
        case["eof_flags"] = Json::Array(eof_flags);
        case["ftell_after"] = json!(stream::ftell(&h).unwrap());
        let meta = stream::stream_get_meta_data(&h).unwrap();
        case["meta_after"] = meta_json(&meta, &["wrapper_data", "unread_bytes"]);
        case["fflush"] = json!(stream::fflush(&h).unwrap());
        case["fflush_warnings"] = warnings();
        case["fwrite"] = json!(stream::fwrite(&h, b"x").unwrap());
        case["fwrite_warnings"] = warnings();
        stream::fclose(&h).unwrap();
    }
    server.finish();
    case["requests"] = json!(server.requests);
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
#[case::two_parts("/two-parts", 1)]
#[case::two_parts_chunked("/two-parts-chunked", 1)]
#[case::body_apart("/body-apart", 1)]
#[case::body_apart_chunked("/body-apart-chunked", 1)]
#[case::late_close("/late-close", 1)]
#[case::late_close_chunked("/late-close-chunked", 1)]
#[case::open_after_last_chunk("/open-after-last-chunk", 1)]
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
            stat.get(&php2rs_compatibility_tools::value::Key::Int(position)),
            Some(&Value::Int(value))
        );
        assert_eq!(
            stat.get(&php2rs_compatibility_tools::value::Key::from(name)),
            Some(&Value::Int(value))
        );
    }
    assert_eq!(
        recorded["fflush"],
        json!([stream::fflush(&h).unwrap(), warnings()])
    );
}
