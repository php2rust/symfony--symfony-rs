//! Port of Symfony\Component\VarDumper\Tests\Dumper\HtmlDumperTest.php.
//!
//! `ob_start()` around a dump to `php://output` is a dump to one memory
//! stream, read after each dump: the dumper keeps one output, as upstream.
//!
//! Upstream: symfony/var-dumper Tests/Dumper/HtmlDumperTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, PropertyInfo, PropertyKind, Visibility,
};
use php2rs_compatibility_tools::value::serialize::{Classes, unserialize};
use php2rs_compatibility_tools::value::stream::{Resource, stream_get_contents, temp_stream};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_var_dumper::caster::{enum_stub, img_stub};
use php2rs_rustfony_var_dumper::dumper::html_dumper::Nonce;
use php2rs_rustfony_var_dumper::{DataDumperInterface, HtmlDumper, Output};
use rstest::rstest;

use crate::common::{Fixture, assert_string_matches_format, clone_var};

/// A dumper writing to `php://output`, and what each dump writes there.
struct OutputBuffer {
    dumper: HtmlDumper,
    stream: Resource,
    read: usize,
}

impl OutputBuffer {
    fn new() -> Self {
        let stream = temp_stream(b"");
        Self {
            dumper: HtmlDumper::new(Some(Output::Stream(stream.clone())), None, 0),
            stream,
            read: 0,
        }
    }

    /// `ob_start(); $dumper->dump(...); ob_get_clean()`.
    fn dump(&mut self, value: &Value) -> Result<String, php2rs_compatibility_tools::value::Thrown> {
        self.dumper.dump(&clone_var(value), false)?;
        let all = stream_get_contents(&self.stream, None, 0)
            .unwrap()
            .unwrap_or_default();
        let out = all.as_bytes().get(self.read..).unwrap_or_default().to_vec();
        self.read = all.as_bytes().len();
        Ok(String::from_utf8(out).unwrap())
    }
}

/// A dumper with upstream's test header and boundaries.
fn bounded() -> HtmlDumper {
    let mut dumper = HtmlDumper::default();
    dumper.set_dump_header(Some("<foo></foo>"));
    dumper.set_dump_boundaries("<bar>", "</bar>");
    dumper
}

fn returned(dumper: &mut HtmlDumper, value: &Value) -> String {
    let out = dumper.dump(&clone_var(value), true).unwrap().unwrap();
    String::from_utf8(out.as_bytes().to_vec()).unwrap()
}

#[test]
fn testC1ControlCharsAreEscaped() {
    let out = returned(&mut bounded(), &Value::from("a\u{9B}b"));

    assert!(out.contains("a<span class=sf-dump-default>\\u{9B}</span>b"));
}

#[test]
fn testVirtualProperties() {
    let class = "Symfony\\Component\\VarDumper\\Tests\\Fixtures\\VirtualProperty";
    let info = Arc::new(
        ClassInfo::new(class)
            .property(
                PropertyInfo::new("firstName")
                    .typed("string")
                    .default_value(Value::from("John")),
            )
            .property(
                PropertyInfo::new("lastName")
                    .typed("string")
                    .default_value(Value::from("Doe")),
            )
            .property(
                PropertyInfo::new("fullName")
                    .typed("string")
                    .kind(PropertyKind::Virtual),
            )
            .property(
                PropertyInfo::new("noType")
                    .visibility(Visibility::Private)
                    .kind(PropertyKind::Virtual),
            ),
    );

    let out = returned(&mut bounded(), &Fixture::object(&info, &[]));

    assert_string_matches_format(
        concat!(
            "<foo></foo><bar>%A<span class=sf-dump-note>Symfony\\Component\\VarDumper\\Tests\\Fixtures\\VirtualProperty</span>%A {<a class=sf-dump-ref>#%i</a><samp data-depth=1 class=sf-dump-expanded>\n",
            "  +<span class=sf-dump-public title=\"Public property\">firstName</span>: \"<span class=sf-dump-str title=\"4 characters\">John</span>\"\n",
            "  +<span class=sf-dump-public title=\"Public property\">lastName</span>: \"<span class=sf-dump-str title=\"3 characters\">Doe</span>\"\n",
            "  +<span class=sf-dump-virtual><span class=sf-dump-public title=\"Public property\">fullName</span></span>: <span class=sf-dump-virtual><span class=sf-dump-const title=\"Virtual property\">~ string</span></span>\n",
            "  -<span class=sf-dump-virtual><span class=sf-dump-private title=\"Private property defined in class:&#10;`Symfony\\Component\\VarDumper\\Tests\\Fixtures\\VirtualProperty`\">noType</span></span>: <span class=sf-dump-virtual><span class=sf-dump-const title=\"Virtual property\">~</span></span>\n",
            "</samp>}\n",
            "</bar>",
        )
        .as_bytes(),
        out.as_bytes(),
    );
}

