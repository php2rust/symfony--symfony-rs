//! Port of Symfony\Component\ErrorHandler\Tests\ErrorRenderer\HtmlErrorRendererTest.php.
//!
//! The throwables are [`Thrown`] values whose file and line are this
//! file's; `testRendersStackWithoutBinaryStrings` gives its trace the
//! frames PHP records for the two helper methods. The PHP file whose code
//! `testCodeExcerpts*` show is upstream's `Tests/Fixtures/highlight.php`:
//! these tests skip, with a note, when `upstream/` is not fetched.
//!
//! `testCodeExcerptsDoNotUseInlineStyles` sets PHP's `highlight.*`
//! colours in one of its data sets: the port has no such settings, so it
//! has the default colours only.
//!
//! Upstream: symfony/error-handler Tests/ErrorRenderer/HtmlErrorRendererTest.php

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use php2rs_compatibility_tools::php_array;
use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_error_handler::error_renderer::html_error_renderer::{
    Debug, DebugLogger, Nonce, OutputBuffer,
};
use php2rs_rustfony_error_handler::{
    ErrorRendererInterface, FileLinkFormatter, FlattenException, HtmlErrorRenderer, Throwable, php,
};
use rstest::rstest;

/// `__DIR__`.
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");
const CLASS: &str = "Symfony\\Component\\ErrorHandler\\Tests\\ErrorRenderer\\HtmlErrorRendererTest";

fn thrown(class: &str, message: &str, line: u32) -> Thrown {
    let mut thrown = Thrown::new(class, message, 0);
    thrown.properties.insert(
        "file",
        Value::String(PhpString::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/html_error_renderer_test.rs"
        ))),
    );
    thrown
        .properties
        .insert("line", Value::Int(i64::from(line)));
    thrown
}

/// `assertStringMatchesFormat()` for formats with `%A` (any text).
fn matches_format(format: &str, text: &str) -> bool {
    let parts: Vec<&str> = format.split("%A").collect();
    let Some((first, rest)) = parts.split_first() else {
        return false;
    };
    let Some(mut remaining) = text.strip_prefix(first) else {
        return false;
    };
    let Some((last, middle)) = rest.split_last() else {
        return remaining.is_empty();
    };
    for part in middle {
        match remaining.find(part) {
            Some(at) => remaining = &remaining[at + part.len()..],
            None => return false,
        }
    }
    remaining.ends_with(last)
}

fn render(renderer: &HtmlErrorRenderer, exception: &dyn Throwable) -> String {
    let flattened = renderer.render(exception).expect("render");
    String::from_utf8_lossy(flattened.get_as_string().as_bytes()).into_owned()
}

#[test]
fn testRender() {
    let expected_debug = "<!-- Foo (500 Internal Server Error) -->\n<!DOCTYPE html>\n<html lang=\"en\">\n%A<title>Foo (500 Internal Server Error)</title>\n%A<div class=\"trace trace-as-html\" id=\"trace-box-1\">%A\n<!-- Foo (500 Internal Server Error) -->";
    let expected_non_debug = "<!DOCTYPE html>\n<html lang=\"en\">\n%A<title>An Error Occurred: Internal Server Error</title>\n%A<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\" />\n%A<h2>The server returned a \"500 Internal Server Error\".</h2>%A";

    // ->render() returns the HTML content WITH stack traces in debug mode
    let exception = thrown("RuntimeException", "Foo", line!());
    let rendered = render(&HtmlErrorRenderer::new(Debug::Bool(true)), &exception);
    assert!(matches_format(expected_debug, &rendered), "{rendered}");

    // ->render() returns the HTML content WITHOUT stack traces in non-debug mode
    let rendered = render(&HtmlErrorRenderer::new(Debug::Bool(false)), &exception);
    assert!(matches_format(expected_non_debug, &rendered), "{rendered}");
}

/// `provideFileLinkFormats()`: format, with `SYMFONY_IDE`, expected text.
const FILE_LINK_FORMATS: [(&str, bool, &str); 4] = [
    // file link format set as known IDE with SYMFONY_IDE
    ("vscode", true, "href=\"vscode://file/"),
    // file link format set as a raw format with SYMFONY_IDE
    (
        "phpstorm://open?file=%f&line=%l",
        true,
        "href=\"phpstorm://open?file=",
    ),
    // file link format set as known IDE without SYMFONY_IDE
    ("vscode", false, "href=\"vscode://file/"),
    // file link format set as a raw format without SYMFONY_IDE
    (
        "phpstorm://open?file=%f&line=%l",
        false,
        "href=\"phpstorm://open?file=",
    ),
];

