//! Port of Symfony\Component\HtmlSanitizer\Parser\NativeParser.php: the
//! input parsed as the children of a context element, as PHP 8.4's
//! `Dom\HTMLDocument` parses it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer Parser/NativeParser.php Parser/ParserInterface.php

use symfony_php_html5::{NodeKind, Tree, fragment_root, parse_document, parse_fragment, qualified};

/// The node `parse()` returns: the context element of a parse tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedNode {
    pub tree: Tree,
    pub id: usize,
}

impl ParsedNode {
    /// `$node->nodeName`.
    pub fn node_name(&self) -> String {
        node_name(&self.tree, self.id)
    }

    /// `$node->childNodes`.
    pub fn child_nodes(&self) -> Vec<usize> {
        self.tree.children(self.id)
    }

    /// `$node->childNodes->item($index)->nodeName`.
    pub fn child_node_name(&self, index: usize) -> Option<String> {
        self.child_nodes()
            .get(index)
            .map(|&id| node_name(&self.tree, id))
    }
}

/// `Dom\Node::$nodeName`: an HTML element's name in upper case.
fn node_name(tree: &Tree, id: usize) -> String {
    match tree.node(id).map(|n| &n.kind) {
        Some(NodeKind::Element { name, .. }) => {
            let qualified = qualified(name);
            if &*name.ns == "http://www.w3.org/1999/xhtml" {
                qualified.to_ascii_uppercase()
            } else {
                qualified
            }
        }
        Some(NodeKind::Text(_)) => "#text".to_owned(),
        Some(NodeKind::Comment(_)) => "#comment".to_owned(),
        Some(NodeKind::ProcessingInstruction(target, _)) => target.clone(),
        Some(NodeKind::Doctype) => "html".to_owned(),
        Some(NodeKind::Fragment) => "#document-fragment".to_owned(),
        Some(NodeKind::Document) | None => "#document".to_owned(),
    }
}

/// `ParserInterface`: parses the input as the children of `context`.
pub trait Parser: std::fmt::Debug + Send + Sync {
    /// The context node, or `None` when it has no children.
    fn parse(&self, html: &str, context: &str) -> Option<ParsedNode>;
}

/// `NativeParser`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeParser;

impl Parser for NativeParser {
    fn parse(&self, html: &str, context: &str) -> Option<ParsedNode> {
        // Wrapping the input does not work for these elements: the parser
        // ignores their start tag, turns "image" into "img" or reads
        // "</plaintext>" as text.
        let (tree, id) = if matches!(
            context,
            "caption"
                | "col"
                | "colgroup"
                | "image"
                | "plaintext"
                | "tbody"
                | "td"
                | "tfoot"
                | "th"
                | "thead"
                | "tr"
        ) {
            let tree = parse_fragment(html, context);
            let id = fragment_root(&tree)?;
            (tree, id)
        } else {
            let tree = parse_document(&format!("<!DOCTYPE html><{context}>{html}</{context}>"));
            let id = tree.first_element_by_name(0, context)?;
            (tree, id)
        };
        let parsed = ParsedNode { tree, id };
        (!parsed.child_nodes().is_empty()).then_some(parsed)
    }
}