#[test]
fn testCharset() {
    // mb_convert_encoding('Словарь', 'CP1251', 'UTF-8')
    let var = Value::string(vec![0xd1, 0xeb, 0xee, 0xe2, 0xe0, 0xf0, 0xfc]);
    let mut dumper = HtmlDumper::new(None, Some("CP1251"), 0);
    dumper.set_dump_header(Some("<foo></foo>"));
    dumper.set_dump_boundaries("<bar>", "</bar>");

    let out = returned(&mut dumper, &var);

    assert_string_matches_format(
        concat!(
            "<foo></foo><bar>b\"<span class=sf-dump-str title=\"7 binary or non-UTF-8 characters\">&#1057;&#1083;&#1086;&#1074;&#1072;&#1088;&#1100;</span>\"\n",
            "</bar>\n",
        )
        .as_bytes(),
        out.as_bytes(),
    );
}

#[test]
fn testAppend() {
    let out = temp_stream(b"");
    let mut dumper = bounded();

    dumper
        .dump_to(&clone_var(&Value::Int(123)), Output::Stream(out.clone()))
        .unwrap();
    dumper
        .dump_to(&clone_var(&Value::Int(456)), Output::Stream(out.clone()))
        .unwrap();

    let out = stream_get_contents(&out, None, 0).unwrap().unwrap();
    assert_eq!(
        concat!(
            "<foo></foo><bar><span class=sf-dump-num>123</span>\n",
            "</bar>\n",
            "<bar><span class=sf-dump-num>456</span>\n",
            "</bar>\n",
        ),
        String::from_utf8_lossy(out.as_bytes())
    );
}

/// `(object) [$key => 'bar']` and an object of an unknown class with that
/// property.
#[test]
fn testObjectKeysAreNotParsedAsAttributes() {
    let key = b"\0~separator=<img src=x>&ellipsis=1&ellipsis-type=\"><img src=y>\0foo";
    let mut properties = PhpArray::new();
    properties.insert(Key::from_bytes(key), Value::from("bar"));
    let mut serialized = format!("O:8:\"Foo\\Buzz\":1:{{s:{}:\"", key.len()).into_bytes();
    serialized.extend_from_slice(key);
    serialized.extend_from_slice(b"\";s:3:\"bar\";}");
    let incomplete_object =
        unserialize(&serialized, &Classes::new(), &Registry::default()).unwrap();

    for var in [StdClass::object(properties), incomplete_object] {
        let out = OutputBuffer::new().dump(&var).unwrap();

        assert!(!out.contains("<img"), "{out}");
        assert!(
            out.contains("<span class=sf-dump-public title=\"Runtime added dynamic property\">"),
            "{out}"
        );
    }
}

#[test]
fn testVirtualKeyAttributesAreEscaped() {
    let mut values = PhpArray::new();
    values.insert(
        Key::from_bytes(b"\0~separator=<b>&ellipsis=1&ellipsis-type=\"><i>\0foo"),
        Value::from("bar"),
    );
    let var = Value::Array(PhpArray::list([enum_stub::new(values, true).to_value()]));

    let out = OutputBuffer::new().dump(&var).unwrap();

    assert!(!out.contains("<b>"), "{out}");
    assert!(!out.contains("\"><i>"), "{out}");
    assert!(out.contains("&lt;b&gt;"), "{out}");
}

