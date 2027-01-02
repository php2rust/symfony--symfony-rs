//! Port of Tests/Parser/NativeParserTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer Tests/Parser/NativeParserTest.php

use php2rs_rustfony_html_sanitizer::parser::{NativeParser, ParsedNode, Parser};
use rstest::rstest;
use symfony_php_html5::{NodeKind, qualified};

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

/// The number of elements named `name` below the node.
fn count(node: &ParsedNode, name: &str) -> usize {
    descendants(node, node.id)
        .into_iter()
        .filter(|&id| {
            matches!(
                node.tree.node(id).map(|n| &n.kind),
                Some(NodeKind::Element { name: found, .. }) if &*found.local == name
            )
        })
        .count()
}

/// The ids of the nodes below `id`.
fn descendants(node: &ParsedNode, id: usize) -> Vec<usize> {
    let mut found = Vec::new();
    let mut pending = node.tree.children(id);
    while let Some(id) = pending.pop() {
        found.push(id);
        pending.extend(node.tree.children(id));
    }
    found
}

/// `$node->innerHTML`, for the few characters that the tests encode.
fn inner_html(node: &ParsedNode, id: usize) -> String {
    // The text of a script is not encoded.
    let raw = matches!(
        node.tree.node(id).map(|n| &n.kind),
        Some(NodeKind::Element { name, .. }) if qualified(name) == "script"
    );
    let escape = |text: &str| {
        if raw {
            return text.to_owned();
        }
        text.replace('<', "&lt;").replace('>', "&gt;")
    };
    node.tree
        .children(id)
        .into_iter()
        .map(|id| match node.tree.node(id).map(|n| &n.kind) {
            Some(NodeKind::Element {
                name, attributes, ..
            }) => {
                let name = qualified(name);
                let attributes: Vec<String> = attributes
                    .iter()
                    .map(|(name, value)| format!(" {}=\"{value}\"", qualified(name)))
                    .collect();
                format!(
                    "<{name}{}>{}</{name}>",
                    attributes.concat(),
                    inner_html(node, id)
                )
            }
            Some(NodeKind::Text(text)) => escape(text),
            _ => String::new(),
        })
        .collect()
}

#[test]
fn testParseDoesNotCreateUnclosedFormattingElementsAgain() -> TestResult {
    let formatting: Vec<String> = (0..400).map(|i| format!("<b id={i}>")).collect();
    let formatting = formatting.concat();
    let html = format!("<p>{formatting}{}", "<p>x".repeat(1000));
    let node = NativeParser.parse(&html, "body").ok_or("no node")?;
    assert_eq!((400, 1001), (count(&node, "b"), count(&node, "p")));
    Ok(())
}

#[test]
fn testParseKeepsFormattingElements() -> TestResult {
    let html = r#"<p><B class="a"><i title="<b>x</b>">y</i></B> <A href="/"><u>z</u></a><textarea><b></textarea></p>"#;
    let node = NativeParser.parse(html, "body").ok_or("no node")?;
    assert_eq!(
        r#"<p><b class="a"><i title="<b>x</b>">y</i></b> <a href="/"><u>z</u></a><textarea>&lt;b&gt;</textarea></p>"#,
        inner_html(&node, node.id)
    );
    Ok(())
}

#[test]
fn testParseKeepsFormattingEndTagsInScripts() -> TestResult {
    let html = r#"<p>a<script>"</b>" "</strong>"</script></p>"#;
    let node = NativeParser.parse(html, "body").ok_or("no node")?;
    assert_eq!(html, inner_html(&node, node.id));
    Ok(())
}

#[test]
fn testParseIgnoresMetaCharset() -> TestResult {
    let html = r#"<meta charset="Windows-1252"><p>§ü</p>"#;
    let node = NativeParser.parse(html, "body").ok_or("no node")?;
    assert!(inner_html(&node, node.id).ends_with("<p>§ü</p>"));
    Ok(())
}

#[test]
fn testParseIgnoresFramesetInContext() -> TestResult {
    let html = "<frameset><frame></frameset><p>Hello</p>";
    let node = NativeParser.parse(html, "div").ok_or("no node")?;
    assert_eq!("DIV", node.node_name());
    assert_eq!("<p>Hello</p>", inner_html(&node, node.id));
    Ok(())
}

/// The tree keeps the node with its document: `isConnected` is that the
/// node is found from the document.
#[rstest]
#[case::body("body", "<b>Lorem</b>")]
#[case::div("div", "<b>Lorem</b>")]
#[case::caption("caption", "<b>Lorem</b>")]
#[case::col("col", "<b>Lorem</b>")]
#[case::image("image", "<b>Lorem</b>")]
#[case::plaintext("plaintext", "<b>Lorem</b>")]
#[case::tbody("tbody", "<b>Lorem</b>")]
#[case::td("td", "<b>Lorem</b>")]
#[case::tfoot("tfoot", "<b>Lorem</b>")]
#[case::th("th", "<b>Lorem</b>")]
#[case::thead("thead", "<b>Lorem</b>")]
#[case::tr("tr", "<b>Lorem</b>")]
#[case::colgroup("colgroup", "<col>")]
fn testParseReturnsANodeConnectedToItsDocument(
    #[case] context: &str,
    #[case] html: &str,
) -> TestResult {
    let node = NativeParser.parse(html, context).ok_or("no node")?;
    assert!(descendants(&node, 0).contains(&node.id));
    Ok(())
}

#[test]
fn testParseDeeplyNestedHtmlInATableCell() -> TestResult {
    let html = "<div>".repeat(40_000);
    let node = NativeParser.parse(&html, "td").ok_or("no node")?;
    assert_eq!(40_000, count(&node, "div"));
    Ok(())
}
