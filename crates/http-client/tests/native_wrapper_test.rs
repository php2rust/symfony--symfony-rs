//! compatibility-tools' `http://` stream wrapper, which `NativeHttpClient`
//! uses, against PHP's: each recorded case (`tests/data/native_wrapper.json`,
//! `scripts/record.sh http-client-native-wrapper`) is opened again on a
//! server that answers with the same canned bytes, and gives the same raw
//! request, warning, `wrapper_data`, body and notifications.
//!
//! Upstream: none

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use php_value::stream::{self, Resource};
use php_value::{Key, PhpArray, Value, error_handler};
use php2rust_http_stream::{Notification, Notifier, fopen};
use serde_json::{Value as Json, json};

use crate::http_client_test_case::port_8058;

const PORT: u16 = 8058;

fn base64(text: &str) -> Vec<u8> {
    php_value::base64::decode(text.as_bytes())
}

/// The recorder's server: it reads one request, gives it back, and writes
/// the answer for its path, pausing at each `\0PAUSE\0`.
fn serve(
    listener: &TcpListener,
    answers: &serde_json::Map<String, Json>,
    requests: &mpsc::Sender<Vec<u8>>,
) {
    let Ok((mut c, _)) = listener.accept() else {
        return;
    };
    let mut request = Vec::new();
    let mut byte = [0];
    while !request.ends_with(b"\r\n\r\n") && c.read(&mut byte).unwrap_or(0) == 1 {
        request.push(byte[0]);
    }
    let text = String::from_utf8_lossy(&request).to_ascii_lowercase();
    if let Some(length) = text
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"))
        .and_then(|l| l.trim().parse::<usize>().ok())
        .filter(|l| *l > 0)
    {
        let mut body = vec![0; length];
        drop(c.read_exact(&mut body));
        request.extend_from_slice(&body);
    }
    let first = String::from_utf8_lossy(&request)
        .lines()
        .next()
        .unwrap_or_default()
        .to_owned();
    let target = first.split(' ').nth(1).unwrap_or("/");
    let target = target
        .strip_prefix("http://")
        .map_or(target, |rest| &rest[rest.find('/').unwrap_or(rest.len())..]);
    let path = target.split('?').next().unwrap_or("/");
    let answer = answers
        .get(path)
        .or_else(|| answers.get("/"))
        .and_then(Json::as_str)
        .map_or_else(Vec::new, base64);
    drop(requests.send(request));
    for (i, piece) in answer.split_inner(b"\0PAUSE\0").into_iter().enumerate() {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(200));
        }
        drop(c.write_all(&piece));
    }
}

trait SplitInner {
    fn split_inner(&self, separator: &[u8]) -> Vec<Vec<u8>>;
}

impl SplitInner for Vec<u8> {
    fn split_inner(&self, separator: &[u8]) -> Vec<Vec<u8>> {
        let mut pieces = Vec::new();
        let mut rest = self.as_slice();
        while let Some(at) = rest.windows(separator.len()).position(|w| w == separator) {
            pieces.push(rest[..at].to_vec());
            rest = &rest[at + separator.len()..];
        }
        pieces.push(rest.to_vec());
        pieces
    }
}

fn php(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n
            .as_i64()
            .map_or_else(|| Value::Float(n.as_f64().unwrap()), Value::Int),
        Json::String(s) => Value::from(s.as_str()),
        Json::Array(list) => Value::Array(PhpArray::list(list.iter().map(php))),
        Json::Object(map) => {
            let mut array = PhpArray::new();
            for (key, value) in map {
                array.insert(key.as_str(), php(value));
            }
            Value::Array(array)
        }
    }
}

fn notification_json(event: &Notification) -> Json {
    json!([
        event.code as i64,
        event.severity as i64,
        event.message.as_ref().map(|m| m.to_string_lossy()),
        event.message_code,
        event.bytes_transferred,
        event.bytes_max,
    ])
}

