//! Port of Symfony\Component\Translation\Extractor\Visitor\TransMethodVisitor.php:
//! the messages of `trans()` and `t()` calls.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Extractor/Visitor/TransMethodVisitor.php

use super::{
    Index, NodeVisitor, Target, add_message_to_catalogue, first, get_string_arguments,
    node_first_named_argument_index,
};
use crate::extractor::php_ast::{Kind, Node, Scope};

/// `TransMethodVisitor`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TransMethodVisitor;

impl TransMethodVisitor {
    pub fn new() -> Self {
        Self
    }
}

impl NodeVisitor for TransMethodVisitor {
    fn leave_node(&self, node: &Node<'_, '_>, scope: &Scope<'_>, target: &Target<'_>) {
        if !matches!(node.kind, Kind::MethodCall | Kind::FuncCall) {
            return;
        }
        let Some(name) = &node.name else {
            return;
        };
        let name = name.last();
        if name == b"trans" || name == b"t" {
            let first_named_argument_index = node_first_named_argument_index(node);
            let messages = get_string_arguments(
                node,
                scope,
                if 0 < first_named_argument_index {
                    Index::Position(0)
                } else {
                    Index::Name(b"id")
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
            let domain = first(&domains);
            for (_, message) in &messages {
                add_message_to_catalogue(target, message, domain, node.line);
            }
        }
    }
}
