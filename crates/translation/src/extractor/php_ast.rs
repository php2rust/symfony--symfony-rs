//! The view of a PHP file that the extractor visitors read: the calls,
//! instantiations and attributes of a mago-syntax tree in
//! nikic/php-parser's `leaveNode()` order (children first), the expressions
//! they are given, and the class-likes the file declares. Class names are
//! resolved as php-parser's `NameResolver` resolves them.
//!
//! The tree is an own copy without the parser's arena, so that the methods
//! of one file can be read while another one is visited. It is annotated
//! while it is made: a variable with the values assigned to it
//! (`VariableResolver`), a method with the expressions it returns
//! (`CallResolver`).
//!
//! Upstream: none (it stands in for nikic/php-parser's nodes, `NodeTraverser` and `NameResolver`)

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use mago_span::HasSpan as _;
use mago_syntax::cst::{
    Access, AnonymousClass, Argument, ArgumentList, ArrayElement, ArrowFunction, Assignment,
    AssignmentOperator, Attribute, Binary, BinaryOperator, Call, Class, ClassLikeConstant,
    ClassLikeConstantSelector, ClassLikeMemberSelector, Closure, ClosureUseClauseVariable,
    CompositeString, Conditional, DoWhile, Enum, EnumCase, EnumCaseItem, Expression, For, Foreach,
    Function, FunctionCall, FunctionLikeParameter, FunctionLikeParameterList, Hint, HookedProperty,
    Identifier, If, Instantiation, Interface, Literal, Match, MatchArm, Method, MethodCall,
    Modifier, Namespace, NullSafeMethodCall, PartialApplication, PartialArgument,
    PartialArgumentList, PlainProperty, PropertyHook, PropertyItem, Return, StringPart, Switch,
    Trait, TraitUse, TraitUseAdaptation, TraitUseMethodReference, TraitUseSpecification, Try,
    UnaryPrefix, UnaryPrefixOperator, Use, UseItem, UseItems, Variable, While,
};
use mago_syntax::walker::Walker;

use super::visitor::variable_resolver::{CompoundAssign, VariableResolver};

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

/// The number of an expression in its file ([`File::expression`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExprId(usize);

/// A `Node\Expr`, as far as the extractor reads it. php-parser has no node
/// for parentheses, and neither has this tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    /// `Scalar\String_`: a string without interpolation (a heredoc or
    /// nowdoc too).
    String(Vec<u8>),
    /// `BinaryOp\Concat`.
    Concat(ExprId, ExprId),
    /// `Scalar\InterpolatedString`.
    Interpolated(Vec<Part>),
    /// The branches of an `Expr\Ternary`, `BinaryOp\Coalesce` or
    /// `Expr\Match_`.
    Branches(Vec<ExprId>),
    /// `Expr\Assign`: the assigned expression.
    Assign(ExprId),
    /// `Expr\Variable` with a name, and `VariableResolver::ASSIGNED_VALUES`.
    Variable {
        name: Vec<u8>,
        values: Vec<AssignedValue>,
    },
    /// `Expr\New_`: the class, unless it is an expression or anonymous.
    New(Option<Name>),
    /// `Expr\MethodCall`, `Expr\NullsafeMethodCall` or `Expr\StaticCall`.
    MethodCall {
        on: ClassRef,
        /// The method's name, unless it is an expression.
        method: Option<Vec<u8>>,
        /// The class the call is made from.
        class: Option<Name>,
    },
    /// `Expr\ClassConstFetch`.
    ClassConstant {
        class: ClassRef,
        name: Option<Vec<u8>>,
        /// The class the constant is read from.
        from: Option<Name>,
    },
    /// `Expr\PropertyFetch` or `Expr\NullsafePropertyFetch`.
    Property {
        object: ExprId,
        name: Option<Vec<u8>>,
    },
    /// `Expr\Array_`: the items with a key.
    Array(Vec<(ExprId, ExprId)>),
    /// Any other expression.
    Other,
}

/// What a method is called on, or a constant is read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClassRef {
    /// A `Node\Name`.
    Name(Name),
    Expr(ExprId),
}

/// A part of an interpolated string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    String(Vec<u8>),
    Expr(ExprId),
}

/// `Node\Expr|Node\Param`: a value a variable may hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssignedValue {
    Expr(ExprId),
    /// A parameter, with its type.
    Param(Type),
}

/// A type declaration, as far as class names are read from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    /// A class name, `self`, `static` or `parent`; of a nullable type too.
    Name(Name),
    Union(Vec<Self>),
    /// No type, a built-in one or an intersection.
    Other,
}