/// `stream_get_meta_data($h)[$name]`.
fn meta(h: &Resource, name: &str) -> Value {
    let data = stream::stream_get_meta_data(h).unwrap();
    data.get(&Key::from(name)).cloned().unwrap_or_default()
}

/// The recorder's read loop: the whole body, until the end, 2 seconds or a
/// timed-out stream.
fn read(h: &Resource) -> Vec<u8> {
    stream::stream_set_blocking(h, false).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut body = Vec::new();
    while !stream::feof(h).unwrap() && Instant::now() < deadline {
        stream::stream_select(&mut vec![h.clone()], Some(0), 50_000).unwrap();
        let data = stream::fread(h, 16372).unwrap();
        if meta(h, "timed_out") == Value::Bool(true) {
            break;
        }
        body.extend(data.map_or_default(|data| data.as_bytes().to_vec()));
    }
    stream::fclose(h).unwrap();
    body
}

fn lines(value: &Value) -> Json {
    let lines = value.as_array().unwrap().values();
    lines
        .map(|line| line.to_php_string().unwrap().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn native_wrapper_cases() {
    let data: Json = serde_json::from_str(include_str!("data/native_wrapper.json")).expect("JSON");
    let answers = data["answers"].as_object().expect("answers").clone();
    let _port = port_8058();
    let listener = TcpListener::bind(("127.0.0.1", PORT)).expect("port 8058");
    let (sender, requests) = mpsc::channel();
    let mut failures = Vec::new();

    for case in data["cases"].as_array().expect("cases") {
        let path = case["path"].as_str().unwrap_or_default();
        let local = !path.starts_with("http");
        let url = if let Some(userinfo) = path.strip_prefix('@') {
            format!("http://{userinfo}@127.0.0.1:{PORT}/")
        } else if local {
            format!("http://127.0.0.1:{PORT}{path}")
        } else {
            path.to_owned()
        };
        let server = local.then(|| {
            let listener = listener.try_clone().expect("listener");
            let answers = answers.clone();
            let sender = sender.clone();
            std::thread::spawn(move || serve(&listener, &answers, &sender))
        });

        let events = Arc::new(Mutex::new(Vec::new()));
        let notifier = {
            let events = Arc::clone(&events);
            Notifier::new(move |event| {
                events.lock().unwrap().push(notification_json(event));
                Ok(())
            })
        };
        let mut options = PhpArray::new();
        options.insert("http", php(&case["context"]));
        let context = stream::stream_context_create(&options).unwrap();
        let (h, errors) = error_handler::collect(|| {
            fopen(url.as_bytes(), b"r", Some(&context), Some(&notifier)).unwrap()
        });
        // The recorder keeps the last one.
        let warning = errors.last().map_or(Json::Null, |e| {
            json!([e.level.constant(), e.message.to_string_lossy()])
        });
        let opened = h.is_some();
        let wrapper_data = h
            .as_ref()
            .map_or(Json::Null, |h| lines(&meta(h, "wrapper_data")));
        let body = h.as_ref().map_or_default(read);
        let request = server.map(|server| {
            drop(server.join());
            requests
                .recv_timeout(Duration::from_secs(1))
                .unwrap_or_default()
        });

        let recorded_body: Vec<u8> = case["reads"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
            .filter(|r| *r != "TIMED OUT")
            .flat_map(base64)
            .collect();
        let expected = json!({
            "opened": case["opened"],
            "warning": case["warning"],
            "wrapper_data": case["wrapper_data"],
            "body": String::from_utf8_lossy(&recorded_body),
            "notifications": case["notifications"],
            "request": case["request"],
        });
        let actual = json!({
            "opened": opened,
            "warning": warning,
            "wrapper_data": wrapper_data,
            "body": String::from_utf8_lossy(&body),
            "notifications": *events.lock().unwrap(),
            "request": request.map(|r| php_value::base64::encode(&r)),
        });
        if actual != expected {
            failures.push(format!("{}:\n {actual}\n!= {expected}", case["name"]));
        }
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
