//! The logs tab of `HtmlErrorRenderer`'s page (`views/logs.html.php`),
//! compared with PHP's (`tests/data/logs_view.json`, recorded by
//! `scripts/record.sh error-handler-logs-view`): each case's records,
//! given by a debug logger, rendered on the page of an exception with no
//! file and no trace, the tab cut out as the recorder cuts it.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::object::GenericObject;
use php_value::{Key, PhpArray, PhpString, Thrown, Value};
use rstest::{fixture, rstest};
use serde_json::Value as Json;
use symfony_error_handler::error_renderer::html_error_renderer::{Debug, DebugLogger};
use symfony_error_handler::exception::silenced_error_context::SilencedErrorContext;
use symfony_error_handler::{FlattenException, HtmlErrorRenderer};

#[fixture]
fn data() -> Json {
    serde_json::from_str(include_str!("data/logs_view.json")).expect("recorded JSON")
}

/// A debug logger that gives recorded records.
struct RecordedLogger {
    logs: Vec<PhpArray>,
    errors: i64,
}

impl DebugLogger for RecordedLogger {
    fn get_logs(&self) -> Vec<PhpArray> {
        self.logs.clone()
    }

    fn count_errors(&self) -> i64 {
        self.errors
    }
}

/// `context_value()` of the recorder.
fn value(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n
            .as_i64()
            .map_or_else(|| Value::Float(n.as_f64().unwrap_or_default()), Value::Int),
        Json::String(s) => Value::String(PhpString::from(s.as_str())),
        Json::Array(items) => Value::Array(PhpArray::list(items.iter().map(value))),
        Json::Object(map) => {
            if map.len() == 1 {
                if let Some(severity) = map.get("silenced").and_then(Json::as_i64) {
                    return Value::new_object(SilencedErrorContext::new(
                        severity,
                        "/app/src/Foo.php",
                        12,
                    ));
                }
                if let Some(severity) = map.get("error_exception").and_then(Json::as_i64) {
                    let mut properties = PhpArray::new();
                    properties.insert(Key::from_bytes(b"\0*\0severity"), Value::Int(severity));
                    return Value::new_object(GenericObject::new("ErrorException", properties));
                }
            }
            let mut array = PhpArray::new();
            for (key, item) in map {
                let key = key
                    .parse::<i64>()
                    .map_or_else(|_| Key::from(key.as_str()), Key::Int);
                array.insert(key, value(item));
            }
            Value::Array(array)
        }
    }
}

/// The recorder's cut: from the first `<div class="tab ` to the last
/// `<div class="tab">` before `Stack Trace`.
fn logs_tab(page: &[u8]) -> Vec<u8> {
    let find = |haystack: &[u8], needle: &[u8]| {
        haystack
            .windows(needle.len())
            .position(|window| window == needle)
            .expect("marker")
    };
    let start = find(page, b"<div class=\"tab ");
    let before = &page[..find(page, b"Stack Trace")];
    let end = before
        .windows(b"<div class=\"tab\">".len())
        .rposition(|window| window == b"<div class=\"tab\">")
        .expect("Stack Trace tab");
    page[start..end].to_vec()
}

#[rstest]
#[case::no_logs("no logs")]
#[case::with_channel("with channel")]
#[case::without_channel("without channel")]
fn test_logs_tab(data: Json, #[case] name: &str) {
    let case = &data[name];
    let logs = case["logs"]
        .as_array()
        .expect("logs")
        .iter()
        .map(|log| match value(log) {
            Value::Array(log) => log,
            _ => unreachable!("a record is an object"),
        })
        .collect();
    let logger = RecordedLogger {
        logs,
        errors: case["errors"].as_i64().expect("errors"),
    };
    let renderer = HtmlErrorRenderer::new(Debug::Bool(true)).with_logger(Some(Arc::new(logger)));
    let mut exception = FlattenException::create_from_throwable(
        &Thrown::new("RuntimeException", "Foo", 0),
        None,
        PhpArray::new(),
    );
    exception.set_trace(&[], Some(PhpString::from("/app/src/Kernel.php")), Some(10));
    let page = renderer.render_exception(&exception, false).expect("page");
    assert_eq!(
        String::from_utf8_lossy(&logs_tab(page.as_bytes())),
        case["tab"].as_str().expect("tab")
    );
}
