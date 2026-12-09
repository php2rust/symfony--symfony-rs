//! Port of Compiler/Parser/JavascriptSequenceParserTest.php.
//!
//! The provider rows are recorded (tests/data/providers.json).
//!
//! Upstream: symfony/asset-mapper Tests/Compiler/Parser/JavascriptSequenceParserTest.php

use php_value::Value;
use symfony_asset_mapper::compiler::parser::JavascriptSequenceParser;

use crate::common::{TestResult, bytes, provider};

fn position(v: &Value) -> usize {
    match v {
        Value::Int(i) => usize::try_from(*i).unwrap_or_else(|e| panic!("{e}")),
        other => panic!("not an int: {other:?}"),
    }
}

fn flag(v: &Value) -> bool {
    matches!(v, Value::Bool(true))
}

/// `new JavascriptSequenceParser($content)` parsed until `$position`.
fn parse<'a>(
    content: &'a [u8],
    at: &Value,
) -> Result<JavascriptSequenceParser<'a>, symfony_asset_mapper::Error> {
    let mut parser = JavascriptSequenceParser::new(content);
    parser.parse_until(position(at))?;
    Ok(parser)
}

#[test]
fn testParseEmptyContent() {
    let parser = JavascriptSequenceParser::new(b"");

    assert!(parser.is_executable());
}

#[test]
fn testItThrowsWhenOutOfBounds() {
    let mut parser = JavascriptSequenceParser::new(b"");

    let e = parser
        .parse_until(1)
        .err()
        .unwrap_or_else(|| panic!("no exception"));
    assert!(e.class().is_runtime());
    assert!(
        e.message_lossy()
            .contains("Cannot parse beyond the end of the content.")
    );
}

#[test]
fn testItThrowWhenBackward() -> TestResult {
    let mut parser = JavascriptSequenceParser::new(b"  ");

    parser.parse_until(2)?;

    let e = parser
        .parse_until(1)
        .err()
        .unwrap_or_else(|| panic!("no exception"));
    assert!(e.class().is_runtime());
    assert!(e.message_lossy().contains("Cannot parse backwards."));
    Ok(())
}

#[test]
fn testParseToTheEnd() -> TestResult {
    let mut parser = JavascriptSequenceParser::new(b"123");
    parser.parse_until(3)?;

    assert!(parser.is_executable());
    Ok(())
}

#[test]
fn testParseSequence() -> TestResult {
    for (name, args) in provider("JavascriptSequenceParserTest", "testParseSequence") {
        let content = bytes(&args[0]);
        let parser = parse(&content, &args[1])?;

        assert_eq!(parser.is_executable(), flag(&args[2]), "{name}");
    }
    Ok(())
}

#[test]
fn testIdentifyComment() -> TestResult {
    for (name, args) in provider("JavascriptSequenceParserTest", "testIdentifyComment") {
        let content = bytes(&args[0]);
        let parser = parse(&content, &args[1])?;
        let is_comment = flag(&args[2]);

        assert_eq!(parser.is_comment(), is_comment, "{name}");
        assert_eq!(parser.is_executable(), !is_comment, "{name}");
    }
    Ok(())
}

#[test]
fn testIdentifyStrings() -> TestResult {
    for (name, args) in provider("JavascriptSequenceParserTest", "testIdentifyStrings") {
        let content = bytes(&args[0]);
        let parser = parse(&content, &args[1])?;

        assert_eq!(parser.is_string(), flag(&args[2]), "{name}");
    }
    Ok(())
}
