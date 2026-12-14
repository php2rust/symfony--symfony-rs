//! The view of a PHP file that the extractor visitors read: the calls,
//! instantiations and attributes of a mago-syntax tree, given to the
//! visitors after their children (nikic/php-parser's `leaveNode()` order),
//! with class names resolved as php-parser's `NameResolver` resolves them.
//!
//! Upstream: none (it stands in for nikic/php-parser's nodes, `NodeTraverser` and `NameResolver`)

use std::collections::HashMap;

use mago_syntax::cst::{
    Argument, ArgumentList, Attribute, BinaryOperator, ClassLikeConstantSelector,
    ClassLikeMemberSelector, CompositeString, Expression, FunctionCall, Identifier, Instantiation,
    Literal, MethodCall, Namespace, PartialArgument, PartialArgumentList, Program, StringPart, Use,
    UseItem, UseItems,
};
use mago_syntax::walker::Walker;

/// A class-like name: php-parser's `Node\Name` after `NameResolver`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name(pub Vec<u8>);

impl Name {
    /// `toString()`.
    pub fn to_bytes(&self) -> &[u8] {
        &self.0
    }

    /// `getParts()`.
    pub fn parts(&self) -> Vec<&[u8]> {
        self.0.split(|b| *b == b'\\').collect()
    }

    /// `getLast()`.
    pub fn last(&self) -> &[u8] {
        self.0.rsplit(|b| *b == b'\\').next().unwrap_or_default()
    }
}

/// `Node\Arg` (a `Node\VariadicPlaceholder` is `Placeholder`).
#[derive(Debug, Clone, Copy)]
pub enum Arg<'n, 'a> {
    Arg {
        /// `$arg->name`.
        name: Option<&'a [u8]>,
        /// `$arg->value`.
        value: &'n Expression<'a>,
    },
    Placeholder,
}

impl<'n, 'a> Arg<'n, 'a> {
    /// `$arg->name?->toString()`.
    pub fn name(&self) -> Option<&'a [u8]> {
        match self {
            Arg::Arg { name, .. } => *name,
            Arg::Placeholder => None,
        }
    }

    /// `$arg->value`, for an `Arg`.
    pub fn value(&self) -> Option<&'n Expression<'a>> {
        match self {
            Arg::Arg { value, .. } => Some(value),
            Arg::Placeholder => None,
        }
    }
}

/// The kind of a node the visitors look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `Expr\MethodCall`.
    MethodCall,
    /// `Expr\FuncCall`.
    FuncCall,
    /// `Expr\New_`.
    New,
    /// `Node\Attribute`.
    Attribute,
}

/// A node as the visitors see it.
#[derive(Debug)]
pub struct Node<'n, 'a> {
    pub kind: Kind,
    /// The method's identifier (`MethodCall`), the function's or class's
    /// name (`FuncCall`, `New`, `Attribute`); `None` when it is an
    /// expression.
    pub name: Option<Name>,
    /// `getRawArgs()` / `$node->args`.
    pub args: Vec<Arg<'n, 'a>>,
    /// `getStartLine()`.
    pub line: usize,
}

/// The class constants `getStringValue()` reads through reflection:
/// `(class, constant)` to the constant's value when it is a string.
pub type ClassConstants<'c> = &'c (dyn Fn(&[u8], &[u8]) -> Option<Vec<u8>> + Send + Sync);

/// What a node is read against: the file's names and constants.
pub struct Scope<'c> {
    names: NameContext,
    constants: Option<ClassConstants<'c>>,
}

impl Scope<'_> {
    /// `AbstractVisitor::getStringValue()`.
    pub fn string_value(&self, expression: &Expression<'_>) -> Option<Vec<u8>> {
        if let Some(value) = string_scalar(expression) {
            return Some(value);
        }
        match unparenthesized(expression) {
            Expression::Binary(binary)
                if matches!(binary.operator, BinaryOperator::StringConcat(_)) =>
            {
                let mut left = self.string_value(binary.lhs)?;
                left.extend(self.string_value(binary.rhs)?);
                Some(left)
            }
            Expression::Assignment(assignment) if assignment.operator.is_assign() => {
                string_scalar(assignment.rhs)
            }
            Expression::Access(mago_syntax::cst::Access::ClassConstant(access)) => {
                let class = self.names.class_name(access.class)?;
                let ClassLikeConstantSelector::Identifier(constant) = &access.constant else {
                    return None;
                };
                (self.constants?)(&class.0, constant.value)
            }
            _ => None,
        }
    }
}

