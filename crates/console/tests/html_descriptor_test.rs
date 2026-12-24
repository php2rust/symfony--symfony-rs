//! Port of Symfony\Component\VarDumper\Tests\Command\Descriptor\HtmlDescriptorTest.php
//! (console's `var-dumper` feature).
//!
//! The PHPUnit stub of `HtmlDumper` is an `HtmlDescriptorDumper` that
//! returns a fixed string.
//!
//! Upstream: symfony/var-dumper Tests/Command/Descriptor/HtmlDescriptorTest.php

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_compatibility_tools::{date as php_date, value as php_value};
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::output::output::BufferedOutput;
use php2rs_rustfony_console::style::symfony_style::SymfonyStyle;
use php2rs_rustfony_console::var_dumper::dump_descriptor_interface::DumpDescriptorInterface as _;
use php2rs_rustfony_console::var_dumper::html_descriptor::{HtmlDescriptor, HtmlDescriptorDumper};
use rstest::rstest;
use symfony_var_dumper::Data;
use symfony_var_dumper::test::var_dumper_test_trait::string_matches_format;

type R = Result<(), ConsoleError>;

/// `$dumper->method('dump')->willReturn($html)`.
struct StubDumper(&'static str);

impl HtmlDescriptorDumper for StubDumper {
    fn dump_html(&mut self, _data: &Data, _extra: PhpArray) -> Result<String, Thrown> {
        Ok(self.0.to_owned())
    }
}

/// `new Data([[$value]])`.
fn data(value: Value) -> Data {
    let mut array = PhpArray::new();
    array.insert(0, value);
    Data::new(vec![array])
}

/// An array of `(key, value)` pairs.
fn arr(pairs: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(key, value);
    }
    array
}

/// `describe()` of `[[123]]` with `context` and the timestamp; what it
/// wrote.
fn describe(
    descriptor: &mut HtmlDescriptor,
    context: Vec<(&str, Value)>,
) -> Result<String, ConsoleError> {
    php_date::date_default_timezone_set("UTC");
    let mut context = arr(context);
    context.insert("timestamp", Value::Float(1_544_804_268.366_8));
    let mut output = BufferedOutput::new(None, false, None);
    let input = Input::array(PhpArray::new(), None)?;
    {
        let mut io = SymfonyStyle::new(&input, &mut output)?;
        descriptor.describe(&mut io, &data(Value::Int(123)), &context, 1)?;
    }
    Ok(output.fetch())
}

fn request(pairs: Vec<(&str, Value)>) -> (&'static str, Value) {
    ("request", Value::Array(arr(pairs)))
}

#[test]
fn testItOutputsStylesAndScriptsOnFirstDescribeCall() -> R {
    let mut descriptor = HtmlDescriptor::new(Box::new(StubDumper("[DUMPED]")));
    let first = describe(&mut descriptor, vec![])?;
    assert!(
        string_matches_format(b"<style>%A</style><script>%A</script>%A", first.as_bytes()),
        "styles & scripts are output"
    );
    let second = describe(&mut descriptor, vec![])?;
    assert!(
        !(second.contains("<style>") && second.contains("</style><script>")),
        "styles & scripts are output only once"
    );
    Ok(())
}

#[test]
fn testItEscapesContextStrings() -> R {
    let mut descriptor = HtmlDescriptor::new(Box::new(StubDumper("[DUMPED]")));
    describe(&mut descriptor, vec![])?;
    let dump = describe(
        &mut descriptor,
        vec![
            request(vec![
                ("identifier", Value::from("id\"><script>alert(1)</script>")),
                (
                    "controller",
                    data(Value::from("FooController.php")).to_value(),
                ),
                ("method", Value::from("GET<script>alert(2)</script>")),
                (
                    "uri",
                    Value::from("http://localhost/\"><script>alert(3)</script>"),
                ),
            ]),
            (
                "source",
                Value::Array(arr(vec![
                    ("name", Value::from("Foo<script>alert(4)</script>.php")),
                    ("line", Value::Int(30)),
                    (
                        "project_dir",
                        Value::from("/app\"><script>alert(5)</script>"),
                    ),
                    (
                        "file_link",
                        Value::from("phpstorm://open\"><script>alert(6)</script>"),
                    ),
                ])),
            ),
        ],
    )?;
    assert!(!dump.contains("<script>"), "{dump}");
    assert!(
        dump.contains("data-dedup-id=\"id&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;\""),
        "{dump}"
    );
    assert!(
        dump.contains("<code>GET&lt;script&gt;alert(2)&lt;/script&gt;</code>"),
        "{dump}"
    );
    assert!(dump.contains("<a href=\"http://localhost/&quot;&gt;&lt;script&gt;alert(3)&lt;/script&gt;\">http://localhost/&quot;&gt;&lt;script&gt;alert(3)&lt;/script&gt;</a>"), "{dump}");
    assert!(dump.contains("<a href=\"phpstorm://open&quot;&gt;&lt;script&gt;alert(6)&lt;/script&gt;\">Foo&lt;script&gt;alert(4)&lt;/script&gt;.php on line 30</a>"), "{dump}");
    assert!(dump.contains("<li><span class=\"badge\">project dir</span>/app&quot;&gt;&lt;script&gt;alert(5)&lt;/script&gt;</li>"), "{dump}");
    Ok(())
}