/// `Node\Arg` (a `Node\VariadicPlaceholder` is `Placeholder`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arg {
    Arg {
        /// `$arg->name`.
        name: Option<Vec<u8>>,
        /// `$arg->value`.
        value: ExprId,
    },
    Placeholder,
}

impl Arg {
    /// `$arg->name?->toString()`.
    pub fn name(&self) -> Option<&[u8]> {
        match self {
            Self::Arg { name, .. } => name.as_deref(),
            Self::Placeholder => None,
        }
    }

    /// `$arg->value`, for an `Arg`.
    pub fn value(&self) -> Option<ExprId> {
        match self {
            Self::Arg { value, .. } => Some(*value),
            Self::Placeholder => None,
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
pub struct Node {
    pub kind: Kind,
    /// The method's identifier (`MethodCall`), the function's or class's
    /// name (`FuncCall`, `New`, `Attribute`); `None` when it is an
    /// expression.
    pub name: Option<Name>,
    /// `getRawArgs()` / `$node->args`.
    pub args: Vec<Arg>,
    /// `getStartLine()`.
    pub line: usize,
}

/// The kinds of class-like that the visitors tell apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassKind {
    Class,
    /// An enum with a backing type.
    BackedEnum,
    /// An interface, a trait or an enum without a backing type.
    Other,
}

/// A `Stmt\ClassLike` with a name.
#[derive(Debug)]
pub struct ClassLike {
    /// `$node->namespacedName`.
    pub name: Name,
    pub kind: ClassKind,
    pub parent: Option<Name>,
    /// The interfaces it implements, or extends as an interface.
    pub interfaces: Vec<Name>,
    pub traits: Vec<Name>,
    /// `Trait::method insteadof Other`: `(Other, method)`.
    pub excluded_methods: Vec<(Name, Vec<u8>)>,
    /// `Trait::method as alias`.
    pub method_aliases: Vec<MethodAlias>,
    pub constants: Vec<Constant>,
    /// The names of an enum's cases.
    pub cases: Vec<Vec<u8>>,
    pub properties: Vec<ClassProperty>,
    pub methods: Vec<ClassMethod>,
}

/// `Trait::method as alias` in a `use` statement.
#[derive(Debug)]
pub struct MethodAlias {
    pub r#trait: Option<Name>,
    pub method: Vec<u8>,
    pub alias: Vec<u8>,
}

/// A class constant.
#[derive(Debug)]
pub struct Constant {
    pub name: Vec<u8>,
    pub is_private: bool,
    pub value: ExprId,
}

/// A property, a promoted one too.
#[derive(Debug, Clone)]
pub struct ClassProperty {
    pub name: Vec<u8>,
    pub is_private: bool,
    pub r#type: Type,
}

/// A `Stmt\ClassMethod`.
#[derive(Debug)]
pub struct ClassMethod {
    pub name: Vec<u8>,
    pub return_type: Type,
    /// `CallResolver::RETURNED_EXPRESSIONS`.
    pub returned: Vec<ExprId>,
}

/// A parsed and annotated file.
#[derive(Debug)]
pub struct File {
    /// A number no other parsed file has (the identity of its nodes).
    pub(super) serial: u64,
    /// `ReflectionMethod::getFileName()` of the methods it declares.
    pub path: PathBuf,
    /// The nodes the visitors look at, children first.
    pub nodes: Vec<Node>,
    /// The class-likes it declares.
    pub class_likes: Vec<ClassLike>,
    expressions: Vec<Expr>,
}

impl File {
    /// The parsed `content`, or nothing for a syntax error.
    pub fn parse(path: &Path, content: &[u8]) -> Option<Self> {
        static SERIAL: AtomicU64 = AtomicU64::new(0);

        let arena = mago_allocator::LocalArena::new();
        let program = mago_syntax::parser::parse_file_content(
            &arena,
            mago_database::file::FileId::zero(),
            content,
        );
        if !program.errors.is_empty() {
            return None;
        }
        let mut builder = Builder {
            lines: content
                .iter()
                .enumerate()
                .filter(|(_, b)| **b == b'\n')
                .map(|(i, _)| i)
                .collect(),
            names: NameContext::default(),
            ids: HashMap::new(),
            variables: VariableResolver::new(),
            classes: Vec::new(),
            returns: Vec::new(),
            file: Self {
                serial: SERIAL.fetch_add(1, Ordering::Relaxed),
                path: path.to_path_buf(),
                nodes: Vec::new(),
                class_likes: Vec::new(),
                expressions: Vec::new(),
            },
        };
        Traverser.walk_program(program, &mut builder);
        Some(builder.file)
    }

    /// The expression with this number.
    pub fn expression(&self, id: ExprId) -> &Expr {
        self.expressions.get(id.0).unwrap_or(&Expr::Other)
    }
}

/// The tree in the making.
struct Builder {
    /// Offsets of the file's line feeds.
    lines: Vec<usize>,
    names: NameContext,
    /// The number of each expression left, by its address.
    ids: HashMap<usize, ExprId>,
    variables: VariableResolver,
    /// `CallResolver::$classes`: the class-likes being walked; anonymous
    /// ones have no name.
    classes: Vec<Option<ClassLike>>,
    /// `CallResolver::$returns`: the expressions returned by the
    /// function-likes being walked.
    returns: Vec<Vec<ExprId>>,
    file: File,
}

fn address(expression: &Expression<'_>) -> usize {
    std::ptr::from_ref(expression).addr()
}

impl Builder {
    fn line(&self, offset: u32) -> usize {
        let offset = offset as usize;
        self.lines.partition_point(|&newline| newline < offset) + 1
    }

    fn push(&mut self, expression: Expr) -> ExprId {
        let id = ExprId(self.file.expressions.len());
        self.file.expressions.push(expression);
        id
    }

    /// The number of an expression that was left.
    fn id(&mut self, expression: &Expression<'_>) -> ExprId {
        match self.ids.get(&address(expression)) {
            Some(id) => *id,
            None => self.push(Expr::Other),
        }
    }

    /// The class the walk is in (`end($this->classes) ?: null`).
    fn class(&self) -> Option<Name> {
        self.classes
            .last()?
            .as_ref()
            .map(|class_like| class_like.name.clone())
    }

    fn class_like(&mut self) -> Option<&mut ClassLike> {
        self.classes.last_mut()?.as_mut()
    }

    fn class_ref(&mut self, expression: &Expression<'_>) -> ClassRef {
        match self.names.class_name(expression) {
            Some(name) => ClassRef::Name(name),
            None => ClassRef::Expr(self.id(expression)),
        }
    }

    fn method_call(&mut self, on: ClassRef, method: &ClassLikeMemberSelector<'_>) -> Expr {
        Expr::MethodCall {
            on,
            method: selected(method),
            class: self.class(),
        }
    }

    fn argument_list(&mut self, list: &ArgumentList<'_>) -> Vec<Arg> {
        list.arguments
            .iter()
            .map(|argument| match argument {
                Argument::Positional(positional) => Arg::Arg {
                    name: None,
                    value: self.id(positional.value),
                },
                Argument::Named(named) => Arg::Arg {
                    name: Some(named.name.value.to_vec()),
                    value: self.id(named.value),
                },
            })
            .collect()
    }

    fn partial_argument_list(&mut self, list: &PartialArgumentList<'_>) -> Vec<Arg> {
        list.arguments
            .iter()
            .map(|argument| match argument {
                PartialArgument::Positional(positional) => Arg::Arg {
                    name: None,
                    value: self.id(positional.value),
                },
                PartialArgument::Named(named) => Arg::Arg {
                    name: Some(named.name.value.to_vec()),
                    value: self.id(named.value),
                },
                _ => Arg::Placeholder,
            })
            .collect()
    }

    /// The array's items that have a key.
    fn items<'n, 'a: 'n>(
        &mut self,
        elements: impl Iterator<Item = &'n ArrayElement<'a>>,
    ) -> Vec<(ExprId, ExprId)> {
        elements
            .filter_map(|element| match element {
                ArrayElement::KeyValue(item) => Some((self.id(item.key), self.id(item.value))),
                _ => None,
            })
            .collect()
    }

    /// A string: a `String_` when it has no interpolation.
    fn string<'n, 'a: 'n>(&mut self, parts: impl Iterator<Item = &'n StringPart<'a>>) -> Expr {
        let mut read = Vec::new();
        for part in parts {
            let expression = match part {
                StringPart::Literal(literal) => {
                    let Some(value) = literal.value else {
                        return Expr::Other;
                    };
                    read.push(Part::String(value.to_vec()));
                    continue;
                }
                StringPart::Expression(expression) => *expression,
                StringPart::BracedExpression(braced) => braced.expression,
            };
            // "${name}" is the variable $name
            let name = match expression {
                Expression::Variable(Variable::Indirect(variable)) => match variable.expression {
                    Expression::ConstantAccess(constant) => Some(identifier_text(&constant.name)),
                    Expression::Identifier(identifier) => Some(identifier_text(identifier)),
                    _ => None,
                },
                _ => None,
            };
            let id = match name {
                Some(name) => {
                    let variable = self.variable(name);
                    self.push(variable)
                }
                None => self.id(expression),
            };
            read.push(Part::Expr(id));
        }
        if read.iter().all(|part| matches!(part, Part::String(_))) {
            return Expr::String(
                read.into_iter()
                    .flat_map(|part| match part {
                        Part::String(value) => value,
                        Part::Expr(_) => Vec::new(),
                    })
                    .collect(),
            );
        }
        Expr::Interpolated(read)
    }

