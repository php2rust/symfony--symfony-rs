//! Port of Symfony\Component\Translation\Extractor\Visitor\ConstraintVisitor.php:
//! the messages of validation constraints, instantiated or as attributes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Extractor/Visitor/ConstraintVisitor.php

use mago_syntax::cst::{ArrayElement, Expression};

use super::{
    Index, NodeVisitor, Target, add_message_to_catalogue, get_string_arguments,
    has_node_named_arguments,
};
use crate::extractor::php_ast::{Arg, Kind, Node, Scope, string_scalar, unparenthesized};

/// `ConstraintVisitor`.
#[derive(Debug, Default, Clone)]
pub struct ConstraintVisitor {
    constraint_class_names: Vec<Vec<u8>>,
}

impl ConstraintVisitor {
    /// `new ConstraintVisitor($constraintClassNames)`.
    pub fn new(constraint_class_names: Vec<Vec<u8>>) -> Self {
        Self {
            constraint_class_names,
        }
    }

    pub fn constraint_class_names(&self) -> &[Vec<u8>] {
        &self.constraint_class_names
    }
}

/// `preg_match('/message/i', $name) > 0`.
fn is_message_name(name: &[u8]) -> bool {
    contains_message(name)
}

/// `false !== stripos($key, 'message')`.
fn contains_message(text: &[u8]) -> bool {
    text.windows(7).any(|w| w.eq_ignore_ascii_case(b"message"))
}

impl NodeVisitor for ConstraintVisitor {
    fn leave_node(&self, node: &Node<'_, '_>, scope: &Scope<'_>, target: &Target<'_>) {
        if !matches!(node.kind, Kind::New | Kind::Attribute) {
            return;
        }
        let Some(class_name) = &node.name else {
            return;
        };
        let is_constraint_class = class_name
            .parts()
            .iter()
            .any(|part| self.constraint_class_names.iter().any(|name| name == part));
        if !is_constraint_class {
            return;
        }
        let Some(Arg::Arg { value: arg, .. }) = node.args.first() else {
            return;
        };
        let messages: Vec<Vec<u8>> = if has_node_named_arguments(node) {
            get_string_arguments(node, scope, Index::Pattern(is_message_name))
                .into_iter()
                .map(|(_, message)| message)
                .collect()
        } else {
            let items = match unparenthesized(arg) {
                Expression::Array(array) => &array.elements,
                Expression::LegacyArray(array) => &array.elements,
                // There is no way to guess which argument is a message to be translated.
                _ => return,
            };
            let mut messages = Vec::new();
            for item in items {
                let ArrayElement::KeyValue(item) = item else {
                    continue;
                };
                let Some(key) = string_scalar(item.key) else {
                    continue;
                };
                if !contains_message(&key) {
                    continue;
                }
                let Some(value) = string_scalar(item.value) else {
                    continue;
                };
                messages.push(value);
                break;
            }
            messages
        };
        for message in &messages {
            add_message_to_catalogue(target, message, Some(b"validators"), node.line);
        }
    }
}
