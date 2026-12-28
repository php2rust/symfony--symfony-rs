//! PHP's stream functions on a user stream wrapper against the recording
//! (`tests/data/user_stream.json`, `scripts/record.sh
//! http-client-user-stream`): the recorder's scripted wrapper, ported,
//! is read through [`UserStream`] with each case's steps, which give the
//! same results and the same wrapper calls.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_http_client::exception::Result;
use php2rs_rustfony_http_client::internal::user_stream::{UserStream, UserWrapper};
use serde_json::{Value as Json, json};

/// The recorder's `Scripted` wrapper.
struct Scripted {
    data: Vec<u8>,
    reads: Vec<i64>,
    pos: usize,
    seekable: bool,
    log: Arc<Mutex<Vec<Json>>>,
}

impl Scripted {
    fn log(&self, entry: Json) {
        self.log
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(entry);
    }
}

fn text(bytes: &[u8]) -> Json {
    Json::String(String::from_utf8_lossy(bytes).into_owned())
}

impl UserWrapper for Scripted {
    fn stream_read(&mut self, count: usize) -> Result<Option<Vec<u8>>> {
        let n = if self.reads.is_empty() {
            i64::try_from(count).unwrap()
        } else {
            self.reads.remove(0)
        };
        if n == -1 {
            self.log(json!(["stream_read", count, false]));
            return Ok(None);
        }
        let n = usize::try_from(n).unwrap().min(count);
        let end = (self.pos + n).min(self.data.len());
        let data = self.data[self.pos..end].to_vec();
        self.pos = end;
        self.log(json!(["stream_read", count, text(&data)]));
        Ok(Some(data))
    }

    fn stream_eof(&mut self) -> bool {
        let eof = self.pos >= self.data.len() && self.reads.is_empty();
        self.log(json!(["stream_eof", eof]));
        eof
    }

    fn stream_tell(&mut self) -> i64 {
        self.log(json!(["stream_tell", self.pos]));
        i64::try_from(self.pos).unwrap()
    }

    fn stream_seek(&mut self, offset: i64, whence: i64) -> Result<bool> {
        let len = i64::try_from(self.data.len()).unwrap();
        let pos = i64::try_from(self.pos).unwrap();
        let target = match whence {
            0 => offset,
            1 => pos + offset,
            _ => len + offset,
        };
        let ok = self.seekable && 0 <= target && target <= len;
        if ok {
            self.pos = usize::try_from(target).unwrap();
        }
        self.log(json!(["stream_seek", offset, whence, ok]));
        Ok(ok)
    }

    fn stream_set_option(&mut self, option: i64, arg1: i64, arg2: Option<i64>) -> bool {
        let ok = option == 1 || option == 4;
        self.log(json!(["stream_set_option", option, arg1, arg2, ok]));
        ok
    }

    fn stream_stat(&mut self) -> Result<Option<PhpArray>> {
        self.log(json!(["stream_stat"]));
        Ok(Some(PhpArray::new()))
    }
}

fn string(value: Option<php2rs_compatibility_tools::value::PhpString>) -> Json {
    value.map_or(Json::Bool(false), |s| text(s.as_bytes()))
}

fn run(stream: &mut UserStream<Scripted>, step: &[Json]) -> Json {
    let int = |i: usize| step[i].as_i64().unwrap();
    match step[0].as_str().unwrap() {
        "fread" => string(stream.fread(usize::try_from(int(1)).unwrap()).unwrap()),
        "fgets" => string(stream.fgets().unwrap()),
        "feof" => json!(stream.feof()),
        "ftell" => json!(stream.ftell()),
        "rewind" => json!(stream.rewind().unwrap()),
        "fseek" => json!(stream.fseek(int(1), int(2)).unwrap()),
        "stream_get_contents" => text(stream.stream_get_contents().unwrap().as_bytes()),
        "stream_set_blocking" => json!(stream.stream_set_blocking(step[1].as_bool().unwrap())),
        "copy" => {
            let to = php2rs_compatibility_tools::value::stream::fopen(b"php://temp", b"w+")
                .unwrap()
                .unwrap();
            let n = stream.stream_copy_to_stream(&to).unwrap();
            php2rs_compatibility_tools::value::stream::rewind(&to).unwrap();
            let copied =
                php2rs_compatibility_tools::value::stream::stream_get_contents(&to, None, -1)
                    .unwrap()
                    .unwrap();
            json!([n, text(copied.as_bytes())])
        }
        other => panic!("unknown step {other}"),
    }
}

#[test]
fn user_stream_cases() {
    let data: Json =
        serde_json::from_str(include_str!("data/user_stream.json")).expect("the recording");
    let mut failures = Vec::new();
    for case in data["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let log = Arc::new(Mutex::new(Vec::new()));
        let mut stream = UserStream::new(Scripted {
            data: case["data"].as_str().unwrap().as_bytes().to_vec(),
            reads: case["reads"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r.as_i64().unwrap())
                .collect(),
            pos: 0,
            seekable: case["seekable"].as_bool().unwrap(),
            log: Arc::clone(&log),
        });
        for (i, step) in case["steps"].as_array().unwrap().iter().enumerate().skip(1) {
            let result = run(&mut stream, step["step"].as_array().unwrap());
            let calls = Json::Array(std::mem::take(
                &mut *log.lock().unwrap_or_else(PoisonError::into_inner),
            ));
            if result != step["result"] {
                failures.push(format!(
                    "{name} step {i} {}: result {result} != {}",
                    step["step"], step["result"]
                ));
            }
            if calls != step["calls"] {
                failures.push(format!(
                    "{name} step {i} {}: calls {calls} != {}",
                    step["step"], step["calls"]
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
