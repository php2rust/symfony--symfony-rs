//! `HtmlErrorRenderer` pages and `FileLinkFormatter` links compared with
//! PHP's (`tests/data/html_renderer.json`, recorded by
//! `scripts/record.sh error-handler-html-renderer`): each case's
//! `FlattenException` is built from the recorded spec, then rendered with
//! debug off, with debug on, and as a body.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_error_handler::error_renderer::html_error_renderer::{
    Debug, Nonce, OutputBuffer,
};
use php2rs_rustfony_error_handler::{FileLinkFormatter, FlattenException, HtmlErrorRenderer};
use serde_json::Value as Json;

fn data() -> Json {
    let text = include_str!("data/html_renderer.json");
    serde_json::from_str(text).expect("recorded JSON")
}

fn string(json: &Json) -> PhpString {
    PhpString::from(json.as_str().unwrap_or_default())
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).expect("hex"))
        .collect()
}

/// `arg_value()` of the recorder.
fn arg(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n
            .as_i64()
            .map_or_else(|| Value::Float(n.as_f64().unwrap_or_default()), Value::Int),
        Json::String(s) => Value::String(PhpString::from(s.as_str())),
        Json::Array(items) => Value::Array(PhpArray::list(items.iter().map(arg))),
        Json::Object(map) => {
            if map.len() == 1 {
                if let Some(class) = map.get("object").and_then(Json::as_str) {
                    return Value::new_object(GenericObject::new(class, PhpArray::new()));
                }
                if let Some(class) = map.get("incomplete").and_then(Json::as_str) {
                    let mut properties = PhpArray::new();
                    properties.insert(
                        "__PHP_Incomplete_Class_Name",
                        Value::String(PhpString::from(class)),
                    );
                    return Value::new_object(GenericObject::new(
                        "__PHP_Incomplete_Class",
                        properties,
                    ));
                }
                if let Some(bytes) = map.get("hex").and_then(Json::as_str) {
                    return Value::String(PhpString::from(hex(bytes).as_slice()));
                }
            }
            let mut array = PhpArray::new();
            for (key, value) in map {
                array.insert(key.as_str(), arg(value));
            }
            Value::Array(array)
        }
    }
}

/// `flatten()` of the recorder.
fn flatten(spec: &Json) -> FlattenException {
    let status_code = spec["status_code"].as_i64().expect("status code");
    let mut e = FlattenException::create_from_throwable(
        &Thrown::new("Exception", "", 0),
        Some(status_code),
        PhpArray::new(),
    );
    e.set_class(spec["class"].as_str().unwrap_or_default());
    let message = match spec.get("message_hex").and_then(Json::as_str) {
        Some(bytes) => PhpString::from(hex(bytes).as_slice()),
        None => string(&spec["message"]),
    };
    e.set_message(message);
    e.set_code(Value::Int(spec["code"].as_i64().unwrap_or_default()));
    e.set_file(string(&spec["file"]));
    let line = spec["line"].as_i64().unwrap_or_default();
    e.set_line(line);
    let trace: Vec<PhpArray> = spec["trace"]
        .as_array()
        .expect("trace")
        .iter()
        .map(|frame| {
            let mut array = PhpArray::new();
            for (key, value) in frame.as_object().expect("frame") {
                let value = if key == "args" {
                    Value::Array(PhpArray::list(
                        value.as_array().expect("args").iter().map(arg),
                    ))
                } else {
                    arg(value)
                };
                array.insert(key.as_str(), value);
            }
            array
        })
        .collect();
    e.set_trace(&trace, Some(string(&spec["file"])), Some(line));
    let mut previous: Option<Arc<FlattenException>> = None;
    for p in spec
        .get("previous")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .rev()
    {
        let mut flat = flatten(p);
        flat.set_previous(previous);
        previous = Some(Arc::new(flat));
    }
    e.set_previous(previous);
    e
}

