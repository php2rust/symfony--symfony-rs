//! Port of Tests/Visitor/Node/NodeTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer Tests/Visitor/Node/NodeTest.php

use std::time::{Duration, Instant};

use indexmap::IndexMap;
use php2rs_rustfony_html_sanitizer::visitor::node::{NodeKind, Tree};

fn element(tag_name: &str) -> NodeKind {
    NodeKind::Element {
        tag_name: tag_name.to_owned(),
        attributes: IndexMap::new(),
    }
}

fn text(text: &str) -> NodeKind {
    NodeKind::Text(text.to_owned())
}

#[test]
fn testRenderNestedNodes() {
    let mut document = Tree::new();
    let b = document.add_child(0, element("b"));
    document.set_attribute(b, "title", Some("x".to_owned()), false);
    document.add_child(b, text("a"));
    let blocked = document.add_child(b, NodeKind::Blocked);
    document.add_child(blocked, text("'"));
    document.add_child(blocked, element("br"));
    let i = document.add_child(blocked, element("i"));
    document.add_child(i, text("c"));
    document.add_child(0, text("d"));

    assert_eq!(
        r#"<b title="x">a&#039;<br /><i>c</i></b>d"#,
        document.render()
    );
    assert_eq!(
        r#"<b title="x">a&#039;<br /><i>c</i></b>"#,
        document.render_node(b)
    );
    assert_eq!("&#039;<br /><i>c</i>", document.render_node(blocked));
}

#[test]
fn testRenderDeeplyNestedNodesInLinearTime() {
    let mut flat = Tree::new();
    let mut nested = Tree::new();
    let mut parent = 0;
    for _ in 0..20_000 {
        flat.add_child(0, element("b"));
        flat.add_child(0, text("x"));
        let node = nested.add_child(parent, element("b"));
        parent = nested.add_child(node, NodeKind::Blocked);
        nested.add_child(parent, text("x"));
    }
    let quotes = text(&"'".repeat(200_000));
    flat.add_child(0, quotes.clone());
    nested.add_child(parent, quotes);

    let start = Instant::now();
    let flat_output = flat.render();
    let flat_time = start.elapsed();
    let start = Instant::now();
    let nested_output = nested.render();
    let nested_time = start.elapsed();

    let encoded = "&#039;".repeat(200_000);
    assert_eq!(
        format!("{}{encoded}", "<b></b>x".repeat(20_000)),
        flat_output
    );
    assert_eq!(
        format!(
            "{}{encoded}{}",
            "<b>x".repeat(20_000),
            "</b>".repeat(20_000)
        ),
        nested_output
    );
    assert!(nested_time < 10 * flat_time + Duration::from_secs(1));
}