#[test]
fn testItKeepsContextStringsThatAreNotValidUtf8() -> R {
    let mut descriptor = HtmlDescriptor::new(Box::new(StubDumper("[DUMPED]")));
    let mut command_line = PhpArray::new();
    command_line.insert("identifier", Value::from("d8bece1c"));
    command_line.insert(
        "command_line",
        Value::String(php_value::PhpString::from(&b"bin/phpunit \xB1"[..])),
    );
    let dump = describe(&mut descriptor, vec![("cli", Value::Array(command_line))])?;
    assert!(dump.contains("<code>$ </code>bin/phpunit "), "{dump}");
    Ok(())
}

#[test]
fn testItKeepsTheDumpedControllerAsMarkup() -> R {
    let mut descriptor = HtmlDescriptor::new(Box::new(StubDumper(
        "<span class=sf-dump-str>App\\Controller\\FooController</span>",
    )));
    let dump = describe(
        &mut descriptor,
        vec![request(vec![
            ("identifier", Value::from("d8bece1c")),
            (
                "controller",
                data(Value::from("FooController.php")).to_value(),
            ),
            ("method", Value::from("GET")),
            ("uri", Value::from("http://localhost/foo")),
        ])],
    )?;
    assert!(
        dump.contains("<span class='dumped-tag'><span class=sf-dump-str>App\\Controller\\FooController</span></span>"),
        "{dump}"
    );
    Ok(())
}

const FILE: &str = "/Users/ogi/symfony/src/Symfony/Component/VarDumper/Tests/Command/Descriptor/CliDescriptorTest.php";

/// `provideContext()`'s contexts.
fn context(case: &str) -> Vec<(&'static str, Value)> {
    let name = || ("name", Value::from("CliDescriptorTest.php"));
    let line = || ("line", Value::Int(30));
    match case {
        "source" => vec![(
            "source",
            Value::Array(arr(vec![name(), line(), ("file", Value::from(FILE))])),
        )],
        "source full" => vec![(
            "source",
            Value::Array(arr(vec![
                name(),
                ("project_dir", Value::from("src/Symfony/")),
                line(),
                (
                    "file_relative",
                    Value::from(
                        "src/Symfony/Component/VarDumper/Tests/Command/Descriptor/CliDescriptorTest.php",
                    ),
                ),
                ("file", Value::from(FILE)),
                (
                    "file_link",
                    Value::from(format!("phpstorm://open?file={FILE}&line=30").as_str()),
                ),
            ])),
        )],
        "cli" => vec![(
            "cli",
            Value::Array(arr(vec![
                ("identifier", Value::from("d8bece1c")),
                ("command_line", Value::from("bin/phpunit")),
            ])),
        )],
        _ => vec![request(vec![
            ("identifier", Value::from("d8bece1c")),
            (
                "controller",
                data(Value::from("FooController.php")).to_value(),
            ),
            ("method", Value::from("GET")),
            ("uri", Value::from("http://localhost/foo")),
        ])],
    }
}

/// The output without the styles and scripts
/// (`preg_replace('@<style>.*</style><script>.*</script>@s', '', ...)`).
fn without_assets(output: &str) -> String {
    match (output.find("<style>"), output.rfind("</script>")) {
        (Some(start), Some(end)) if start < end => {
            format!("{}{}", &output[..start], &output[end + "</script>".len()..])
        }
        _ => output.to_owned(),
    }
}

#[rstest]
#[case::source("source", include_str!("data/html_descriptor/source.txt"))]
#[case::source_full("source full", include_str!("data/html_descriptor/source_full.txt"))]
#[case::cli("cli", include_str!("data/html_descriptor/cli.txt"))]
#[case::request("request", include_str!("data/html_descriptor/request.txt"))]
fn testDescribe(#[case] case: &str, #[case] expected: &str) -> R {
    let mut descriptor = HtmlDescriptor::new(Box::new(StubDumper("[DUMPED]")));
    let output = describe(&mut descriptor, context(case))?;
    let expected = expected.trim();
    let actual = without_assets(&output);
    let actual = actual.trim();
    assert!(
        string_matches_format(expected.as_bytes(), actual.as_bytes()),
        "--- expected\n{expected}\n--- actual\n{actual}"
    );
    Ok(())
}