fn renderer(options: &Json, debug: bool) -> HtmlErrorRenderer {
    let format = options.get("file_link_format").and_then(Json::as_str);
    let renderer = HtmlErrorRenderer::new(Debug::Bool(debug))
        .with_charset(options.get("charset").and_then(Json::as_str))
        .with_file_link_format(FileLinkFormatter::new(Some(
            format.unwrap_or_default().as_bytes(),
        )))
        .with_project_dir(
            options
                .get("project_dir")
                .and_then(Json::as_str)
                .map(PhpString::from),
        )
        .with_output_buffer(OutputBuffer::String(string(
            options.get("output_buffer").unwrap_or(&Json::Null),
        )));
    if let Some(nonces) = options.get("nonces") {
        let nonce = |i: usize| nonces[i].as_str().map(Nonce::from);
        renderer.set_nonce(nonce(0), nonce(1));
    }
    renderer
}

/// The path of the file with a case's `source`, `%SOURCE%` in its spec
/// and its pages.
fn source_file(source: &str) -> String {
    let path = std::env::temp_dir().join(format!(
        "symfony-rs-error-handler-source-{}.php",
        std::process::id()
    ));
    std::fs::write(&path, source).expect("source");
    let path = php2rs_compatibility_tools::value::path::realpath(path.to_string_lossy().as_bytes());
    String::from_utf8(path.expect("a path")).expect("UTF-8")
}

/// The page without the day's ghost shape (none on the recording day).
fn page(page: &PhpString) -> String {
    let page = String::from_utf8_lossy(page.as_bytes()).into_owned();
    let addon = HtmlErrorRenderer::add_element_to_ghost();
    if addon.is_empty() {
        page
    } else {
        page.replace(&addon, "")
    }
}

#[test]
fn pages_match_php() {
    let data = data();
    for case in data["cases"].as_array().expect("cases") {
        let name = case["name"].as_str().unwrap_or_default();
        let source = case["spec"]["source"].as_str().map(source_file);
        let mut spec = case["spec"].clone();
        if let Some(source) = &source {
            spec = serde_json::from_str(
                &spec
                    .to_string()
                    .replace("%SOURCE%", &source.replace('\\', "\\\\")),
            )
            .expect("spec");
        }
        let spec = &spec;
        let page = |rendered: &PhpString| {
            let page = page(rendered);
            match &source {
                Some(source) => {
                    let page = page.replace(source.as_str(), "%SOURCE%");
                    // The page also shows the directory and, in bold, the
                    // name: those of the recorder's file.
                    let (directory, name) = source.rsplit_once('/').expect("a path");
                    page.replace(
                        &format!("{directory}/<strong>{name}</strong>"),
                        "/tmp/<strong>symfony-rs-source.php</strong>",
                    )
                }
                None => page,
            }
        };
        let e = flatten(spec);
        assert_eq!(
            case["status_text"].as_str(),
            std::str::from_utf8(e.get_status_text().as_bytes()).ok(),
            "{name}: status text"
        );
        let options = &spec["renderer"];
        let non_debug = renderer(options, false)
            .render_exception(&e, true)
            .expect("page");
        assert_eq!(
            case["non_debug"].as_str(),
            Some(page(&non_debug).as_str()),
            "{name}: debug off"
        );
        let debug = renderer(options, true)
            .render_exception(&e, true)
            .expect("page");
        assert_eq!(
            case["debug"].as_str(),
            Some(page(&debug).as_str()),
            "{name}: debug on"
        );
        if let Some(body) = case["body"].as_str() {
            let actual = renderer(options, true).get_body(&e).expect("body");
            assert_eq!(body, page(&actual), "{name}: body");
        }
    }
}

#[test]
fn stylesheets_match_php() {
    let data = data();
    let css = |debug| {
        let renderer = HtmlErrorRenderer::new(Debug::Bool(debug));
        String::from_utf8_lossy(renderer.get_stylesheet().as_bytes()).into_owned()
    };
    assert_eq!(
        data["stylesheet"]["non_debug"].as_str(),
        Some(css(false).as_str())
    );
    assert_eq!(
        data["stylesheet"]["debug"].as_str(),
        Some(css(true).as_str())
    );
}

