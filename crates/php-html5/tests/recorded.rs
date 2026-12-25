//! The parse trees, against PHP 8.4.27's `Dom\HTMLDocument`
//! (`tests/data/trees.json`, `scripts/record.sh php-html5`).
//!
//! Upstream: none

use std::fs;

use serde_json::{Value as Json, from_str, json};
use symfony_php_html5::{NodeKind, Tree, fragment_root, parse_document, parse_fragment, qualified};

/// The nodes below `id`: texts, and `[name, attributes, children]`.
fn dump(tree: &Tree, id: usize) -> Vec<Json> {
    tree.children(id)
        .into_iter()
        .filter_map(|child| match &tree.node(child)?.kind {
            NodeKind::Text(text) => Some(json!(text)),
            NodeKind::Element {
                name, attributes, ..
            } => {
                let attributes: Vec<Json> = attributes
                    .iter()
                    .map(|(name, value)| json!([qualified(name), value]))
                    .collect();
                Some(json!([qualified(name), attributes, dump(tree, child)]))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn parses_as_php() -> Result<(), Box<dyn std::error::Error>> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/trees.json");
    let cases: Vec<(Option<String>, String, Json)> = from_str(&fs::read_to_string(path)?)?;
    assert_eq!(23, cases.len());
    for (context, html, expected) in cases {
        let (tree, root) = if let Some(context) = &context {
            let tree = parse_fragment(&html, context);
            let root = fragment_root(&tree);
            (tree, root)
        } else {
            let tree = parse_document(&format!("<!DOCTYPE html><body>{html}"));
            let root = tree.first_element_by_name(0, "body");
            (tree, root)
        };
        let root = root.ok_or("no root")?;
        assert_eq!(
            expected,
            Json::from(dump(&tree, root)),
            "{html} in {context:?}"
        );
    }
    Ok(())
}