/// `$node instanceof Node\Scalar\String_`: its value. php-parser has no
/// node for parentheses, and gives a string without interpolation (a
/// heredoc or nowdoc too) as `String_`.
pub fn string_scalar(expression: &Expression<'_>) -> Option<Vec<u8>> {
    match unparenthesized(expression) {
        Expression::Literal(Literal::String(string)) => string.value.map(<[u8]>::to_vec),
        Expression::CompositeString(
            CompositeString::Document(_) | CompositeString::Interpolated(_),
        ) => {
            let parts = match unparenthesized(expression) {
                Expression::CompositeString(CompositeString::Document(d)) => &d.parts,
                Expression::CompositeString(CompositeString::Interpolated(i)) => &i.parts,
                _ => return None,
            };
            let mut value = Vec::new();
            for part in parts {
                let StringPart::Literal(literal) = part else {
                    return None;
                };
                value.extend_from_slice(literal.value?);
            }
            Some(value)
        }
        _ => None,
    }
}

/// The expression inside any parentheses.
pub fn unparenthesized<'n, 'a>(mut expression: &'n Expression<'a>) -> &'n Expression<'a> {
    while let Expression::Parenthesized(inner) = expression {
        expression = inner.expression;
    }
    expression
}

/// Walks `program` and gives each call, instantiation and attribute to
/// `leave`, children first.
pub fn traverse<'n, 'a>(
    program: &'n Program<'a>,
    content: &[u8],
    constants: Option<ClassConstants<'_>>,
    leave: &mut dyn FnMut(&Node<'n, 'a>, &Scope<'_>),
) {
    let mut state = State {
        lines: content
            .iter()
            .enumerate()
            .filter(|(_, b)| **b == b'\n')
            .map(|(i, _)| i)
            .collect(),
        scope: Scope {
            names: NameContext::default(),
            constants,
        },
        leave,
    };
    Traverser.walk_program(program, &mut state);
}

struct State<'s, 'c, 'n, 'a> {
    /// Offsets of the file's line feeds.
    lines: Vec<usize>,
    scope: Scope<'c>,
    leave: &'s mut dyn FnMut(&Node<'n, 'a>, &Scope<'_>),
}

impl State<'_, '_, '_, '_> {
    fn line(&self, offset: u32) -> usize {
        let offset = offset as usize;
        self.lines.partition_point(|&newline| newline < offset) + 1
    }
}

/// php-parser's `NameResolver` for class names: the namespace and the
/// class imports of `use` statements.
#[derive(Default)]
struct NameContext {
    namespace: Vec<u8>,
    /// Lowercase alias to the imported name.
    aliases: HashMap<Vec<u8>, Vec<u8>>,
}

impl NameContext {
    /// The class name an expression names: an identifier resolved, or
    /// `self`, `static` and `parent` as they are.
    fn class_name(&self, expression: &Expression<'_>) -> Option<Name> {
        match expression {
            Expression::Identifier(identifier) => Some(self.resolve(identifier)),
            Expression::Self_(_) => Some(Name(b"self".to_vec())),
            Expression::Static(_) => Some(Name(b"static".to_vec())),
            Expression::Parent(_) => Some(Name(b"parent".to_vec())),
            _ => None,
        }
    }

    fn resolve(&self, identifier: &Identifier<'_>) -> Name {
        match identifier {
            Identifier::FullyQualified(name) => Name(name.value[1..].to_vec()),
            Identifier::Local(name) => Name(self.resolve_relative(name.value)),
            Identifier::Qualified(name) => Name(self.resolve_relative(name.value)),
        }
    }

    fn resolve_relative(&self, name: &[u8]) -> Vec<u8> {
        if [&b"self"[..], b"static", b"parent"]
            .iter()
            .any(|special| name.eq_ignore_ascii_case(special))
        {
            return name.to_vec();
        }
        if name.len() > 10 && name[..10].eq_ignore_ascii_case(b"namespace\\") {
            return self.prefixed(&name[10..]);
        }
        let (first, rest) = match name.iter().position(|b| *b == b'\\') {
            Some(i) => (&name[..i], &name[i..]),
            None => (name, &b""[..]),
        };
        if let Some(import) = self.aliases.get(&first.to_ascii_lowercase()) {
            let mut resolved = import.clone();
            resolved.extend_from_slice(rest);
            return resolved;
        }
        self.prefixed(name)
    }

    fn prefixed(&self, name: &[u8]) -> Vec<u8> {
        if self.namespace.is_empty() {
            return name.to_vec();
        }
        let mut resolved = self.namespace.clone();
        resolved.push(b'\\');
        resolved.extend_from_slice(name);
        resolved
    }

    fn import(&mut self, prefix: Option<&[u8]>, item: &UseItem<'_>) {
        let name = identifier_text(&item.name);
        let mut full = match prefix {
            Some(prefix) => {
                let mut full = prefix.to_vec();
                full.push(b'\\');
                full
            }
            None => Vec::new(),
        };
        full.extend_from_slice(name.strip_prefix(b"\\").unwrap_or(name));
        let alias = match &item.alias {
            Some(alias) => alias.identifier.value.to_vec(),
            None => Name(full.clone()).last().to_vec(),
        };
        self.aliases.insert(alias.to_ascii_lowercase(), full);
    }
}