#[rstest]
#[case::image(
    {
        let mut var = PhpArray::new();
        var.insert("dummy", img_stub::new(b"dummy", "img/png", "100em").to_value());
        Value::Array(var)
    },
    "<img src=\"data:img/png;base64,ZHVtbXk=\" />"
)]
#[case::image_type_is_escaped(
    {
        let mut var = PhpArray::new();
        let stub = img_stub::new(b"dummy", "image/png\"><script>alert(1)</script>", "");
        var.insert("dummy", stub.to_value());
        Value::Array(var)
    },
    "<img src=\"data:image/png&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;;base64,ZHVtbXk=\" />"
)]
#[case::string(
    Value::from("foo"),
    "<span class=sf-dump-str title=\"3 characters\">foo</span>"
)]
fn testDumpString(#[case] var: Value, #[case] needle: &str) {
    let out = OutputBuffer::new().dump(&var).unwrap();

    assert!(out.contains(needle), "{out}");
}

#[test]
fn testNonce() {
    let mut buffer = OutputBuffer::new();
    buffer
        .dumper
        .set_nonce(Some(Nonce::from("test-nonce-123")), None);

    let out = buffer.dump(&Value::from("foo")).unwrap();

    assert_eq!(
        (true, true, false, false),
        (
            out.contains("<script nonce=\"test-nonce-123\">"),
            out.contains("<style nonce=\"test-nonce-123\">"),
            out.contains("<script>"),
            out.contains("<style>"),
        )
    );
}

#[test]
fn testNonceIsEscaped() {
    let mut buffer = OutputBuffer::new();
    buffer.dumper.set_nonce(
        Some(Nonce::from("test\"><script>alert(1)</script><x a=\"")),
        None,
    );

    let out = buffer.dump(&Value::from("foo")).unwrap();

    // The nonce should be HTML-escaped to prevent XSS; the unescaped
    // dangerous string should not appear
    assert_eq!(
        (true, false),
        (
            out.contains(
                "nonce=\"test&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;&lt;x a=&quot;\""
            ),
            out.contains("nonce=\"test\"><script>"),
        )
    );
}

#[test]
fn testNonceCanBeAClosureResolvedPerDump() {
    let mut buffer = OutputBuffer::new();
    let current = Arc::new(Mutex::new("first".to_owned()));
    let shared = Arc::clone(&current);
    buffer.dumper.set_nonce(
        Some(Nonce::Closure(Arc::new(move || {
            Value::from(shared.lock().unwrap().as_str())
        }))),
        None,
    );

    let first = buffer.dump(&Value::from("foo")).unwrap();
    *current.lock().unwrap() = "second".to_owned();
    let second = buffer.dump(&Value::from("bar")).unwrap();

    assert_eq!(
        (true, false, true, false),
        (
            first.contains("nonce=\"first\""),
            first.contains("nonce=\"second\""),
            second.contains("nonce=\"second\""),
            second.contains("nonce=\"first\""),
        )
    );
}

#[test]
fn testNonceClosureMayReturnNullToSkipInjection() {
    let mut buffer = OutputBuffer::new();
    buffer
        .dumper
        .set_nonce(Some(Nonce::Closure(Arc::new(|| Value::Null))), None);

    let out = buffer.dump(&Value::from("foo")).unwrap();

    assert_eq!(
        (true, true, false),
        (
            out.contains("<script>"),
            out.contains("<style>"),
            out.contains("nonce="),
        )
    );
}

#[test]
fn testNonceClosureMustReturnStringOrNull() {
    let mut buffer = OutputBuffer::new();
    buffer
        .dumper
        .set_nonce(Some(Nonce::Closure(Arc::new(|| Value::Int(42)))), None);

    let error = buffer.dump(&Value::from("foo")).unwrap_err();

    assert_eq!(
        ("LogicException", true),
        (
            error.class.as_str(),
            String::from_utf8_lossy(error.message.as_bytes())
                .contains("must return a string or null, \"int\" returned"),
        )
    );
}

#[test]
fn testDistinctScriptAndStyleNonces() {
    let mut buffer = OutputBuffer::new();
    buffer.dumper.set_nonce(
        Some(Nonce::from("script-abc")),
        Some(Nonce::from("style-xyz")),
    );

    let out = buffer.dump(&Value::from("foo")).unwrap();

    assert_eq!(
        (true, true, false, false),
        (
            out.contains("<script nonce=\"script-abc\">"),
            out.contains("<style nonce=\"style-xyz\">"),
            out.contains("<script nonce=\"style-xyz\">"),
            out.contains("<style nonce=\"script-abc\">"),
        )
    );
}

