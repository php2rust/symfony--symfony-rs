//! Port of Symfony\Bridge\Monolog\Tests\Formatter\ConsoleFormatterTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/Formatter/ConsoleFormatterTest.php

use php_value::{Value, php_array};
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_monolog_bridge::formatter::{ConsoleFormatter, ConsoleFormatterOptions};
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
