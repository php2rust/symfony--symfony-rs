//! Port of Symfony\Component\Translation\Extractor\Visitor\TranslatableMessageVisitor.php:
//! the messages of `new TranslatableMessage(...)`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Extractor/Visitor/TranslatableMessageVisitor.php

use super::{
    Index, NodeVisitor, Target, add_message_to_catalogue, first, get_string_arguments,
    node_first_named_argument_index,
};
use crate::extractor::php_ast::{Kind, Node, Scope};

/// `TranslatableMessage::class`.
const TRANSLATABLE_MESSAGE: &[u8] = b"Symfony\\Component\\Translation\\TranslatableMessage";

/// `TranslatableMessageVisitor`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TranslatableMessageVisitor;

impl TranslatableMessageVisitor {
    pub fn new() -> Self {
        Self
    }
}

impl NodeVisitor for TranslatableMessageVisitor {
    fn leave_node(&self, node: &Node<'_, '_>, scope: &Scope<'_>, target: &Target<'_>) {
        if node.kind != Kind::New {
            return;
        }
        let Some(class_name) = &node.name else {
            return;
        };
        // the name resolver gives a fully qualified name; templates without a "use"
        // statement resolve to the global namespace, which is accepted as well
        if ![TRANSLATABLE_MESSAGE, b"TranslatableMessage"].contains(&class_name.to_bytes()) {
            return;
        }
        let first_named_argument_index = node_first_named_argument_index(node);
        let messages = get_string_arguments(
            node,
            scope,
            if 0 < first_named_argument_index {
                Index::Position(0)
            } else {
                Index::Name(b"message")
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
