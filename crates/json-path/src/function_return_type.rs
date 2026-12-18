//! `FunctionReturnType`: what a custom function's result can be used for.
//!
//! Upstream: symfony/json-path FunctionReturnType.php

/// `FunctionReturnType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FunctionReturnType {
    /// A JSON value that can be used in comparisons.
    Value,
    /// A boolean result usable as a filter expression (e.g. existence
    /// tests).
    Logical,
    /// A nodelist (array of matched nodes), not directly comparable.
    Nodes,
}

impl FunctionReturnType {
    /// The case's value.
    pub const fn value(self) -> &'static str {
        match self {
            Self::Value => "value",
            Self::Logical => "logical",
            Self::Nodes => "nodes",
        }
    }

    /// The case's name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Value => "Value",
            Self::Logical => "Logical",
            Self::Nodes => "Nodes",
        }
    }
}
