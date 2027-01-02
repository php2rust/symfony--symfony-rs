//! Port of Symfony\Component\Translation\Extractor\Visitor\AbstractVisitor.php:
//! what the visitors of `PhpAstExtractor` share (a message added to the
//! catalogue with its source, string arguments of a call).
//!
//! `getStringValues()` and its cache (`$resolvedValues`) are [`Scope`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Extractor/Visitor/AbstractVisitor.php

pub mod call_resolver;
pub mod constraint_visitor;
pub mod trans_method_visitor;
pub mod translatable_message_visitor;
pub mod variable_resolver;

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use call_resolver::{CallResolver, ConstantValue};
pub use constraint_visitor::ConstraintVisitor;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
pub use trans_method_visitor::TransMethodVisitor;
pub use translatable_message_visitor::TranslatableMessageVisitor;

use super::php_ast::{Arg, AssignedValue, ClassRef, Expr, ExprId, File, Node, Part};
use crate::message_catalogue::MessageCatalogue;

/// Strings by expression, the file's number first.
type ByExpression = RefCell<HashMap<(u64, ExprId), Vec<Vec<u8>>>>;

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
    fn leave_node(&self, node: &Node, scope: &Scope<'_>, target: &Target<'_>);
}

/// `AbstractVisitor::MAX_STRING_VALUES`.
const MAX_STRING_VALUES: usize = 256;

/// The class constants a caller knows: `(class, constant)` to the
/// constant's value when it is a string.
pub type ClassConstants<'c> = &'c (dyn Fn(&[u8], &[u8]) -> Option<Vec<u8>> + Send + Sync);

/// What the arguments of a node are read against: its file and the classes
/// that can be found. Each visitor has its own.
pub struct Scope<'s> {
    file: Arc<File>,
    calls: &'s CallResolver,
    constants: Option<ClassConstants<'s>>,
    /// `$resolvedValues`, by the expression's file and number.
    resolved_values: ByExpression,
}

impl<'s> Scope<'s> {
    pub(super) fn new(
        file: Arc<File>,
        calls: &'s CallResolver,
        constants: Option<ClassConstants<'s>>,
    ) -> Self {
        Self {
            file,
            calls,
            constants,
            resolved_values: RefCell::default(),
        }
    }

    /// The expression of an argument.
    pub fn expression(&self, id: ExprId) -> &Expr {
        self.file.expression(id)
    }

    /// `$node instanceof Node\Scalar\String_`: its value.
    pub fn string(&self, id: ExprId) -> Option<&[u8]> {
        match self.expression(id) {
            Expr::String(value) => Some(value),
            _ => None,
        }
    }

    /// `getStringValues($node)`: all the string values the expression can
    /// resolve to.
    pub fn string_values(&self, id: ExprId) -> Vec<Vec<u8>> {
        self.values(&self.file, id)
    }

