//! `DOMXPath::evaluate()` and `DOMXPath::query()` as PHP 8.4.27 runs them
//! on libxml 2.9.14: XPath 1.0 (axes, node tests, predicates, operators,
//! the core function library) over any DOM that implements [`Tree`].
//! Written from the XPath 1.0 recommendation and PHP's observed answers
//! (`tests/data/xpath.json`, recorded by `scripts/record.sh
//! dom-xpath`); no libxml source is used. See README.md for the
//! contract.
//!
//! Upstream: none

#![forbid(unsafe_code)]

mod ast;
pub mod error;
mod eval;
pub mod html;
mod lexer;
mod number;
pub mod tree;
pub mod value;

use std::collections::HashMap;

pub use error::XPathError;
pub use tree::{AttributeNode, NodeId, NodeType, QName, Tree, XNode};
pub use value::Value;

/// `new DOMXPath($document)`: the document and the registered prefixes.
pub struct DomXPath<'t, T: Tree + ?Sized> {
    tree: &'t T,
    namespaces: HashMap<String, String>,
}

impl<'t, T: Tree + ?Sized> DomXPath<'t, T> {
    /// `new DOMXPath($document)`.
    pub fn new(tree: &'t T) -> Self {
        Self {
            tree,
            namespaces: HashMap::new(),
        }
    }

    /// `registerNamespace($prefix, $namespace)`.
    pub fn register_namespace(&mut self, prefix: &str, namespace: &str) -> bool {
        self.namespaces
            .insert(prefix.to_owned(), namespace.to_owned());
        true
    }

    /// The default context node: the document element, else the
    /// document.
    fn default_context(&self) -> XNode {
        let root = self.tree.root();
        XNode::Node(
            self.tree
                .children(root)
                .iter()
                .copied()
                .find(|c| self.tree.node_type(*c) == NodeType::Element)
                .unwrap_or(root),
        )
    }

    /// `evaluate($expression, $contextNode)`. The expression ends at its
    /// first NUL byte.
    ///
    /// # Errors
    ///
    /// [`XPathError`] where PHP warns and returns `false`.
    pub fn evaluate(&self, expression: &[u8], context: Option<XNode>) -> Result<Value, XPathError> {
        let end = expression
            .iter()
            .position(|b| *b == 0)
            .unwrap_or(expression.len());
        let text = std::str::from_utf8(expression.get(..end).unwrap_or_default())
            .map_err(|_| XPathError::Invalid)?;
        let expr = ast::parse(lexer::tokenize(text)?)?;
        let evaluator = eval::Evaluator::new(self.tree, &self.namespaces);
        evaluator.evaluate(&expr, context.unwrap_or_else(|| self.default_context()))
    }

    /// `query($expression, $contextNode)`: the nodes; an expression that
    /// is not a node-set gives an empty list.
    ///
    /// # Errors
    ///
    /// [`XPathError`] where PHP warns and returns `false`.
    pub fn query(
        &self,
        expression: &[u8],
        context: Option<XNode>,
    ) -> Result<Vec<XNode>, XPathError> {
        Ok(match self.evaluate(expression, context)? {
            Value::NodeSet(nodes) => nodes,
            _ => Vec::new(),
        })
    }

    /// The string-value of a node (`$node->textContent` of an element,
    /// `$attr->value`).
    pub fn string_value(&self, node: XNode) -> String {
        eval::Evaluator::new(self.tree, &self.namespaces).string_value(node)
    }
}
