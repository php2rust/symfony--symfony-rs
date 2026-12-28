//! Port of Symfony\Bridge\Monolog\Tests\Formatter\ConsoleFormatterTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/Formatter/ConsoleFormatterTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_monolog_bridge::formatter::{ConsoleFormatter, ConsoleFormatterOptions};
use rstest::rstest;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_var_dumper::{ClonerInterface, VarCloner};

use crate::record_factory::RecordFactory;

/// `new ConsoleFormatter(['colors' => false])`.
fn without_colors() -> ConsoleFormatter {
    ConsoleFormatter::new(&ConsoleFormatterOptions {
        colors: Some(false),
        ..ConsoleFormatterOptions::default()
    })
}

#[test]
fn testFormat() {
    let record = RecordFactory {
        datetime: Some("2013-01-13 12:34:56 Europe/Berlin"),
        ..RecordFactory::default()
    }
    .create();
    let formatter = ConsoleFormatter::default();

    assert_eq!(
        "12:34:56 <fg=cyan>WARNING  </> <comment>[test]</> test\n",
        formatter.format_record(&record).unwrap()
    );
}

#[test]
fn testItEscapesTheRecordFields() {
    let formatter = without_colors();
    let record = RecordFactory {
        message: "SELECT * FROM t WHERE a < 1 AND b > 2\u{1b}[2J\u{9b}2J".to_owned(),
        channel: "<fg=red>app</>".to_owned(),
        ..RecordFactory::default()
    }
    .create();

    let output = formatter.format_record(&record).unwrap();

    assert!(!output.contains('\u{1b}'));
    assert!(!output.contains('\u{9b}'));
    assert!(output.contains(&format!("[{}]", OutputFormatter::escape("<fg=red>app</>"))));
    assert!(output.contains(&OutputFormatter::escape(
        "SELECT * FROM t WHERE a < 1 AND b > 2"
    )));
}

#[test]
fn testItEscapesTheDumpedContext() {
    let formatter = without_colors();
    let record = RecordFactory {
        context: php_array!["user" => "<fg=red>alice</>"],
        ..RecordFactory::default()
    }
    .create();

    let output = formatter.format_record(&record).unwrap();

    assert!(output.contains(&OutputFormatter::escape(r#""user" => "<fg=red>alice</>""#)));
}

#[test]
fn testItKeepsTheMarkupAroundReplacedPlaceholders() {
    let formatter = without_colors();
    let record = RecordFactory {
        message: "Hello {user}".to_owned(),
        context: php_array!["user" => "<fg=red>alice</>"],
        ..RecordFactory::default()
    }
    .create();

    let output = formatter.format_record(&record).unwrap();

    assert!(output.contains(&format!(
        "Hello <comment>{}</>",
        OutputFormatter::escape("<fg=red>alice</>")
    )));
}

#[test]
fn testPlaceholderInMessageWithDataContext() {
    let formatter = without_colors();
    // LogRecord::$context must be an array, so the Data object is nested inside it
    let data = VarCloner::new(None).clone_var(&Value::from("alice"));
    let record = RecordFactory {
        message: "Hello {user}".to_owned(),
        context: php_array!["user" => Value::new_object(data)],
        ..RecordFactory::default()
    }
    .create();

    assert!(
        formatter
            .format_record(&record)
            .unwrap()
            .contains("Hello <comment>alice</>")
    );
}

#[rstest]
#[case("say \"hi\"", "say \"hi\"")]
#[case("\"alice\"", "\"alice\"")]
#[case("\"", "\"")]
#[case("\"a\nb\"", "\"a\\nb\"")]
#[case("a\nb", "a\\nb")]
fn testPlaceholderKeepsTheQuotesOfTheValue(#[case] value: &str, #[case] expected: &str) {
    let record = RecordFactory {
        message: "Hello {user}".to_owned(),
        context: php_array!["user" => value],
        ..RecordFactory::default()
    }
    .create();

    let output = without_colors().format_record(&record).unwrap();

    assert!(
        output.contains(&format!("Hello <comment>{expected}</>")),
        "{output}"
    );
}

/// `new ConsoleFormatter(['colors' => false, 'format' => '%message%'])`.
fn message_only() -> ConsoleFormatter {
    ConsoleFormatter::new(&ConsoleFormatterOptions {
        colors: Some(false),
        format: Some("%message%".to_owned()),
        ..ConsoleFormatterOptions::default()
    })
}

#[test]
fn testRemovingControlCharactersDoesNotCreatePlaceholders() {
    let record = RecordFactory {
        message: "Hello {user} and {user\u{1}} and {user\u{80}}".to_owned(),
        context: php_array!["user" => "alice"],
        ..RecordFactory::default()
    }
    .create();

    assert_eq!(
        "Hello <comment>alice</> and {user} and {user}",
        message_only().format_record(&record).unwrap()
    );
}

#[test]
fn testPlaceholderWithManyContextKeys() {
    let mut context = PhpArray::list((0..20_000).map(|_| Value::Null));
    context.insert("user", Value::from("alice"));
    let record = RecordFactory {
        message: "Hello {user}, \0{0}\0 and \u{0}20000\0".replace("{0}", "0"),
        context,
        ..RecordFactory::default()
    }
    .create();

    assert_eq!(
        "Hello <comment>alice</>, 0 and 20000",
        message_only().format_record(&record).unwrap()
    );
}
