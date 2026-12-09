//! Why an expression gives no result: libxml's XPath errors, which PHP
//! reports as warnings before `evaluate()` and `query()` return `false`.
//!
//! Upstream: none

use std::fmt;

/// An XPath error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XPathError {
    /// A syntax error.
    Invalid,
    /// A step or a name test with a prefix that is not registered.
    UndefinedNamespacePrefix,
    /// A call to a function libxml does not know.
    UnregisteredFunction(String),
    /// `$name` with no such variable.
    UndefinedVariable,
    /// An operand of the wrong type (`count(1)`, `1 | 2`).
    InvalidType,
    /// A function called with the wrong number of arguments.
    InvalidArity,
    /// A literal without its closing quote.
    UnfinishedLiteral,
    /// A predicate without its closing `]`.
    InvalidPredicate,
    /// `processing-instruction(` followed by something other than a
    /// literal.
    StartOfLiteral,
    /// `processing-instruction("target"` without `)`.
    MissingClosingBrace,
    /// `position()` outside a predicate.
    InvalidContextPosition,
    /// `last()` outside a predicate.
    InvalidContextSize,
}

impl XPathError {
    /// The warnings PHP gives, in order, without the
    /// `DOMXPath::evaluate(): ` prefix.
    pub fn warnings(&self) -> Vec<String> {
        match self {
            Self::Invalid => vec!["Invalid expression".to_owned()],
            Self::UndefinedNamespacePrefix => vec!["Undefined namespace prefix".to_owned()],
            Self::UnregisteredFunction(name) => vec![
                format!("xmlXPathCompOpEval: function {name} not found"),
                "Unregistered function".to_owned(),
            ],
            Self::UndefinedVariable => vec!["Undefined variable".to_owned()],
            Self::InvalidType => vec!["Invalid type".to_owned()],
            Self::InvalidArity => vec!["Invalid number of arguments".to_owned()],
            Self::UnfinishedLiteral => vec!["Unfinished literal".to_owned()],
            Self::InvalidPredicate => vec!["Invalid predicate".to_owned()],
            Self::StartOfLiteral => {
                vec![
                    "Start of literal".to_owned(),
                    "Invalid expression".to_owned(),
                ]
            }
            Self::MissingClosingBrace => vec!["Missing closing curly brace".to_owned()],
            Self::InvalidContextPosition => vec!["Invalid context position".to_owned()],
            Self::InvalidContextSize => vec!["Invalid context size".to_owned()],
        }
    }
}

impl fmt::Display for XPathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.warnings().join("; "))
    }
}

impl std::error::Error for XPathError {}