#[test]
fn javascript_matches_php() {
    let renderer = HtmlErrorRenderer::new(Debug::Bool(true));
    assert_eq!(
        data()["javascript"].as_str().map(PhpString::from),
        Some(renderer.get_java_script())
    );
}

#[test]
fn exception_properties_match_php() {
    let mut details = PhpArray::new();
    details.insert(
        "nested",
        Value::Array(PhpArray::list([
            Value::from("value"),
            Value::Int(1),
            Value::Null,
            Value::Float(1.5),
            Value::Bool(true),
        ])),
    );
    let mut thrown = Thrown::new("PropertiesException", "Foo", 0)
        .with_property("details", Value::Array(details));
    for (name, value) in [
        ("\0*\0hidden", Value::from("two\nlines <b>")),
        ("\0PropertiesException\0count", Value::Int(42)),
    ] {
        thrown
            .properties
            .insert(Key::from_bytes(name.as_bytes()), value);
    }
    let renderer = HtmlErrorRenderer::new(Debug::Bool(true));
    renderer.set_nonce(Some("script\"".into()), Some("style&".into()));
    let page = php2rs_rustfony_error_handler::ErrorRendererInterface::render(&renderer, &thrown)
        .expect("render")
        .get_as_string();
    let page = String::from_utf8_lossy(page.as_bytes()).into_owned();
    let start = page
        .find("<details class=\"exception-properties-wrapper\"")
        .expect("properties");
    let end = page[start..].find("</details>").expect("end") + start;

    // Upstream opens the box of a class that is not in `vendor/`; the
    // class of a `Thrown` has no known file.
    let expected = data()["properties"].as_str().expect("properties").replacen(
        "exception-properties-wrapper\" open>",
        "exception-properties-wrapper\">",
        1,
    );
    assert_eq!(expected, dump_ids(&page[start..end]));
}

/// The page with the ids of its dumps as `sf-dump-N`.
fn dump_ids(page: &str) -> String {
    let mut parts = page.split("sf-dump-");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let rest = part.trim_start_matches(|c: char| c.is_ascii_digit());
        out.push_str("sf-dump-");
        if rest.len() < part.len() {
            out.push('N');
        }
        out.push_str(rest);
    }
    out
}

#[test]
fn file_links_match_php() {
    let data = data();
    for case in data["file_links"].as_array().expect("file links") {
        let format = case["format"].as_str();
        let file = case["file"].as_str().unwrap_or_default();
        let line = case["line"].as_i64().unwrap_or_default();
        // A `null` format reads SYMFONY_IDE, unset when recording.
        let mut formatter = FileLinkFormatter::new(Some(format.unwrap_or_default().as_bytes()));
        let expected = case["link"].as_str().map(PhpString::from);
        assert_eq!(
            expected,
            formatter.format(file.as_bytes(), line),
            "{format:?} {file}"
        );
    }
}

#[test]
fn render_sets_the_page_and_debug_headers() {
    let mut thrown = Thrown::new("RuntimeException", "Foo bar/é", 0);
    thrown
        .properties
        .insert("file", Value::String(PhpString::from("/app/src/a b.php")));
    thrown.properties.insert("line", Value::Int(12));
    let renderer = HtmlErrorRenderer::new(Debug::Bool(true));
    let flattened =
        php2rs_rustfony_error_handler::ErrorRendererInterface::render(&renderer, &thrown)
            .expect("render");
    let header = |name: &str| flattened.get_headers().get(&Key::from(name)).cloned();
    let text = |s: &str| Some(Value::String(PhpString::from(s)));
    assert_eq!(text("text/html; charset=UTF-8"), header("Content-Type"));
    assert_eq!(text("Foo%20bar%2F%C3%A9"), header("X-Debug-Exception"));
    assert_eq!(
        text("%2Fapp%2Fsrc%2Fa%20b.php:12"),
        header("X-Debug-Exception-File")
    );
    let page = flattened.get_as_string();
    assert!(
        page.as_bytes()
            .starts_with(b"<!-- Foo bar/\xc3\xa9 (500 Internal Server Error) -->")
    );
}