#[test]
fn testFileLinkFormat() {
    let exception = thrown("ErrorException", "Notice", line!());
    for (file_link_format, with_symfony_ide, expected) in FILE_LINK_FORMATS {
        if with_symfony_ide {
            symfony_console::env::set_env("SYMFONY_IDE", Some(file_link_format));
        }
        let formatter = FileLinkFormatter::new(if with_symfony_ide {
            None
        } else {
            Some(file_link_format.as_bytes())
        });
        let error_renderer =
            HtmlErrorRenderer::new(Debug::Bool(true)).with_file_link_format(formatter);

        let rendered = render(&error_renderer, &exception);
        assert!(
            rendered.contains(&format!("{expected}{DIR}")),
            "{file_link_format}"
        );
        symfony_console::env::set_env("SYMFONY_IDE", None);
    }
}

/// A `RuntimeException` thrown by `buildRuntimeException()`, called from
/// `getRuntimeException($binaryData)`, with its trace's arguments.
struct WithTrace {
    thrown: Thrown,
    binary_data: Vec<u8>,
}

impl Throwable for WithTrace {
    fn class(&self) -> String {
        self.thrown.class()
    }

    fn message(&self) -> PhpString {
        self.thrown.message()
    }

    fn file(&self) -> PhpString {
        self.thrown.file()
    }

    fn line(&self) -> i64 {
        self.thrown.line()
    }

    fn trace(&self) -> Vec<PhpArray> {
        let frame = |function: &str, line: i64, arg: Value| {
            let mut frame = PhpArray::new();
            frame.insert("file", Value::String(self.thrown.file()));
            frame.insert("line", Value::Int(line));
            frame.insert("function", Value::from(function));
            frame.insert("class", Value::from(CLASS));
            frame.insert("type", Value::from("->"));
            frame.insert("args", Value::Array(PhpArray::list([arg])));
            frame
        };
        vec![
            frame(
                "buildRuntimeException",
                self.thrown.line() + 1,
                Value::from("FooException"),
            ),
            frame(
                "getRuntimeException",
                self.thrown.line() + 2,
                Value::String(PhpString::from(self.binary_data.as_slice())),
            ),
        ]
    }
}

#[test]
fn testRendersStackWithoutBinaryStrings() {
    // The start of a PNG file (Fixtures/pixel.png).
    let binary_data = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01".to_vec();
    let exception = WithTrace {
        thrown: thrown("RuntimeException", "FooException", line!()),
        binary_data,
    };

    let rendered = render(&HtmlErrorRenderer::new(Debug::Bool(true)), &exception);

    assert!(
        rendered.contains("buildRuntimeException('FooException')"),
        "->render() contains the method call with \"FooException\""
    );

    assert!(
        rendered.contains("getRuntimeException(binary string)"),
        "->render() contains the method call with \"binary string\" replacement"
    );

    assert!(
        rendered.contains("<span class=\"trace-arg-object\">binary string</span>"),
        "->render() returns the HTML content with \"binary string\" replacement"
    );
}

