//! Port of Symfony\Component\HtmlSanitizer\Parser\NativeParser.php: the
//! input parsed as the children of a context element, as PHP 8.4's
//! `Dom\HTMLDocument` parses it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer Parser/NativeParser.php Parser/ParserInterface.php

use std::hash::{BuildHasher, RandomState};
use std::sync::LazyLock;

use regex::Regex;
use symfony_php_html5::{
    LocalName, NodeKind, Tree, fragment_root, parse_document, parse_fragment, qualified,
};

use crate::text_sanitizer::built_in_text;

/// The place of the alias in the tags of formatting elements.
static FORMATTING_TAG: LazyLock<Regex> = LazyLock::new(|| {
    built_in_text(
        r"(?i-u)<(/?)((?:a|b|big|code|em|font|i|nobr|s|small|strike|strong|tt|u)[\t\n\x0C\r />])",
    )
});

/// The parser creates unclosed formatting elements such as `<b>` again
/// before each block that follows them, which can exhaust the memory. With
/// another name it handles them as ordinary elements.
#[derive(Debug)]
struct FormattingAlias(String);

impl FormattingAlias {
    /// A random name that `html` does not contain.
    fn new(html: &str) -> Self {
        let html = html.to_ascii_lowercase();
        let random = RandomState::new();
        let mut attempt = 0_u64;
        loop {
            let alias = format!("x{:016x}", random.hash_one(attempt));
            if !html.contains(&alias) {
                return Self(alias);
            }
            attempt += 1;
        }
    }

    /// `html` with the alias before the names of its formatting elements.
    fn apply(&self, html: &str) -> String {
        FORMATTING_TAG
            .replace_all(html, format!("<${{1}}{}${{2}}", self.0))
            .into_owned()
    }

    /// Gives the elements below `id` their names again. The alias is also
    /// removed where the input had such tags in texts or attribute values.
    fn remove(&self, tree: &mut Tree, id: usize) {
        let mut pending = tree.children(id);
        while let Some(id) = pending.pop() {
            pending.extend(tree.children(id));
            match &mut tree.nodes[id].kind {
                NodeKind::Element {
                    name, attributes, ..
                } => {
                    if let Some(original) = name.local.strip_prefix(self.0.as_str()) {
                        name.local = LocalName::from(original);
                    }
                    for (_, value) in attributes {
                        self.remove_from_text(value);
                    }
                }
                NodeKind::Text(text) => self.remove_from_text(text),
                _ => {}
            }
        }
    }

    fn remove_from_text(&self, text: &mut String) {
        if text.contains(&self.0) {
            *text = text
                .replace(&format!("<{}", self.0), "<")
                .replace(&format!("</{}", self.0), "</");
        }
    }
}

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

    /// `$parser instanceof NativeParser`: plain text is then not parsed.
    fn is_native(&self) -> bool {
        false
    }
}

/// `NativeParser`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeParser;

impl Parser for NativeParser {
    fn is_native(&self) -> bool {
        true
    }

    fn parse(&self, html: &str, context: &str) -> Option<ParsedNode> {
        let alias = FormattingAlias::new(html);
        let html = alias.apply(html);
        // Wrapping the input does not work for these elements: the parser
        // ignores their start tag, turns "image" into "img" or reads
        // "</plaintext>" as text.
        let (mut tree, id) = if matches!(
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
            let tree = parse_fragment(&html, context);
            let id = fragment_root(&tree)?;
            (tree, id)
        } else {
            // Without an explicit body, a frameset in the input replaces the
            // implied body and the context element with it.
            let body = if matches!(context, "body" | "frameset" | "head" | "html") {
                ""
            } else {
                "<body>"
            };
            let tree = parse_document(&format!(
                "<!DOCTYPE html>{body}<{context}>{html}</{context}>"
            ));
            let id = tree.first_element_by_name(0, context)?;
            (tree, id)
        };
        if tree.children(id).is_empty() {
            return None;
        }
        alias.remove(&mut tree, id);
        Some(ParsedNode { tree, id })
    }
}