fn identifier_text<'a>(identifier: &Identifier<'a>) -> &'a [u8] {
    match identifier {
        Identifier::Local(name) => name.value,
        Identifier::Qualified(name) => name.value,
        Identifier::FullyQualified(name) => name.value,
    }
}

fn argument_list<'n, 'a>(list: &'n ArgumentList<'a>) -> Vec<Arg<'n, 'a>> {
    list.arguments
        .iter()
        .map(|argument| match argument {
            Argument::Positional(positional) => Arg::Arg {
                name: None,
                value: positional.value,
            },
            Argument::Named(named) => Arg::Arg {
                name: Some(named.name.value),
                value: named.value,
            },
        })
        .collect()
}

fn partial_argument_list<'n, 'a>(list: &'n PartialArgumentList<'a>) -> Vec<Arg<'n, 'a>> {
    list.arguments
        .iter()
        .map(|argument| match argument {
            PartialArgument::Positional(positional) => Arg::Arg {
                name: None,
                value: positional.value,
            },
            PartialArgument::Named(named) => Arg::Arg {
                name: Some(named.name.value),
                value: named.value,
            },
            _ => Arg::Placeholder,
        })
        .collect()
}

struct Traverser;

impl<'n, 'a> Walker<'n, 'a, State<'_, '_, 'n, 'a>> for Traverser {
    fn walk_in_namespace(&self, namespace: &'n Namespace<'a>, state: &mut State<'_, '_, 'n, 'a>) {
        state.scope.names = NameContext {
            namespace: namespace.name.as_ref().map_or_else(Vec::new, |name| {
                let text = identifier_text(name);
                text.strip_prefix(b"\\").unwrap_or(text).to_vec()
            }),
            aliases: HashMap::new(),
        };
    }

    fn walk_out_namespace(&self, _: &'n Namespace<'a>, state: &mut State<'_, '_, 'n, 'a>) {
        state.scope.names = NameContext::default();
    }

    fn walk_in_use(&self, r#use: &'n Use<'a>, state: &mut State<'_, '_, 'n, 'a>) {
        let names = &mut state.scope.names;
        match &r#use.items {
            UseItems::Sequence(sequence) => {
                for item in &sequence.items {
                    names.import(None, item);
                }
            }
            UseItems::MixedList(list) => {
                let prefix = identifier_text(&list.namespace);
                let prefix = prefix.strip_prefix(b"\\").unwrap_or(prefix);
                for item in list.items.iter().filter(|item| item.r#type.is_none()) {
                    names.import(Some(prefix), &item.item);
                }
            }
            // `use function` and `use const` import no class names.
            UseItems::TypedSequence(_) | UseItems::TypedList(_) => {}
        }
    }

    fn walk_out_method_call(&self, call: &'n MethodCall<'a>, state: &mut State<'_, '_, 'n, 'a>) {
        let name = match &call.method {
            ClassLikeMemberSelector::Identifier(identifier) => {
                Some(Name(identifier.value.to_vec()))
            }
            _ => None,
        };
        let node = Node {
            kind: Kind::MethodCall,
            name,
            args: argument_list(&call.argument_list),
            line: state.line(mago_span::HasSpan::span(call).start.offset),
        };
        (state.leave)(&node, &state.scope);
    }

    fn walk_out_function_call(
        &self,
        call: &'n FunctionCall<'a>,
        state: &mut State<'_, '_, 'n, 'a>,
    ) {
        // php-parser's `NameResolver` leaves function names as written.
        let name = match call.function {
            Expression::Identifier(identifier) => {
                let text = identifier_text(identifier);
                Some(Name(text.strip_prefix(b"\\").unwrap_or(text).to_vec()))
            }
            _ => None,
        };
        let node = Node {
            kind: Kind::FuncCall,
            name,
            args: argument_list(&call.argument_list),
            line: state.line(mago_span::HasSpan::span(call).start.offset),
        };
        (state.leave)(&node, &state.scope);
    }

    fn walk_out_instantiation(
        &self,
        instantiation: &'n Instantiation<'a>,
        state: &mut State<'_, '_, 'n, 'a>,
    ) {
        let node = Node {
            kind: Kind::New,
            name: state.scope.names.class_name(instantiation.class),
            args: instantiation
                .argument_list
                .as_ref()
                .map_or_else(Vec::new, argument_list),
            line: state.line(mago_span::HasSpan::span(instantiation).start.offset),
        };
        (state.leave)(&node, &state.scope);
    }

    fn walk_out_attribute(&self, attribute: &'n Attribute<'a>, state: &mut State<'_, '_, 'n, 'a>) {
        let node = Node {
            kind: Kind::Attribute,
            name: Some(state.scope.names.resolve(&attribute.name)),
            args: attribute
                .argument_list
                .as_ref()
                .map_or_else(Vec::new, partial_argument_list),
            line: state.line(mago_span::HasSpan::span(attribute).start.offset),
        };
        (state.leave)(&node, &state.scope);
    }
}
