//! Port of Symfony\Component\VarDumper\Tests\Command\Descriptor\CliDescriptorTest.php
//! (console's `var-dumper` feature).
//!
//! Upstream: symfony/var-dumper Tests/Command/Descriptor/CliDescriptorTest.php

use php2rs_compatibility_tools::date as php_date;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::env::putenv;
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::output::output::BufferedOutput;
use php2rs_rustfony_console::style::symfony_style::SymfonyStyle;
use php2rs_rustfony_console::var_dumper::cli_descriptor::CliDescriptor;
use php2rs_rustfony_console::var_dumper::dump_descriptor_interface::DumpDescriptorInterface as _;
use rstest::rstest;
use symfony_var_dumper::test::var_dumper_test_trait::string_matches_format;
use symfony_var_dumper::{CliDumper, Data, Output};

type R = Result<(), ConsoleError>;

/// `setUpBeforeClass()`: UTC and no `TERMINAL_EMULATOR`.
fn set_up() {
    php_date::date_default_timezone_set("UTC");
    putenv("TERMINAL_EMULATOR", None);
}

/// `new CliDescriptor(new CliDumper(static fn ($s) => $s))`: the dump
/// itself goes nowhere.
fn descriptor() -> CliDescriptor {
    CliDescriptor::new(CliDumper::new(
        Some(Output::Callable(Box::new(|_, _, _| {}))),
        None,
        0,
    ))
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

/// `describe()` of `[[123]]` with `context` on an output; what it wrote.
fn describe(context: &PhpArray, decorated: bool) -> Result<String, ConsoleError> {
    let mut output = BufferedOutput::new(None, decorated, None);
    let input = Input::array(PhpArray::new(), None)?;
    {
        let mut io = SymfonyStyle::new(&input, &mut output)?;
        descriptor().describe(&mut io, &data(Value::Int(123)), context, 1)?;
    }
    Ok(output.fetch())
}

fn timestamp() -> (&'static str, Value) {
    ("timestamp", Value::Float(1_544_804_268.366_8))
}

#[test]
fn testItEscapesContextStrings() -> R {
    set_up();
    let dump = describe(
        &arr(vec![
            timestamp(),
            (
                "request",
                Value::Array(arr(vec![
                    ("identifier", Value::from("d8bece1c")),
                    (
                        "controller",
                        data(Value::from("FooController.php")).to_value(),
                    ),
                    ("method", Value::from("GET")),
                    (
                        "uri",
                        Value::from("http://localhost/<comment>pwned</>\x1b[2J\u{9b}2J"),
                    ),
                ])),
            ),
            (
                "source",
                Value::Array(arr(vec![
                    ("name", Value::from("<href=http://evil.example>Foo.php")),
                    ("line", Value::Int(30)),
                    ("file", Value::from("/app/<info>Foo</info>.php\x1b[2J")),
                ])),
            ),
        ]),
        false,
    )?;
    assert!(!dump.contains('\x1b'), "{dump}");
    assert!(!dump.contains('\u{9b}'), "{dump}");
    assert!(
        dump.contains("GET http://localhost/<comment>pwned</>"),
        "{dump}"
    );
    assert!(
        dump.contains("<href=http://evil.example>Foo.php on line 30"),
        "{dump}"
    );
    assert!(dump.contains("/app/<info>Foo</info>.php"), "{dump}");
    Ok(())
}

#[test]
fn testItEscapesTheDumpedController() -> R {
    set_up();
    let dump = describe(
        &arr(vec![
            timestamp(),
            (
                "request",
                Value::Array(arr(vec![
                    ("identifier", Value::from("d8bece1c")),
                    (
                        "controller",
                        data(Value::from("<fg=red>pwned</>\x1b[2J")).to_value(),
                    ),
                    ("method", Value::from("GET")),
                    ("uri", Value::from("http://localhost/")),
                ])),
            ),
        ]),
        true,
    )?;
    assert!(!dump.contains("\x1b[31m"), "{dump}");
    assert!(!dump.contains("\x1b[2J"), "{dump}");
    assert!(dump.contains("<fg=red>pwned</>"), "{dump}");
    Ok(())
}

#[test]
fn testItEscapesTheFileLink() -> R {
    set_up();
    let dump = describe(
        &arr(vec![
            timestamp(),
            (
                "source",
                Value::Array(arr(vec![
                    ("name", Value::from("Foo.php")),
                    ("line", Value::Int(30)),
                    ("file_relative", Value::from("src/Foo.php")),
                    (
                        "file_link",
                        Value::from("phpstorm://open?file=/app/Foo.php><fg=red>"),
                    ),
                ])),
            ),
        ]),
        true,
    )?;
    assert!(
        dump.contains(
            "\x1b]8;;phpstorm://open?file=/app/Foo.php><fg=red>\x1b\\Foo.php on line 30\x1b]8;;\x1b\\"
        ),
        "{dump:?}"
    );
    assert!(!dump.contains("\x1b[31m"), "{dump:?}");
    Ok(())
}

const FILE: &str = "/Users/ogi/symfony/src/Symfony/Component/VarDumper/Tests/Command/Descriptor/CliDescriptorTest.php";
const FILE_RELATIVE: &str =
    "src/Symfony/Component/VarDumper/Tests/Command/Descriptor/CliDescriptorTest.php";
const FILE_LINK: &str = "phpstorm://open?file=/Users/ogi/symfony/src/Symfony/Component/VarDumper/Tests/Command/Descriptor/CliDescriptorTest.php&line=30";

/// `provideContext()`'s contexts.
fn context(case: &str) -> PhpArray {
    let source = |pairs: Vec<(&str, Value)>| ("source", Value::Array(arr(pairs)));
    let name = || ("name", Value::from("CliDescriptorTest.php"));
    let line = || ("line", Value::Int(30));
    match case {
        "source" => arr(vec![source(vec![
            name(),
            line(),
            ("file", Value::from(FILE)),
        ])]),
        "source full" => arr(vec![source(vec![
            name(),
            line(),
            ("file_relative", Value::from(FILE_RELATIVE)),
            ("file", Value::from(FILE)),
            ("file_link", Value::from(FILE_LINK)),
        ])]),
        "source with hyperlink" => arr(vec![source(vec![
            name(),
            line(),
            ("file_relative", Value::from(FILE_RELATIVE)),
            ("file_link", Value::from(FILE_LINK)),
        ])]),
        "cli" => arr(vec![(
            "cli",
            Value::Array(arr(vec![
                ("identifier", Value::from("d8bece1c")),
                ("command_line", Value::from("bin/phpunit")),
            ])),
        )]),
        _ => arr(vec![(
            "request",
            Value::Array(arr(vec![
                ("identifier", Value::from("d8bece1c")),
                (
                    "controller",
                    data(Value::from("FooController.php")).to_value(),
                ),
                ("method", Value::from("GET")),
                ("uri", Value::from("http://localhost/foo")),
            ])),
        )]),
    }
}

#[rstest]
#[case::source("source", include_str!("data/cli_descriptor/source.txt"), false)]
#[case::source_full("source full", include_str!("data/cli_descriptor/source_full.txt"), false)]
#[case::source_with_hyperlink(
    "source with hyperlink",
    include_str!("data/cli_descriptor/source_with_hyperlink.txt"),
    true
)]
#[case::cli("cli", include_str!("data/cli_descriptor/cli.txt"), false)]
#[case::request("request", include_str!("data/cli_descriptor/request.txt"), false)]
fn testDescribe(#[case] case: &str, #[case] expected: &str, #[case] decorated: bool) -> R {
    set_up();
    let mut context = context(case);
    let (key, value) = timestamp();
    context.insert(key, value);
    let output = describe(&context, decorated)?;
    let expected = expected.trim();
    let actual = output.trim();
    assert!(
        string_matches_format(expected.as_bytes(), actual.as_bytes()),
        "--- expected\n{expected}\n--- actual\n{actual}"
    );
    Ok(())
}