/// `createDebugLogger($message)`.
struct RecordedLogger(&'static str);

impl DebugLogger for RecordedLogger {
    fn get_logs(&self) -> Vec<PhpArray> {
        let record = |message: &str, context: PhpArray| {
            let mut record = PhpArray::new();
            record.insert("timestamp", Value::Int(0));
            record.insert(
                "timestamp_rfc3339",
                Value::from("1970-01-01T00:00:00.000+00:00"),
            );
            record.insert("message", Value::from(message));
            record.insert("priority", Value::Int(200));
            record.insert("priorityName", Value::from("INFO"));
            record.insert("channel", Value::from("request"));
            record.insert("context", Value::Array(context));
            record
        };
        let mut context = PhpArray::new();
        context.insert("foo", Value::from("bar"));
        vec![
            record(self.0, context),
            record("Without context", PhpArray::new()),
        ]
    }

    fn count_errors(&self) -> i64 {
        0
    }
}

fn header(exception: &FlattenException, name: &str) -> Option<Value> {
    exception.get_headers().get(&Key::from(name)).cloned()
}

fn body(renderer: &HtmlErrorRenderer, exception: &FlattenException) -> String {
    String::from_utf8_lossy(renderer.get_body(exception).expect("body").as_bytes()).into_owned()
}

#[rstest]
#[case(None, "composer")]
#[case(Some(""), "composer")]
#[case(Some("symfony"), "symfony composer")]
#[case(Some("symfony-local"), "symfony-local composer")]
#[case(Some("symfony<&>\""), "symfony<&>\" composer")]
#[case(Some("0"), "0 composer")]
fn testComposerHintsUseSymfonyCli(#[case] binary_name: Option<&str>, #[case] prefix: &str) {
    symfony_console::env::set_server("SYMFONY_CLI_BINARY_NAME", binary_name);

    let message = "Try running \"composer require acme/<package>\". Already suggested \"symfony composer require acme/ready\".";
    let previous_message = "Try running \"composer require acme/previous\".";
    let mut exception = thrown("RuntimeException", message, line!());
    exception.previous = Some(Box::new(thrown("Error", previous_message, line!())));
    let renderer = HtmlErrorRenderer::new(Debug::Bool(true));
    let rendered = renderer.render(&exception).expect("render");
    let html = String::from_utf8_lossy(rendered.get_as_string().as_bytes()).into_owned();
    let prefix = String::from_utf8(php::escape(prefix.as_bytes(), "UTF-8")).expect("UTF-8");

    assert!(html.contains(&format!(
        "class=\"exc-item-message\">Try running &quot;{prefix} require acme/&lt;package&gt;&quot;."
    )));
    assert!(html.contains(&format!(
        "class=\"exc-item-message\">Try running &quot;{prefix} require acme/previous&quot;."
    )));
    assert!(html.contains("&quot;symfony composer require acme/ready&quot;"));
    assert!(!html.contains("symfony symfony composer"));
    let previous = rendered.get_previous().expect("previous");
    assert_eq!(
        previous_message.as_bytes(),
        previous.get_message().as_bytes()
    );
    assert_eq!(message.as_bytes(), rendered.get_message().as_bytes());
    assert_eq!(
        Some(Value::String(PhpString::from(
            php2rs_compatibility_tools::value::url::rawurlencode(message.as_bytes()).as_slice()
        ))),
        header(&rendered, "X-Debug-Exception")
    );

    let flattened = FlattenException::create_from_throwable(&exception, None, PhpArray::new());
    let page = body(&renderer, &flattened);
    assert!(page.contains(&format!(
        "&quot;{prefix} require acme/&lt;package&gt;&quot;"
    )));
    assert!(page.contains(&format!("&quot;{prefix} require acme/previous&quot;")));
    assert_eq!(message.as_bytes(), flattened.get_message().as_bytes());
    let previous = flattened.get_previous().expect("previous");
    assert_eq!(
        previous_message.as_bytes(),
        previous.get_message().as_bytes()
    );

    exception.previous = None;
    let single = FlattenException::create_from_throwable(&exception, None, PhpArray::new());
    assert!(body(&renderer, &single).contains(&format!(
        "&quot;{prefix} require acme/&lt;package&gt;&quot;"
    )));
}

/// An exception with a trace of one call, `$function($argument)`.
struct WithArgument(Thrown, &'static str);

impl Throwable for WithArgument {
    fn class(&self) -> String {
        self.0.class()
    }

    fn message(&self) -> PhpString {
        self.0.message()
    }

    fn file(&self) -> PhpString {
        self.0.file()
    }

    fn line(&self) -> i64 {
        self.0.line()
    }

    fn trace(&self) -> Vec<PhpArray> {
        let mut frame = PhpArray::new();
        frame.insert("function", Value::from("{closure}"));
        frame.insert("args", Value::Array(PhpArray::list([Value::from(self.1)])));
        vec![frame]
    }
}

#[test]
fn testComposerHintsDoNotChangeLogsSourceOrTraceArguments() {
    symfony_console::env::set_server("SYMFONY_CLI_BINARY_NAME", Some("symfony"));

    // A PHP file with the hint in its source.
    let source = std::env::temp_dir().join(format!(
        "symfony-rs-composer-hint-{}.php",
        std::process::id()
    ));
    std::fs::write(
        &source,
        "<?php\n\n$source = '\"composer require acme/source\"';\n",
    )
    .expect("source");
    let mut exception = thrown(
        "ErrorException",
        "Try running \"composer require acme/message\".",
        3,
    );
    exception.properties.insert(
        "file",
        Value::String(PhpString::from(
            php2rs_compatibility_tools::value::path::from_path(&source),
        )),
    );
    let renderer = HtmlErrorRenderer::new(Debug::Bool(true)).with_logger(Some(Arc::new(
        RecordedLogger("Try running \"composer require acme/log\"."),
    )));
    let html = render(
        &renderer,
        &WithArgument(exception, "\"composer require acme/argument\""),
    );
    std::fs::remove_file(&source).expect("source");

    assert!(html.contains("Try running &quot;symfony composer require acme/message&quot;."));
    assert!(html.contains("class=\"log-message break-long-words\" id=\"log-0-message\">Try running &quot;composer require acme/log&quot;."));
    assert!(
        html.contains(
            "<span class=\"trace-code-string\">'\"composer require acme/source\"'</span>"
        )
    );
    let text = String::from_utf8(php::strip_tags(html.as_bytes())).expect("UTF-8");
    assert!(
        text.replace("&quot;", "\"")
            .contains("\"composer require acme/argument\"")
    );
}

/// `NonceTestException`.
fn nonce_test_exception() -> Thrown {
    let mut details = PhpArray::new();
    details.insert(
        "nested",
        Value::Array(PhpArray::list([Value::from("value")])),
    );
    thrown(
        "Symfony\\Component\\ErrorHandler\\Tests\\ErrorRenderer\\NonceTestException",
        "Failure",
        line!(),
    )
    .with_property("details", Value::Array(details))
}

#[rstest]
#[case(false)]
#[case(true)]
fn testNoncesApplyOnlyToRendererAssets(#[case] debug: bool) {
    let buffer = "<script id=\"untrusted\">alert(1)</script><style id=\"untrusted\">body {color: red}</style>";
    let renderer = HtmlErrorRenderer::new(Debug::Bool(debug))
        .with_output_buffer(OutputBuffer::String(PhpString::from(buffer)));
    renderer.set_nonce(Some("script\"&".into()), Some("style\"&".into()));

    let html = render(&renderer, &nonce_test_exception());
    let tags = Pcre::new(br"/<(script|style)\b[^>]*>/")
        .expect("pattern")
        .captures_all(html.as_bytes())
        .expect("match");

    assert_ne!(0, tags.len());
    for tag in tags {
        let group = |i: usize| {
            let (start, end) = tag[i].expect("group");
            &html[start..end]
        };
        let (tag, name) = (group(0), group(1));
        if tag.contains("id=\"untrusted\"") {
            assert!(!tag.contains("nonce="), "{tag}");
        } else {
            assert!(
                tag.contains(&format!("nonce=\"{name}&quot;&amp;\"")),
                "{tag}"
            );
        }
    }
    if debug {
        assert!(html.contains("Sfdump("));
        assert!(html.contains(buffer));
    }
}

#[test]
fn testNonceProviderIsResolvedOncePerRender() {
    let generation = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&generation);
    let renderer = HtmlErrorRenderer::new(Debug::Bool(true));
    renderer.set_nonce(
        Some(Nonce::Closure(Arc::new(move || {
            Value::from(format!(
                "nonce-{}",
                counter.fetch_add(1, Ordering::SeqCst) + 1
            ))
        }))),
        None,
    );
    let exception = thrown("RuntimeException", "", line!());

    let first = render(&renderer, &exception);
    assert_eq!(1, generation.load(Ordering::SeqCst));
    assert!(first.contains("<script nonce=\"nonce-1\">"));
    assert!(first.contains("<style nonce=\"nonce-1\">"));

    let second = render(&renderer, &exception);
    assert_eq!(2, generation.load(Ordering::SeqCst));
    assert!(second.contains("<script nonce=\"nonce-2\">"));
    assert!(!second.contains("<script nonce=\"nonce-1\">"));

    renderer.set_nonce(None, None);
    assert!(!render(&renderer, &exception).contains("<script nonce="));
}

/// An `\ErrorException` at line 6 of `Tests/Fixtures/highlight.php`:
/// `None` when `upstream/` is not fetched.
fn highlighted() -> Option<Thrown> {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/error-handler/Tests/Fixtures/highlight.php");
    if !file.exists() {
        eprintln!("skipped: upstream/symfony/error-handler is not fetched");
        return None;
    }
    let mut exception = thrown("ErrorException", "Failure", 6);
    exception.properties.insert(
        "file",
        Value::String(PhpString::from(
            php2rs_compatibility_tools::value::path::from_path(&file),
        )),
    );
    Some(exception)
}

#[test]
fn testCodeExcerptsDoNotUseInlineStyles() {
    let Some(exception) = highlighted() else {
        return;
    };
    let html = render(&HtmlErrorRenderer::new(Debug::Bool(true)), &exception);

    assert!(
        !Pcre::new(br"/<[^>]+\sstyle=/")
            .expect("pattern")
            .is_match(html.as_bytes())
            .expect("match")
    );
    assert!(html.contains("data-ln-chars=\"2\""));
    for token in ["comment", "default", "keyword", "string"] {
        assert!(
            html.contains(&format!("class=\"trace-code-{token}\"")),
            "{token}"
        );
    }
}

#[test]
fn testCodeExcerptsKeepSourceColorsAsText() {
    let Some(exception) = highlighted() else {
        return;
    };
    let html = render(&HtmlErrorRenderer::new(Debug::Bool(true)), &exception);

    assert!(html.contains("'#FF8000'"));
}

#[test]
fn testTheCopyStatusRegionIsPartOfTheRenderedBody() {
    let exception = thrown("RuntimeException", "Foo", line!());
    let flattened = FlattenException::create_from_throwable(&exception, None, PhpArray::new());
    let body = body(&HtmlErrorRenderer::new(Debug::Bool(true)), &flattened);

    assert!(body.contains("<p class=\"sr-only\" role=\"status\" data-announcer></p>"));
}

#[test]
fn testExpandableLogRowsNameThemselvesFromTheirParts() {
    let with_logger = HtmlErrorRenderer::new(Debug::Bool(true))
        .with_logger(Some(Arc::new(RecordedLogger("With context"))));
    let rendered = render(&with_logger, &thrown("RuntimeException", "Foo", line!()));

    assert!(
        rendered.contains("aria-labelledby=\"log-0-time log-0-level log-0-channel log-0-message\"")
    );
    assert!(rendered.contains("<span class=\"log-time\" id=\"log-0-time\">"));
    assert!(
        rendered.contains("<span class=\"log-message break-long-words\" id=\"log-0-message\">")
    );

    // A record without context cannot be expanded: it has no summary.
    assert!(!rendered.contains("id=\"log-1-"));
}

/// `getRecursiveException($depth)`: an exception whose trace has
/// `frames` frames before the one that the throw adds.
struct Recursive {
    thrown: Thrown,
    frames: i64,
}

impl Throwable for Recursive {
    fn class(&self) -> String {
        self.thrown.class()
    }

    fn message(&self) -> PhpString {
        self.thrown.message()
    }

    fn file(&self) -> PhpString {
        self.thrown.file()
    }

    fn line(&self) -> i64 {
        self.thrown.line()
    }

    fn trace(&self) -> Vec<PhpArray> {
        (0..self.frames)
            .map(|_| {
                php_array![
                    "file" => self.thrown.file(),
                    "line" => self.thrown.line(),
                    "function" => "getRecursiveException",
                    "class" => CLASS,
                    "type" => "->",
                ]
            })
            .collect()
    }
}

fn recursive(frames: i64) -> String {
    let exception = Recursive {
        thrown: thrown("RuntimeException", "Foo", line!()),
        frames,
    };
    render(&HtmlErrorRenderer::new(Debug::Bool(true)), &exception)
}

#[test]
fn testRendersOnlyTheEdgesOfLongTraces() {
    let rendered = recursive(1010);
    let omitted = 1010 + 1 - 200;

    assert!(rendered.contains(&format!(">{omitted} frames omitted</div>")));
    assert!(rendered.contains(&format!("... {omitted} frames omitted ...")));
    assert_eq!(
        200,
        rendered
            .matches("class=\"trace-code sf-toggle-content")
            .count()
    );
}

#[test]
fn testRendersShortTracesInFull() {
    assert!(!recursive(510).contains(" frames omitted</div>"));
}
