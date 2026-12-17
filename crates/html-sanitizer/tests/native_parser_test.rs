//! Port of Tests/Parser/NativeParserTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer Tests/Parser/NativeParserTest.php

use symfony_html_sanitizer::parser::{NativeParser, ParsedNode, Parser};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// `(nodeName, count(childNodes), childNodes[0]->nodeName)`.
fn shape(node: &ParsedNode) -> (String, usize, Option<String>) {
    (
        node.node_name(),
        node.child_nodes().len(),
        node.child_node_name(0),
    )
}

#[test]
fn testParseValid() -> TestResult {
    let node = NativeParser.parse("<div></div>", "body").ok_or("no node")?;
    assert_eq!(("BODY".to_owned(), 1, Some("DIV".to_owned())), shape(&node));
    Ok(())
}

#[test]
fn testParseHtml() -> TestResult {
    let html = "<div><p>Hello <strong>World</strong>!</p></div>";
    let node = NativeParser.parse(html, "body").ok_or("no node")?;
    assert_eq!(("BODY".to_owned(), 1, Some("DIV".to_owned())), shape(&node));
    Ok(())
}