    fn values(&self, file: &Arc<File>, id: ExprId) -> Vec<Vec<u8>> {
        match file.expression(id) {
            Expr::String(value) => vec![value.clone()],
            Expr::Concat(left, right) => {
                concatenate(&self.values(file, *left), &self.values(file, *right))
            }
            Expr::Interpolated(parts) => {
                let mut values = vec![Vec::new()];
                for part in parts {
                    values = match part {
                        Part::String(value) => concatenate(&values, std::slice::from_ref(value)),
                        Part::Expr(part) => concatenate(&values, &self.values(file, *part)),
                    };
                }
                values
            }
            // each branch is a message on its own, so keep the resolvable ones even when the other is dynamic
            Expr::Branches(branches) => branches
                .iter()
                .flat_map(|branch| self.values(file, *branch))
                .collect(),
            Expr::Assign(value) => self.values(file, *value),
            Expr::Variable { values, .. } => self.resolved(file, id, || {
                values
                    .iter()
                    .filter_map(|value| match value {
                        AssignedValue::Expr(value) => Some((Arc::clone(file), *value)),
                        AssignedValue::Param(_) => None,
                    })
                    .collect()
            }),
            Expr::MethodCall { .. } => {
                self.resolved(file, id, || self.calls.returned_values(file, id))
            }
            Expr::ClassConstant {
                class: ClassRef::Name(class),
                name: Some(name),
                ..
            } => self.constant(class.to_bytes(), name).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// The values of the expressions a variable or a call stands for.
    ///
    /// They are cached, as the same variables and methods can be reached
    /// many times while resolving a message.
    fn resolved(
        &self,
        file: &Arc<File>,
        id: ExprId,
        expressions: impl FnOnce() -> Vec<(Arc<File>, ExprId)>,
    ) -> Vec<Vec<u8>> {
        let key = (file.serial, id);
        if let Some(values) = self.resolved_values.borrow().get(&key) {
            return values.clone();
        }
        // an empty list is cached first to stop methods calling themselves
        self.resolved_values.borrow_mut().insert(key, Vec::new());
        let values = unique(
            expressions()
                .into_iter()
                .flat_map(|(file, expression)| self.values(&file, expression)),
        );
        self.resolved_values
            .borrow_mut()
            .insert(key, values.clone());
        values
    }

    /// The class constant, when it is a string. `self`, `static` and
    /// `parent` are no classes `\ReflectionClass` finds.
    fn constant(&self, class: &[u8], name: &[u8]) -> Option<Vec<u8>> {
        if [&b"self"[..], b"static", b"parent"]
            .iter()
            .any(|special| class.eq_ignore_ascii_case(special))
        {
            return None;
        }
        if let Some(value) = self.constants.and_then(|constants| constants(class, name)) {
            return Some(value);
        }
        match self.calls.constant(class, name) {
            Some(ConstantValue::String(value)) => Some(value),
            _ => None,
        }
    }
}

/// `concatenate($lefts, $rights)`: all the combinations of the values, or
/// none when there are too many.
fn concatenate(lefts: &[Vec<u8>], rights: &[Vec<u8>]) -> Vec<Vec<u8>> {
    if lefts.len().saturating_mul(rights.len()) > MAX_STRING_VALUES {
        return Vec::new();
    }
    lefts
        .iter()
        .flat_map(|left| rights.iter().map(move |right| [&left[..], right].concat()))
        .collect()
}

/// `array_values(array_unique($values))`.
fn unique(values: impl Iterator<Item = Vec<u8>>) -> Vec<Vec<u8>> {
    let mut unique = Vec::new();
    for value in values {
        if !unique.contains(&value) {
            unique.push(value);
        }
    }
    unique
}

/// `addMessageToCatalogue($message, $domain, $line)`.
pub fn add_message_to_catalogue(
    target: &Target<'_>,
    message: &[u8],
    domain: Option<&[u8]>,
    line: usize,
) {
    if message.is_empty() {
        return;
    }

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
pub fn get_string_arguments(node: &Node, scope: &Scope<'_>, index: Index<'_>) -> Vec<Vec<u8>> {
    // getStringNamedArguments()
    let named = |matches: &dyn Fn(Option<&[u8]>) -> bool| {
        unique(
            node.args
                .iter()
                .filter(|arg| matches(arg.name()))
                .filter_map(Arg::value)
                .flat_map(|value| scope.string_values(value))
                .filter(|value| !value.is_empty()),
        )
    };
    match index {
        Index::Position(position) => match node.args.get(position).and_then(Arg::value) {
            Some(value) => unique(scope.string_values(value).into_iter()),
            None => Vec::new(),
        },
        Index::Name(argument_name) => named(&|name| name == Some(argument_name)),
        Index::Pattern(test) => named(&|name| test(name.unwrap_or_default())),
    }
}

/// `hasNodeNamedArguments($node)`.
pub fn has_node_named_arguments(node: &Node) -> bool {
    node.args.iter().any(|arg| arg.name().is_some())
}

/// `nodeFirstNamedArgumentIndex($node)`: `PHP_INT_MAX` without one.
pub fn node_first_named_argument_index(node: &Node) -> usize {
    node.args
        .iter()
        .position(|arg| arg.name().is_some())
        .unwrap_or(usize::MAX)
}

/// `foreach ($messages as $message) foreach ($domains ?: [null] as
/// $domain)`: each message added to each domain.
fn add_messages(target: &Target<'_>, messages: &[Vec<u8>], domains: &[Vec<u8>], line: usize) {
    for message in messages {
        if domains.is_empty() {
            add_message_to_catalogue(target, message, None, line);
        }
        for domain in domains {
            add_message_to_catalogue(target, message, Some(domain), line);
        }
    }
}