    /// The variable `$name`, with the values assigned to it until now.
    fn variable(&self, name: &[u8]) -> Expr {
        Expr::Variable {
            name: name.to_vec(),
            values: self.variables.assigned_values(name),
        }
    }

    fn access(&mut self, access: &Access<'_>) -> Expr {
        match access {
            Access::Property(property) => Expr::Property {
                object: self.id(property.object),
                name: selected(&property.property),
            },
            Access::NullSafeProperty(property) => Expr::Property {
                object: self.id(property.object),
                name: selected(&property.property),
            },
            Access::ClassConstant(constant) => Expr::ClassConstant {
                class: self.class_ref(constant.class),
                name: match &constant.constant {
                    ClassLikeConstantSelector::Identifier(name) => Some(name.value.to_vec()),
                    _ => None,
                },
                from: self.class(),
            },
            Access::StaticProperty(_) => Expr::Other,
        }
    }

    /// The copy of an expression whose children were left.
    fn copy(&mut self, expression: &Expression<'_>) -> Expr {
        match expression {
            Expression::Literal(Literal::String(string)) => string
                .value
                .map_or(Expr::Other, |value| Expr::String(value.to_vec())),
            Expression::CompositeString(CompositeString::Document(document)) => {
                self.string(document.parts.iter())
            }
            Expression::CompositeString(CompositeString::Interpolated(string)) => {
                self.string(string.parts.iter())
            }
            Expression::Binary(binary) => match binary.operator {
                BinaryOperator::StringConcat(_) => {
                    Expr::Concat(self.id(binary.lhs), self.id(binary.rhs))
                }
                BinaryOperator::NullCoalesce(_) => {
                    Expr::Branches(vec![self.id(binary.lhs), self.id(binary.rhs)])
                }
                _ => Expr::Other,
            },
            Expression::Conditional(ternary) => Expr::Branches(vec![
                self.id(ternary.then.unwrap_or(ternary.condition)),
                self.id(ternary.r#else),
            ]),
            Expression::Match(r#match) => Expr::Branches(
                r#match
                    .arms
                    .iter()
                    .map(|arm| match arm {
                        MatchArm::Expression(arm) => self.id(arm.expression),
                        MatchArm::Default(arm) => self.id(arm.expression),
                    })
                    .collect(),
            ),
            Expression::Assignment(assignment)
                if assignment.operator.is_assign() && !is_reference(assignment.rhs) =>
            {
                Expr::Assign(self.id(assignment.rhs))
            }
            Expression::Variable(Variable::Direct(variable)) => {
                self.variable(variable_name(variable.name))
            }
            Expression::Instantiation(new) => Expr::New(self.names.class_name(new.class)),
            Expression::Call(Call::Method(call)) => {
                let on = ClassRef::Expr(self.id(call.object));
                self.method_call(on, &call.method)
            }
            Expression::Call(Call::NullSafeMethod(call)) => {
                let on = ClassRef::Expr(self.id(call.object));
                self.method_call(on, &call.method)
            }
            Expression::Call(Call::StaticMethod(call)) => {
                let on = self.class_ref(call.class);
                self.method_call(on, &call.method)
            }
            Expression::PartialApplication(PartialApplication::Method(call)) => {
                let on = ClassRef::Expr(self.id(call.object));
                self.method_call(on, &call.method)
            }
            Expression::PartialApplication(PartialApplication::StaticMethod(call)) => {
                let on = self.class_ref(call.class);
                self.method_call(on, &call.method)
            }
            Expression::Access(access) => self.access(access),
            Expression::Array(array) => Expr::Array(self.items(array.elements.iter())),
            Expression::LegacyArray(array) => Expr::Array(self.items(array.elements.iter())),
            _ => Expr::Other,
        }
    }

    /// The type of a declaration.
    fn hint(&self, hint: Option<&Hint<'_>>) -> Type {
        let special = |name: &[u8]| Type::Name(Name(name.to_vec()));
        match hint {
            Some(Hint::Identifier(identifier)) => Type::Name(self.names.resolve(identifier)),
            Some(Hint::Self_(_)) => special(b"self"),
            Some(Hint::Static(_)) => special(b"static"),
            Some(Hint::Parent(_)) => special(b"parent"),
            Some(Hint::Nullable(nullable)) => self.hint(Some(nullable.hint)),
            Some(Hint::Parenthesized(parenthesized)) => self.hint(Some(parenthesized.hint)),
            Some(Hint::Union(union)) => Type::Union(vec![
                self.hint(Some(union.left)),
                self.hint(Some(union.right)),
            ]),
            _ => Type::Other,
        }
    }

    /// The parameters of a function-like, with their types.
    fn parameters(&self, list: Option<&FunctionLikeParameterList<'_>>) -> Vec<(Vec<u8>, Type)> {
        list.map_or_else(Vec::new, |list| {
            list.parameters
                .iter()
                .map(|parameter| {
                    (
                        variable_name(parameter.variable.name).to_vec(),
                        self.hint(parameter.hint.as_ref()),
                    )
                })
                .collect()
        })
    }

    fn enter_function(&mut self, list: Option<&FunctionLikeParameterList<'_>>) {
        let parameters = self.parameters(list);
        self.variables.enter_function(parameters);
        self.returns.push(Vec::new());
    }

    /// The expressions the function-like returns.
    fn leave_function(&mut self) -> Vec<ExprId> {
        self.variables.leave_function();
        self.returns.pop().unwrap_or_default()
    }

    fn enter_class(&mut self, name: &[u8]) -> &mut ClassLike {
        let class_like = ClassLike {
            name: Name(self.names.prefixed(name)),
            kind: ClassKind::Other,
            parent: None,
            interfaces: Vec::new(),
            traits: Vec::new(),
            excluded_methods: Vec::new(),
            method_aliases: Vec::new(),
            constants: Vec::new(),
            cases: Vec::new(),
            properties: Vec::new(),
            methods: Vec::new(),
        };
        self.classes.push(None);
        let last = self.classes.len() - 1;
        self.classes[last].insert(class_like)
    }

    fn leave_class(&mut self) {
        if let Some(Some(class_like)) = self.classes.pop() {
            self.file.class_likes.push(class_like);
        }
    }

    fn names<'n, 'a: 'n>(&self, names: impl Iterator<Item = &'n Identifier<'a>>) -> Vec<Name> {
        names.map(|name| self.names.resolve(name)).collect()
    }

