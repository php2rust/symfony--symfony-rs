//! The http:// stream wrapper port against PHP's: each recorded case
//! (`tests/data/native_wrapper.json`, `scripts/record.sh
//! http-client-native-wrapper`) is opened again on a server that answers
//! with the same canned bytes, and gives the same raw request, warning,
//! `wrapper_data`, body and notifications.
//!
//! Cases with context options `NativeHttpClient` never sets
//! (`user_agent`, `ignore_errors` off, `auto_decode` on) are left out.
//!
//! Upstream: none

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use php2rs_rustfony_http_client::internal::http_wrapper::{
    self, Failure, HttpContext, Notification,
};
use serde_json::Value as Json;

use crate::http_client_test_case::port_8058;

const PORT: u16 = 8058;

fn base64(text: &str) -> Vec<u8> {
    php2rs_compatibility_tools::value::base64::decode(text.as_bytes())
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

fn context(json: &Json) -> HttpContext {
    let header = match &json["header"] {
        Json::String(text) => text.split("\r\n").map(|h| h.as_bytes().to_vec()).collect(),
        Json::Array(lines) => lines
            .iter()
            .filter_map(Json::as_str)
            .map(|h| h.as_bytes().to_vec())
            .collect(),
        _ => Vec::new(),
    };
    HttpContext {
        protocol_version: match &json["protocol_version"] {
            Json::String(v) => v.clone(),
            Json::Number(n) => n.to_string(),
            _ => "1.1".to_owned(),
        },
        method: json["method"].as_str().unwrap_or("GET").to_owned(),
        content: json["content"]
            .as_str()
            .unwrap_or_default()
            .as_bytes()
            .to_vec(),
        header,
        timeout: json["timeout"].as_f64().unwrap_or(60.0),
        proxy: json["proxy"].as_str().map(str::to_owned),
        request_fulluri: json["request_fulluri"].as_bool().unwrap_or(false),
        ..HttpContext::default()
    }
}

#[test]
#[expect(clippy::too_many_lines, reason = "one loop over the recorded cases")]
fn native_wrapper_cases() {
    let data: Json = serde_json::from_str(include_str!("data/native_wrapper.json")).expect("JSON");
    let answers = data["answers"].as_object().expect("answers").clone();
    let _port = port_8058();
    let listener = TcpListener::bind(("127.0.0.1", PORT)).expect("port 8058");
    let (sender, requests) = mpsc::channel();
    let mut failures = Vec::new();

    for case in data["cases"].as_array().expect("cases") {
        let name = case["name"].as_str().unwrap_or_default();
        let json_context = &case["context"];
        if json_context.get("user_agent").is_some()
            || json_context["ignore_errors"] == Json::Bool(false)
            || json_context["auto_decode"] == Json::Bool(true)
        {
            continue;
        }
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

        let mut notifications = Vec::new();
        let mut notify = |event: Notification| -> Result<(), ()> {
            notifications.push(match event {
                Notification::Connect => (2, 0, 0),
                Notification::Progress { dl_now, dl_size } => (7, dl_now, dl_size),
            });
            Ok(())
        };
        let opened = http_wrapper::open(&url, &context(json_context), &mut notify);

        let mut check = |what: &str, ok: bool, detail: String| {
            if !ok {
                failures.push(format!("{name}: {what}: {detail}"));
            }
        };

        let mut body = Vec::new();
        match opened {
            Ok(mut stream) => {
                check(
                    "opened",
                    case["opened"] == Json::Bool(true),
                    "PHP did not open it".to_owned(),
                );
                let wrapper_data: Vec<String> = stream
                    .wrapper_data
                    .iter()
                    .map(|l| String::from_utf8_lossy(l).into_owned())
                    .collect();
                let expected: Vec<String> = case["wrapper_data"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Json::as_str)
                    .map(str::to_owned)
                    .collect();
                check(
                    "wrapper_data",
                    wrapper_data == expected,
                    format!("{wrapper_data:?} != {expected:?}"),
                );

                let deadline = Instant::now() + Duration::from_secs(2);
                // The recorder stops at a timed-out stream.
                while !stream.eof() && !stream.timed_out() && Instant::now() < deadline {
                    if !stream.ready() {
                        std::thread::sleep(Duration::from_millis(1));
                        continue;
                    }
                    let mut notify = |event: Notification| -> Result<(), ()> {
                        if let Notification::Progress { dl_now, dl_size } = event {
                            notifications.push((7, dl_now, dl_size));
                        }
                        Ok(())
                    };
                    body.extend(stream.read(16372, &mut notify).unwrap_or_default());
                }
                stream.close();
            }
            Err(Failure::Warning(warning)) => {
                let expected = case["warning"][1].as_str().unwrap_or_default();
                check(
                    "warning",
                    warning.message == expected,
                    format!("{:?} != {expected:?}", warning.message),
                );
            }
            Err(Failure::Thrown(thrown)) => check("open", false, format!("{thrown:?}")),
            Err(Failure::Callback(())) => check("open", false, "callback error".to_owned()),
        }

        let expected_body: Vec<u8> = case["reads"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
            .filter(|r| *r != "TIMED OUT")
            .flat_map(base64)
            .collect();
        check(
            "body",
            body == expected_body,
            format!(
                "{:?} != {:?}",
                String::from_utf8_lossy(&body),
                String::from_utf8_lossy(&expected_body)
            ),
        );

        let expected_notifications: Vec<(i64, i64, i64)> = case["notifications"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|n| {
                let code = n[0].as_i64()?;
                matches!(code, 2 | 7)
                    .then(|| (code, n[4].as_i64().unwrap_or(0), n[5].as_i64().unwrap_or(0)))
            })
            .collect();
        check(
            "notifications",
            notifications == expected_notifications,
            format!("{notifications:?} != {expected_notifications:?}"),
        );

        if let Some(server) = server {
            drop(server.join());
            let request = requests
                .recv_timeout(Duration::from_secs(1))
                .unwrap_or_default();
            let expected = case["request"].as_str().map_or_else(Vec::new, base64);
            check(
                "request",
                request == expected,
                format!(
                    "{:?} != {:?}",
                    String::from_utf8_lossy(&request),
                    String::from_utf8_lossy(&expected)
                ),
            );
        }
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
