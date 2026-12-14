//! Port of Symfony\Component\Translation\Extractor\Visitor\AbstractVisitor.php:
//! what the visitors of `PhpAstExtractor` share (a message added to the
//! catalogue with its source, string arguments of a call).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Extractor/Visitor/AbstractVisitor.php

pub mod constraint_visitor;
pub mod trans_method_visitor;
pub mod translatable_message_visitor;

pub use constraint_visitor::ConstraintVisitor;
use php_value::{Key, PhpArray, Value};
pub use trans_method_visitor::TransMethodVisitor;
pub use translatable_message_visitor::TranslatableMessageVisitor;

use super::php_ast::{Arg, Node, Scope};
use crate::message_catalogue::MessageCatalogue;

/// What `initialize()` gives a visitor: the catalogue, the file and the
/// message prefix.
pub struct Target<'t> {
    pub catalogue: &'t MessageCatalogue,
    /// The file name as the extractor has it.
    pub file: &'t [u8],
    pub prefix: &'t [u8],
}

/// `AbstractVisitor&NodeVisitor`: `leaveNode()` (the other hooks of
/// upstream's visitors do nothing).
pub trait NodeVisitor: Send + Sync {
    /// `leaveNode($node)`.
    fn leave_node(&self, node: &Node<'_, '_>, scope: &Scope<'_>, target: &Target<'_>);
}

/// A string argument list: PHP's array of strings with its keys
/// (`array_filter()` keeps them).
pub type Strings = Vec<(usize, Vec<u8>)>;

/// `addMessageToCatalogue($message, $domain, $line)`.
pub fn add_message_to_catalogue(
    target: &Target<'_>,
    message: &[u8],
    domain: Option<&[u8]>,
    line: usize,
) {
    let domain = domain.unwrap_or(b"messages");
    let mut translation = target.prefix.to_vec();
    translation.extend_from_slice(message);
    target.catalogue.set(message, &translation, domain);
    let mut metadata = match target.catalogue.get_metadata(message, domain) {
        Value::Array(metadata) => metadata,
        _ => PhpArray::new(),
    };
    let mut source = normalized_file_name(target.file);
    source.push(b':');
    source.extend_from_slice(line.to_string().as_bytes());
    let key = Key::from("sources");
    let mut sources = match metadata.get(&key) {
        Some(Value::Array(sources)) => sources.clone(),
        _ => PhpArray::new(),
    };
    // An array that only grows by appending has a free next key.
    let _ = sources.push(Value::String(source.into()));
    metadata.insert(key, Value::Array(sources));
    target
        .catalogue
        .set_metadata(message, Value::Array(metadata), domain);
}

/// `preg_replace('{[\\\\/]+}', '/', $this->file)`.
fn normalized_file_name(file: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(file.len());
    for &byte in file {
        if byte == b'\\' || byte == b'/' {
            if out.last() != Some(&b'/') {
                out.push(b'/');
            }
        } else {
            out.push(byte);
        }
    }
    out
}

/// An argument index of `getStringArguments()`: a position, an argument
/// name or an argument name pattern.
#[derive(Debug, Clone, Copy)]
pub enum Index<'i> {
    Position(usize),
    Name(&'i [u8]),
    /// `$indexIsRegex`: names matching this test.
    Pattern(fn(&[u8]) -> bool),
}

/// `getStringArguments($node, $index, $indexIsRegex)`.
pub fn get_string_arguments(node: &Node<'_, '_>, scope: &Scope<'_>, index: Index<'_>) -> Strings {
    let named = |matches: &dyn Fn(Option<&[u8]>) -> bool| -> Strings {
        // getStringNamedArguments(): array_filter() of the values.
        node.args
            .iter()
            .filter(|arg| matches!(arg, Arg::Arg { .. }))
            .filter(|arg| matches(arg.name()))
            .map(|arg| arg.value().and_then(|value| scope.string_value(value)))
            .enumerate()
            .filter_map(|(i, value)| {
                value
                    .filter(|v| !v.is_empty() && v.as_slice() != b"0")
                    .map(|v| (i, v))
            })
            .collect()
    };
    match index {
        Index::Position(position) => match node.args.get(position) {
            Some(Arg::Arg { value, .. }) => scope
                .string_value(value)
                .map_or_else(Vec::new, |value| vec![(0, value)]),
            _ => Vec::new(),
        },
        Index::Name(argument_name) => named(&|name| name == Some(argument_name)),
        Index::Pattern(test) => named(&|name| test(name.unwrap_or_default())),
    }
}

/// `hasNodeNamedArguments($node)`.
pub fn has_node_named_arguments(node: &Node<'_, '_>) -> bool {
    node.args.iter().any(|arg| arg.name().is_some())
}

/// `nodeFirstNamedArgumentIndex($node)`: `PHP_INT_MAX` without one.
pub fn node_first_named_argument_index(node: &Node<'_, '_>) -> usize {
    node.args
        .iter()
        .position(|arg| arg.name().is_some())
        .unwrap_or(usize::MAX)
}

/// `$strings[0] ?? null`.
pub fn first(strings: &Strings) -> Option<&[u8]> {
    strings
        .iter()
        .find(|(key, _)| *key == 0)
        .map(|(_, value)| value.as_slice())
}