    fn property(&mut self, name: &[u8], is_private: bool, hint: Option<&Hint<'_>>) {
        let r#type = self.hint(hint);
        if let Some(class_like) = self.class_like() {
            class_like.properties.push(ClassProperty {
                name: variable_name(name).to_vec(),
                is_private,
                r#type,
            });
        }
    }
}

/// `$node->name instanceof Node\Identifier`: the name.
fn selected(selector: &ClassLikeMemberSelector<'_>) -> Option<Vec<u8>> {
    match selector {
        ClassLikeMemberSelector::Identifier(identifier) => Some(identifier.value.to_vec()),
        _ => None,
    }
}

/// A variable's name without its `$`.
fn variable_name(name: &[u8]) -> &[u8] {
    name.strip_prefix(b"$").unwrap_or(name)
}

/// `&$expr` on the right of `=`: php-parser's `Expr\AssignRef`.
fn is_reference(expression: &Expression<'_>) -> bool {
    matches!(
        expression,
        Expression::UnaryPrefix(UnaryPrefix {
            operator: UnaryPrefixOperator::Reference(_),
            ..
        })
    )
}

/// The name of a variable, for `$name` alone.
fn direct_variable<'a>(expression: &Expression<'a>) -> Option<&'a [u8]> {
    match expression {
        Expression::Variable(Variable::Direct(variable)) => Some(variable_name(variable.name)),
        _ => None,
    }
}