/// The dumps `oracle/recorders/var_dumper_html.php` recorded.
static RECORDED: std::sync::LazyLock<serde_json::Value> = std::sync::LazyLock::new(|| {
    serde_json::from_str(include_str!("data/html_dumper.json")).unwrap()
});

/// The value the recorder dumps.
fn recorded_value() -> Value {
    let mut object = PhpArray::new();
    object.insert("p", Value::from("q"));
    object.insert("r", Value::Array(PhpArray::new()));
    let mut value = PhpArray::new();
    value.insert("a", Value::from("x\ny"));
    let mut list = PhpArray::new();
    for item in [
        Value::Int(1),
        Value::Float(2.5),
        Value::Null,
        Value::Bool(true),
    ] {
        list.push(item).unwrap();
    }
    value.insert("b", Value::Array(list));
    value.insert(
        "o",
        php2rs_compatibility_tools::value::object::StdClass::object(object),
    );
    value.insert("\u{FEFF}", Value::from("\x01tab\t"));
    value.insert("long", Value::from("ééééé"));
    Value::Array(value)
}

#[rstest]
#[case::default("default")]
#[case::light("light")]
#[case::options("options")]
#[case::nonce("nonce")]
fn recorded_dumps_match_php(#[case] name: &str) {
    let mut dumper = HtmlDumper::default();
    let out = match name {
        "light" => {
            dumper.set_theme("light").unwrap();
            dumper.dump(&clone_var(&recorded_value()), true)
        }
        "options" => {
            let mut options = PhpArray::new();
            options.insert("fileLinkFormat", Value::from("test://%f:%l"));
            options.insert("maxDepth", Value::Int(2));
            dumper.set_display_options(&options);
            dumper.set_styles([("num", "color:red"), ("label", "color:blue")]);
            let mut extra = PhpArray::new();
            extra.insert("maxStringLength", Value::Int(3));
            dumper.dump_with_options(&clone_var(&recorded_value()), true, extra)
        }
        "nonce" => {
            dumper.set_nonce(Some(Nonce::from("n1")), Some(Nonce::from("n2")));
            dumper.dump(&clone_var(&Value::from("foo")), true)
        }
        _ => dumper.dump(&clone_var(&recorded_value()), true),
    }
    .unwrap()
    .unwrap();
    let out = String::from_utf8(out.as_bytes().to_vec()).unwrap();
    // the dump id is random, the object handles are the process's
    let normalized = mask_digits(&mask_digits(&out, "sf-dump-", "ID"), "sf-dump-ref>#", "N");
    let expected = mask_digits(RECORDED[name].as_str().unwrap(), "sf-dump-ref>#", "N");
    let expected = expected.as_str();
    let at = expected
        .bytes()
        .zip(normalized.bytes())
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| expected.len().min(normalized.len()));
    assert_eq!(
        expected.get(at.saturating_sub(80)..).unwrap_or_default(),
        normalized.get(at.saturating_sub(80)..).unwrap_or_default(),
        "first difference at byte {at}"
    );
}

/// `text` with the number after each `marker` written as `mask`.
fn mask_digits(text: &str, marker: &str, mask: &str) -> String {
    let mut masked = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(marker) {
        let (head, tail) = rest.split_at(at + marker.len());
        masked.push_str(head);
        let digits = tail.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            masked.push_str(mask);
        }
        rest = tail.get(digits..).unwrap();
    }
    masked.push_str(rest);
    masked
}

#[rstest]
#[case::input("<input type=\"text\" class=\"sf-dump-search-input\" aria-label=\"Search\">")]
#[case::previous(
    "<button type=\"button\" class=\"sf-dump-search-input-previous\" tabindex=\"-1\" aria-label=\"Previous match\">"
)]
#[case::next(
    "<button type=\"button\" class=\"sf-dump-search-input-next\" tabindex=\"-1\" aria-label=\"Next match\">"
)]
fn testSearchControlsHaveAccessibleNames(#[case] control: &str) {
    let out = OutputBuffer::new().dump(&Value::from("foo")).unwrap();

    assert!(out.contains(control), "{out}");
}
