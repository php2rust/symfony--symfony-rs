//! Port of Symfony\Component\Translation\Extractor\Visitor\TransMethodVisitor.php:
//! the messages of `trans()` and `t()` calls.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Extractor/Visitor/TransMethodVisitor.php

use super::{
    Index, NodeVisitor, Scope, Target, add_messages, get_string_arguments,
    node_first_named_argument_index,
};
use crate::extractor::php_ast::{Kind, Node};

/// `TransMethodVisitor`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TransMethodVisitor;

impl TransMethodVisitor {
    pub fn new() -> Self {
        Self
    }
}

impl NodeVisitor for TransMethodVisitor {
    fn leave_node(&self, node: &Node, scope: &Scope<'_>, target: &Target<'_>) {
        if !matches!(node.kind, Kind::MethodCall | Kind::FuncCall) {
            return;
        }
        let Some(name) = &node.name else {
            return;
        };
        let name = name.last();
        if name == b"trans" || name == b"t" {
            let first_named_argument_index = node_first_named_argument_index(node);
            let message_argument: &[u8] = if name == b"t" && node.kind == Kind::FuncCall {
                b"message"
            } else {
                b"id"
            };
            let messages = get_string_arguments(
                node,
                scope,
                if 0 < first_named_argument_index {
                    Index::Position(0)
                } else {
                    Index::Name(message_argument)
                },
            );
            if messages.is_empty() {
                return;
            }
            let domains = get_string_arguments(
                node,
                scope,
                if 2 < first_named_argument_index {
                    Index::Position(2)
                } else {
                    Index::Name(b"domain")
                },
            );
            add_messages(target, &messages, &domains, node.line);
        }
    }
}