fn is_private<'n, 'a: 'n>(mut modifiers: impl Iterator<Item = &'n Modifier<'a>>) -> bool {
    modifiers.any(Modifier::is_private)
}

/// `VariableResolver::isBranch()` of a binary operation.
fn is_branch(operator: &BinaryOperator<'_>) -> bool {
    matches!(
        operator,
        BinaryOperator::NullCoalesce(_)
            | BinaryOperator::And(_)
            | BinaryOperator::Or(_)
            | BinaryOperator::LowAnd(_)
            | BinaryOperator::LowOr(_)
    )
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

fn property_name<'a>(item: &PropertyItem<'a>) -> &'a [u8] {
    match item {
        PropertyItem::Abstract(item) => item.variable.name,
        PropertyItem::Concrete(item) => item.variable.name,
    }
}

struct Traverser;

/// The hooks of the nodes `VariableResolver::isBranch()` names.
macro_rules! branches {
    ($($node:ident: $enter:ident, $leave:ident;)*) => {
        $(
            fn $enter(&self, _: &'n $node<'a>, builder: &mut Builder) {
                builder.variables.enter_branch();
            }

            fn $leave(&self, _: &'n $node<'a>, builder: &mut Builder) {
                builder.variables.leave_branch();
            }
        )*
    };
}

