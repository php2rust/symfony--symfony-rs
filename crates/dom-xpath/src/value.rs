//! The four XPath 1.0 types and their conversions (sections 1 and 4).
//!
//! Upstream: none

use crate::tree::XNode;

/// The value of an expression.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Nodes in document order, without duplicates.
    NodeSet(Vec<XNode>),
    Boolean(bool),
    Number(f64),
    String(String),
}
