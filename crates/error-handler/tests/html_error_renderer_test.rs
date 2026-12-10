//! Port of Symfony\Component\ErrorHandler\Tests\ErrorRenderer\HtmlErrorRendererTest.php.
//!
//! The throwables are [`Thrown`] values whose file and line are this
//! file's; `testRendersStackWithoutBinaryStrings` gives its trace the
//! frames PHP records for the two helper methods.
//!
//! Upstream: symfony/error-handler Tests/ErrorRenderer/HtmlErrorRendererTest.php

use php_value::{PhpArray, PhpString, Thrown, Value};
use symfony_error_handler::error_renderer::html_error_renderer::Debug;
use symfony_error_handler::{
    ErrorRendererInterface, FileLinkFormatter, HtmlErrorRenderer, Throwable,
};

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
    let expected_non_debug = "<!DOCTYPE html>\n<html lang=\"en\">\n%A<title>An Error Occurred: Internal Server Error</title>\n%A<h2>The server returned a \"500 Internal Server Error\".</h2>%A";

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
        rendered.contains("<em>binary string</em>"),
        "->render() returns the HTML content with \"binary string\" replacement"
    );
}