impl<'n, 'a> Walker<'n, 'a, Builder> for Traverser {
    branches! {
        If: walk_in_if, walk_out_if;
        Switch: walk_in_switch, walk_out_switch;
        Try: walk_in_try, walk_out_try;
        For: walk_in_for, walk_out_for;
        Foreach: walk_in_foreach, walk_out_foreach;
        While: walk_in_while, walk_out_while;
        DoWhile: walk_in_do_while, walk_out_do_while;
        Conditional: walk_in_conditional, walk_out_conditional;
        Match: walk_in_match, walk_out_match;
    }

    fn walk_in_binary(&self, binary: &'n Binary<'a>, builder: &mut Builder) {
        if is_branch(&binary.operator) {
            builder.variables.enter_branch();
        }
    }

    fn walk_out_binary(&self, binary: &'n Binary<'a>, builder: &mut Builder) {
        if is_branch(&binary.operator) {
            builder.variables.leave_branch();
        }
    }

    fn walk_in_assignment(&self, assignment: &'n Assignment<'a>, builder: &mut Builder) {
        if matches!(assignment.operator, AssignmentOperator::Coalesce(_)) {
            builder.variables.enter_branch();
        }
    }

    fn walk_out_assignment(&self, assignment: &'n Assignment<'a>, builder: &mut Builder) {
        if matches!(assignment.operator, AssignmentOperator::Coalesce(_)) {
            builder.variables.leave_branch();
        }
        let Some(name) = direct_variable(assignment.lhs) else {
            return;
        };
        let value = builder.id(assignment.rhs);
        if assignment.operator.is_assign() {
            if !is_reference(assignment.rhs) {
                let start = assignment.rhs.span().start.offset;
                builder.variables.assign(name, value, start);
            }
            return;
        }
        let operator = if matches!(assignment.operator, AssignmentOperator::Concat(_)) {
            let variable = builder.id(assignment.lhs);
            CompoundAssign::Concat(builder.push(Expr::Concat(variable, value)))
        } else if matches!(assignment.operator, AssignmentOperator::Coalesce(_)) {
            CompoundAssign::Coalesce(value)
        } else {
            CompoundAssign::Other
        };
        builder.variables.compound_assign(name, operator);
    }

    fn walk_out_expression(&self, expression: &'n Expression<'a>, builder: &mut Builder) {
        let id = if let Expression::Parenthesized(parenthesized) = expression {
            builder.id(parenthesized.expression)
        } else {
            if let Some(name) = direct_variable(expression) {
                let offset = expression.span().start.offset;
                builder.variables.read(name, offset);
            }
            let copy = builder.copy(expression);
            builder.push(copy)
        };
        builder.ids.insert(address(expression), id);
    }

    fn walk_in_function(&self, function: &'n Function<'a>, builder: &mut Builder) {
        builder.enter_function(Some(&function.parameter_list));
    }

    fn walk_out_function(&self, _: &'n Function<'a>, builder: &mut Builder) {
        builder.leave_function();
    }

    fn walk_in_closure(&self, closure: &'n Closure<'a>, builder: &mut Builder) {
        let uses: Vec<&[u8]> = closure.use_clause.as_ref().map_or_else(Vec::new, |clause| {
            clause
                .variables
                .iter()
                .map(|r#use| variable_name(r#use.variable.name))
                .collect()
        });
        builder.variables.inherit(&uses);
        builder.enter_function(Some(&closure.parameter_list));
    }

    fn walk_out_closure(&self, _: &'n Closure<'a>, builder: &mut Builder) {
        builder.leave_function();
    }

    fn walk_out_closure_use_clause_variable(
        &self,
        r#use: &'n ClosureUseClauseVariable<'a>,
        builder: &mut Builder,
    ) {
        let variable = &r#use.variable;
        builder
            .variables
            .read(variable_name(variable.name), variable.span.start.offset);
    }

    fn walk_in_arrow_function(&self, function: &'n ArrowFunction<'a>, builder: &mut Builder) {
        builder.variables.inherit_all();
        builder.enter_function(Some(&function.parameter_list));
    }

    fn walk_out_arrow_function(&self, _: &'n ArrowFunction<'a>, builder: &mut Builder) {
        builder.leave_function();
    }

    fn walk_in_property_hook(&self, hook: &'n PropertyHook<'a>, builder: &mut Builder) {
        builder.enter_function(hook.parameter_list.as_ref());
    }

    fn walk_out_property_hook(&self, _: &'n PropertyHook<'a>, builder: &mut Builder) {
        builder.leave_function();
    }

    fn walk_in_method(&self, method: &'n Method<'a>, builder: &mut Builder) {
        builder.enter_function(Some(&method.parameter_list));
    }

    fn walk_out_method(&self, method: &'n Method<'a>, builder: &mut Builder) {
        let returned = builder.leave_function();
        let return_type = builder.hint(method.return_type_hint.as_ref().map(|hint| &hint.hint));
        if let Some(class_like) = builder.class_like() {
            class_like.methods.push(ClassMethod {
                name: method.name.value.to_vec(),
                return_type,
                returned,
            });
        }
    }

    fn walk_out_function_like_parameter(
        &self,
        parameter: &'n FunctionLikeParameter<'a>,
        builder: &mut Builder,
    ) {
        let variable = &parameter.variable;
        builder
            .variables
            .read(variable_name(variable.name), variable.span.start.offset);
        // a promoted property
        if !parameter.modifiers.is_empty() || parameter.hooks.is_some() {
            builder.property(
                variable.name,
                is_private(parameter.modifiers.iter()),
                parameter.hint.as_ref(),
            );
        }
    }

    fn walk_out_return(&self, r#return: &'n Return<'a>, builder: &mut Builder) {
        if let Some(value) = r#return.value {
            let value = builder.id(value);
            if let Some(returns) = builder.returns.last_mut() {
                returns.push(value);
            }
        }
    }

    fn walk_in_class(&self, class: &'n Class<'a>, builder: &mut Builder) {
        let parent = class
            .extends
            .as_ref()
            .and_then(|extends| extends.types.iter().next())
            .map(|name| builder.names.resolve(name));
        let interfaces = class
            .implements
            .as_ref()
            .map_or_else(Vec::new, |implements| {
                builder.names(implements.types.iter())
            });
        let class_like = builder.enter_class(class.name.value);
        class_like.kind = ClassKind::Class;
        class_like.parent = parent;
        class_like.interfaces = interfaces;
    }

    fn walk_out_class(&self, _: &'n Class<'a>, builder: &mut Builder) {
        builder.leave_class();
    }

    fn walk_in_interface(&self, interface: &'n Interface<'a>, builder: &mut Builder) {
        let interfaces = interface
            .extends
            .as_ref()
            .map_or_else(Vec::new, |extends| builder.names(extends.types.iter()));
        builder.enter_class(interface.name.value).interfaces = interfaces;
    }

    fn walk_out_interface(&self, _: &'n Interface<'a>, builder: &mut Builder) {
        builder.leave_class();
    }

    fn walk_in_trait(&self, r#trait: &'n Trait<'a>, builder: &mut Builder) {
        builder.enter_class(r#trait.name.value);
    }

    fn walk_out_trait(&self, _: &'n Trait<'a>, builder: &mut Builder) {
        builder.leave_class();
    }

    fn walk_in_enum(&self, r#enum: &'n Enum<'a>, builder: &mut Builder) {
        let interfaces = r#enum
            .implements
            .as_ref()
            .map_or_else(Vec::new, |implements| {
                builder.names(implements.types.iter())
            });
        let class_like = builder.enter_class(r#enum.name.value);
        if r#enum.backing_type_hint.is_some() {
            class_like.kind = ClassKind::BackedEnum;
        }
        class_like.interfaces = interfaces;
    }

    fn walk_out_enum(&self, _: &'n Enum<'a>, builder: &mut Builder) {
        builder.leave_class();
    }

    /// php-parser gives `new class($argument) {}` as a `New_` whose class is
    /// before its arguments, which are not inside the class.
    fn walk_anonymous_class(&self, class: &'n AnonymousClass<'a>, builder: &mut Builder) {
        for attribute_list in &class.attribute_lists {
            self.walk_attribute_list(attribute_list, builder);
        }
        builder.classes.push(None);
        for member in &class.members {
            self.walk_class_like_member(member, builder);
        }
        builder.classes.pop();
        if let Some(arguments) = &class.argument_list {
            self.walk_partial_argument_list(arguments, builder);
        }
    }

    fn walk_out_class_like_constant(
        &self,
        constant: &'n ClassLikeConstant<'a>,
        builder: &mut Builder,
    ) {
        let is_private = is_private(constant.modifiers.iter());
        for item in &constant.items {
            let value = builder.id(item.value);
            if let Some(class_like) = builder.class_like() {
                class_like.constants.push(Constant {
                    name: item.name.value.to_vec(),
                    is_private,
                    value,
                });
            }
        }
    }

    fn walk_out_enum_case(&self, case: &'n EnumCase<'a>, builder: &mut Builder) {
        let name = match &case.item {
            EnumCaseItem::Unit(item) => item.name.value,
            EnumCaseItem::Backed(item) => item.name.value,
        };
        if let Some(class_like) = builder.class_like() {
            class_like.cases.push(name.to_vec());
        }
    }

    fn walk_out_plain_property(&self, property: &'n PlainProperty<'a>, builder: &mut Builder) {
        for item in &property.items {
            builder.property(
                property_name(item),
                is_private(property.modifiers.iter()),
                property.hint.as_ref(),
            );
        }
    }

    fn walk_out_hooked_property(&self, property: &'n HookedProperty<'a>, builder: &mut Builder) {
        builder.property(
            property_name(&property.item),
            is_private(property.modifiers.iter()),
            property.hint.as_ref(),
        );
    }

    fn walk_in_trait_use(&self, r#use: &'n TraitUse<'a>, builder: &mut Builder) {
        let traits = builder.names(r#use.trait_names.iter());
        let mut excluded = Vec::new();
        let mut aliases = Vec::new();
        if let TraitUseSpecification::Concrete(specification) = &r#use.specification {
            for adaptation in &specification.adaptations {
                match adaptation {
                    TraitUseAdaptation::Precedence(precedence) => {
                        let method = precedence.method_reference.method_name.value;
                        for name in builder.names(precedence.trait_names.iter()) {
                            excluded.push((name, method.to_vec()));
                        }
                    }
                    TraitUseAdaptation::Alias(adaptation) => {
                        let Some(alias) = &adaptation.alias else {
                            continue;
                        };
                        let (r#trait, method) = match &adaptation.method_reference {
                            TraitUseMethodReference::Identifier(method) => (None, method.value),
                            TraitUseMethodReference::Absolute(reference) => (
                                Some(builder.names.resolve(&reference.trait_name)),
                                reference.method_name.value,
                            ),
                        };
                        aliases.push(MethodAlias {
                            r#trait,
                            method: method.to_vec(),
                            alias: alias.value.to_vec(),
                        });
                    }
                }
            }
        }
        if let Some(class_like) = builder.class_like() {
            class_like.traits.extend(traits);
            class_like.excluded_methods.extend(excluded);
            class_like.method_aliases.extend(aliases);
        }
    }

    fn walk_in_namespace(&self, namespace: &'n Namespace<'a>, builder: &mut Builder) {
        builder.names = NameContext {
            namespace: namespace.name.as_ref().map_or_else(Vec::new, |name| {
                let text = identifier_text(name);
                text.strip_prefix(b"\\").unwrap_or(text).to_vec()
            }),
            aliases: HashMap::new(),
        };
    }

    fn walk_out_namespace(&self, _: &'n Namespace<'a>, builder: &mut Builder) {
        builder.names = NameContext::default();
    }

    fn walk_in_use(&self, r#use: &'n Use<'a>, builder: &mut Builder) {
        let names = &mut builder.names;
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

    fn walk_out_method_call(&self, call: &'n MethodCall<'a>, builder: &mut Builder) {
        let name = selected(&call.method).map(Name);
        let node = Node {
            kind: Kind::MethodCall,
            name,
            args: builder.argument_list(&call.argument_list),
            line: builder.line(call.span().start.offset),
        };
        builder.file.nodes.push(node);
    }

    fn walk_in_null_safe_method_call(&self, _: &'n NullSafeMethodCall<'a>, builder: &mut Builder) {
        builder.variables.enter_branch();
    }

    fn walk_out_null_safe_method_call(
        &self,
        call: &'n NullSafeMethodCall<'a>,
        builder: &mut Builder,
    ) {
        builder.variables.leave_branch();
        let name = selected(&call.method).map(Name);
        let node = Node {
            kind: Kind::MethodCall,
            name,
            args: builder.argument_list(&call.argument_list),
            line: builder.line(call.span().start.offset),
        };
        builder.file.nodes.push(node);
    }

    fn walk_out_function_call(&self, call: &'n FunctionCall<'a>, builder: &mut Builder) {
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
            args: builder.argument_list(&call.argument_list),
            line: builder.line(call.span().start.offset),
        };
        builder.file.nodes.push(node);
    }

    fn walk_out_instantiation(&self, instantiation: &'n Instantiation<'a>, builder: &mut Builder) {
        let node = Node {
            kind: Kind::New,
            name: builder.names.class_name(instantiation.class),
            args: instantiation
                .argument_list
                .as_ref()
                .map_or_else(Vec::new, |list| builder.argument_list(list)),
            line: builder.line(instantiation.span().start.offset),
        };
        builder.file.nodes.push(node);
    }

    fn walk_out_attribute(&self, attribute: &'n Attribute<'a>, builder: &mut Builder) {
        let node = Node {
            kind: Kind::Attribute,
            name: Some(builder.names.resolve(&attribute.name)),
            args: attribute
                .argument_list
                .as_ref()
                .map_or_else(Vec::new, |list| builder.partial_argument_list(list)),
            line: builder.line(attribute.span().start.offset),
        };
        builder.file.nodes.push(node);
    }
}
