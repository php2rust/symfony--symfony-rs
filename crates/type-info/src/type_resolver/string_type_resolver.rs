//! Port of Symfony\Component\TypeInfo\TypeResolver\StringTypeResolver.php
//!
//! PHP keeps a static cache of `class_exists()` answers; here the class
//! table answers each time, which gives the same types.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info TypeResolver/StringTypeResolver.php

use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, Thrown};
use phpdoc_parser::ParserConfig;
use phpdoc_parser::ast::const_expr::{ConstExprNode, ConstFetchNode};
use phpdoc_parser::ast::types::{
    ArrayShapeItemKey, ArrayShapeKind, GenericTypeNode, ObjectShapeItemKey, TypeNode,
};
use phpdoc_parser::lexer::{Lexer, TokenKind};
use phpdoc_parser::parser::{ConstExprParser, ParserException, TokenIterator, TypeParser};

use super::TypeResolverInterface;
use crate::reflection::Subject;
use crate::ty::{ArrayShapeType, CollectionType, IsList, without_equal};
use crate::type_context::TypeContext;
use crate::{Exception, Identifier, ShapeItem, Type, TypeIdentifier, class_table};

/// The PHP class name of [`TypeContext`], for messages.
pub(crate) const TYPE_CONTEXT_CLASS: &str =
    "Symfony\\Component\\TypeInfo\\TypeContext\\TypeContext";

/// Why a node gave no type: PHP's `\DomainException`, which `resolve()`
/// wraps in an `UnsupportedException`, or any other exception, which
/// passes through.
#[derive(Debug)]
enum Failure {
    Domain(String),
    /// The type parser's `ParserException`, wrapped too.
    Parser(Exception),
    Exception(Exception),
}

impl From<Exception> for Failure {
    fn from(exception: Exception) -> Self {
        Self::Exception(exception)
    }
}

type Resolved<T = Type> = Result<T, Failure>;

/// `catch (InvalidArgumentException $e)`, thrown again as a
/// `\DomainException`.
fn as_domain(exception: Exception) -> Failure {
    match exception {
        Exception::InvalidArgument(message) => Failure::Domain(message),
        other => Failure::Exception(other),
    }
}

/// `ParserException` thrown by the type parser.
pub(crate) fn parser_exception(e: &ParserException) -> Exception {
    Exception::Thrown(Thrown::new(
        "PHPStan\\PhpDocParser\\Parser\\ParserException",
        e.get_message(),
        0,
    ))
}

/// Resolves a type from a type string (`array<int, string>`, `?Foo`).
#[derive(Debug)]
pub struct StringTypeResolver {
    lexer: Lexer,
    parser: TypeParser,
    extra_type_aliases: Vec<(String, String)>,
    resolving_extra_type_aliases: Mutex<HashSet<String>>,
}

impl Default for StringTypeResolver {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl StringTypeResolver {
    /// `new StringTypeResolver(null, null, $extraTypeAliases)`: alias
    /// name to type string.
    pub fn new(extra_type_aliases: Vec<(String, String)>) -> Self {
        let config = ParserConfig::default();
        Self {
            lexer: Lexer::new(config),
            parser: TypeParser::new(config, ConstExprParser::new(config)),
            extra_type_aliases,
            resolving_extra_type_aliases: Mutex::new(HashSet::new()),
        }
    }

    /// `resolve($subject, $typeContext)` for a string.
    pub fn resolve_string(
        &self,
        subject: &str,
        type_context: Option<&TypeContext>,
    ) -> Result<Type, Exception> {
        let resolved = self
            .parse(subject)
            .and_then(|node| self.get_type_from_node(&node, type_context));
        let previous = match resolved {
            Ok(ty) => return Ok(ty),
            Err(Failure::Exception(e)) => return Err(e),
            Err(Failure::Domain(message)) => {
                Exception::Thrown(Thrown::new("DomainException", message, 0))
            }
            Err(Failure::Parser(e)) => e,
        };
        Err(Exception::unsupported(
            format!("Cannot resolve \"{subject}\"."),
            "string",
            Some(previous),
        ))
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one branch per node class, as upstream"
    )]
    fn get_type_from_node(&self, node: &TypeNode, type_context: Option<&TypeContext>) -> Resolved {
        match node {
            TypeNode::Callable(_) => Ok(Type::callable()),
            TypeNode::Array(array) => Ok(Type::array(
                Some(self.get_type_from_node(&array.r#type, type_context)?),
                None,
                IsList::No,
            )?),
            TypeNode::ArrayShape(shape_node) => {
                let mut shape: Vec<(Key, ShapeItem)> = Vec::new();
                for item in &shape_node.items {
                    let shape_item = ShapeItem::new(
                        self.get_type_from_node(&item.value_type, type_context)?,
                        item.optional,
                    );
                    let key = match &item.key_name {
                        None => Key::Int(next_index(&shape)),
                        Some(ArrayShapeItemKey::String(key)) => Key::from(key.value.clone()),
                        Some(key) => Key::from(key.to_string()),
                    };
                    set_entry(&mut shape, key, shape_item);
                }
                let unsealed = shape_node.unsealed_type.as_ref();
                if matches!(
                    shape_node.kind,
                    ArrayShapeKind::List | ArrayShapeKind::NonEmptyList
                ) {
                    let extra_value_type = match unsealed {
                        _ if shape_node.sealed => None,
                        Some(u) => Some(self.get_type_from_node(&u.value_type, type_context)?),
                        None => Some(Type::mixed()),
                    };
                    return ArrayShapeType::with_list(
                        shape,
                        extra_value_type.is_some().then(Type::int),
                        extra_value_type,
                        IsList::Yes,
                    )
                    .map(Type::ArrayShape)
                    .map_err(as_domain);
                }
                let extra_key_type = unsealed
                    .and_then(|u| u.key_type.as_deref())
                    .map(|t| self.get_type_from_node(t, type_context))
                    .transpose()?;
                let extra_value_type = unsealed
                    .map(|u| self.get_type_from_node(&u.value_type, type_context))
                    .transpose()?;
                Ok(Type::array_shape(
                    shape,
                    shape_node.sealed,
                    extra_key_type,
                    extra_value_type,
                )?)
            }
            TypeNode::ObjectShape(shape_node) => {
                let mut shape: Vec<(Key, ShapeItem)> = Vec::new();
                for item in &shape_node.items {
                    let key = match &item.key_name {
                        ObjectShapeItemKey::String(key) => Key::from(key.value.clone()),
                        ObjectShapeItemKey::Identifier(key) => Key::from(key.to_string()),
                    };
                    let shape_item = ShapeItem::new(
                        self.get_type_from_node(&item.value_type, type_context)?,
                        item.optional,
                    );
                    set_entry(&mut shape, key, shape_item);
                }
                Ok(if shape.is_empty() {
                    Type::object()
                } else {
                    Type::object_shape(shape)
                })
            }
            TypeNode::This(_) => {
                let type_context = type_context.ok_or_else(|| {
                    Exception::InvalidArgument(format!(
                        "A \"{TYPE_CONTEXT_CLASS}\" must be provided to resolve \"$this\"."
                    ))
                })?;
                Ok(Type::object_of(type_context.get_called_class()))
            }
            TypeNode::Const(const_node) => match &const_node.const_expr {
                ConstExprNode::ConstFetch(fetch) => self.resolve_const_fetch(fetch, type_context),
                ConstExprNode::Array(_) => Ok(Type::array(None, None, IsList::No)?),
                ConstExprNode::False(_) => Ok(Type::false_type()),
                ConstExprNode::Float(_) => Ok(Type::float()),
                ConstExprNode::Integer(_) => Ok(Type::int()),
                ConstExprNode::Null(_) => Ok(Type::null()),
                ConstExprNode::String(_) | ConstExprNode::DoctrineString(_) => Ok(Type::string()),
                ConstExprNode::True(_) => Ok(Type::true_type()),
            },
            TypeNode::Identifier(identifier) => {
                let ty = match resolve_builtin_identifier(&identifier.name, type_context)? {
                    Some(ty) => ty,
                    None => self.resolve_custom_identifier(&identifier.name, type_context)?,
                };
                if type_is_collection_object(&ty) {
                    return Ok(Type::collection(ty, None, None, IsList::No)?);
                }
                Ok(ty)
            }
            TypeNode::Nullable(nullable) => {
                Type::nullable(self.get_type_from_node(&nullable.r#type, type_context)?)
                    .map_err(as_domain)
            }
            TypeNode::Generic(generic) => self.resolve_generic(generic, type_context),
            // The condition is not evaluated here, so either branch can be
            // returned.
            TypeNode::ConditionalForParameter(node) => {
                self.resolve_union([&*node.r#if, &*node.r#else], type_context)
            }
            TypeNode::Conditional(node) => {
                self.resolve_union([&*node.r#if, &*node.r#else], type_context)
            }
            TypeNode::Union(union) => self.resolve_union(union.types.iter(), type_context),
            TypeNode::Intersection(intersection) => {
                let types = intersection
                    .types
                    .iter()
                    .map(|t| self.get_type_from_node(t, type_context))
                    .collect::<Resolved<Vec<_>>>()?;
                let mut types = without_equal(types);
                if types.len() == 1 {
                    return Ok(types.remove(0));
                }
                let shapes: Vec<&ArrayShapeType> = types
                    .iter()
                    .filter_map(|t| match t {
                        Type::ArrayShape(shape) => Some(shape),
                        _ => None,
                    })
                    .collect();
                if shapes.len() == types.len() {
                    return merge_array_shapes(&shapes);
                }
                Type::intersection(types).map_err(as_domain)
            }
            other => Err(Failure::Domain(format!(
                "Unhandled \"PHPStan\\PhpDocParser\\Ast\\Type\\{}\" node.",
                other.class_name()
            ))),
        }
    }

    /// A `UnionTypeNode` of `nodes`.
    fn resolve_union<'n>(
        &self,
        nodes: impl IntoIterator<Item = &'n TypeNode>,
        type_context: Option<&TypeContext>,
    ) -> Resolved {
        let mut types: Vec<Type> = Vec::new();
        for node in nodes {
            let ty = self.get_type_from_node(node, type_context)?;
            if builtin_identifier(&ty) == Some(TypeIdentifier::Mixed) {
                return Ok(Type::mixed());
            }
            // "int|positive-int" and "'a'|'b'" mean "int" and "string"
            match ty.as_union() {
                Some(union) => types.extend_from_slice(union.get_types()),
                None => types.push(ty),
            }
        }
        let mut types = without_equal(types);

        // "true|false" and "bool|true" mean "bool", "object|Foo" means "object"
        let has = |types: &[Type], identifier| {
            types
                .iter()
                .any(|t| builtin_identifier(t) == Some(identifier))
        };
        if has(&types, TypeIdentifier::Bool)
            || (has(&types, TypeIdentifier::True) && has(&types, TypeIdentifier::False))
        {
            types.retain(|t| builtin_identifier(t).is_none_or(|i| !i.is_bool()));
            types.insert(0, Type::bool());
        }
        if has(&types, TypeIdentifier::Object) {
            types.retain(|t| !t.is_object_type());
        }

        if types.len() == 1 {
            return Ok(types.remove(0));
        }
        Type::union(types).map_err(as_domain)
    }

    /// A `ConstTypeNode` of a `ConstFetchNode`: `Foo::BAR`, `self::BAR_*`.
    fn resolve_const_fetch(
        &self,
        fetch: &ConstFetchNode,
        type_context: Option<&TypeContext>,
    ) -> Resolved {
        let class_keyword = fetch.class_name.to_ascii_lowercase();
        let keyword = matches!(class_keyword.as_str(), "self" | "static" | "parent");
        let class_name = match type_context {
            None if keyword => {
                return Err(Exception::InvalidArgument(format!(
                    "A \"{TYPE_CONTEXT_CLASS}\" must be provided to resolve \"{class_keyword}\"."
                ))
                .into());
            }
            Some(context) => match class_keyword.as_str() {
                "self" => Some(context.get_declaring_class().to_owned()),
                "static" => Some(context.get_called_class().to_owned()),
                "parent" => Some(context.get_parent_class()?),
                _ => None,
            },
            None => None,
        };
        let class_name = match class_name {
            Some(name) => name,
            None => match self.resolve_custom_identifier(&fetch.class_name, type_context)? {
                Type::Object(object) => object.get_class_name().to_owned(),
                Type::Enum(object) => object.get_class_name().to_owned(),
                Type::BackedEnum(object) => object.get_class_name().to_owned(),
                _ => return Ok(Type::mixed()),
            },
        };
        if !class_table::class_exists(&class_name) && !class_table::interface_exists(&class_name) {
            return Ok(Type::mixed());
        }
        let mut types = Vec::new();
        if let Some(entry) = class_table::get(&class_name) {
            for (name, value) in &entry.source.constants {
                if wildcard_match(&fetch.name, name) {
                    types.push(Type::from_value(value)?);
                }
            }
        }
        if types.is_empty() {
            return Err(Failure::Domain(format!(
                "No \"{}\" constant found in \"{class_name}\".",
                fetch.name
            )));
        }
        Ok(CollectionType::merge_collection_value_types(&types)?)
    }

    #[expect(clippy::too_many_lines, reason = "upstream's generic node branch")]
    fn resolve_generic(
        &self,
        node: &GenericTypeNode,
        type_context: Option<&TypeContext>,
    ) -> Resolved {
        let mut ty = None;
        let mut keyword = match node.r#type.as_ref() {
            TypeNode::Identifier(identifier) => Some(identifier.name.clone()),
            _ => None,
        };
        if let Some(name) = keyword.clone() {
            let lowercase = name.to_ascii_lowercase();
            if lowercase != name && matches!(lowercase.as_str(), "value-of" | "key-of") {
                match self.get_type_from_node(&node.r#type, type_context) {
                    Ok(resolved) => ty = Some(resolved),
                    Err(Failure::Domain(_)) => keyword = Some(lowercase),
                    Err(e) => return Err(e),
                }
            }
        }

        let first_generic = || {
            node.generic_types
                .first()
                .map_or_else(String::new, ToString::to_string)
        };
        if keyword.as_deref() == Some("value-of") {
            let Some(first) = node.generic_types.first() else {
                return Err(Failure::Domain(format!(
                    "\"{}\" is not a valid type for \"value-of\".",
                    first_generic()
                )));
            };
            return match self.get_type_from_node(first, type_context)? {
                Type::BackedEnum(backed) => Ok(Type::Builtin(backed.get_backing_type())),
                Type::Collection(collection) => Ok(collection.get_collection_value_type()),
                _ => Err(Failure::Domain(format!(
                    "\"{first}\" is not a valid type for \"value-of\"."
                ))),
            };
        }
        if keyword.as_deref() == Some("key-of") {
            let Some(first) = node.generic_types.first() else {
                return Err(Failure::Domain(format!(
                    "\"{}\" is not a valid type for \"key-of\".",
                    first_generic()
                )));
            };
            return match self.get_type_from_node(first, type_context)? {
                Type::Collection(collection) => Ok(collection.get_collection_key_type()),
                _ => Err(Failure::Domain(format!(
                    "\"{first}\" is not a valid type for \"key-of\"."
                ))),
            };
        }

        let ty = match ty {
            Some(ty) => ty,
            None => self.get_type_from_node(&node.r#type, type_context)?,
        };

        // handle integer and float ranges as simple integers and floats
        if ty.is_identified_by(&[
            Identifier::Type(TypeIdentifier::Int),
            Identifier::Type(TypeIdentifier::Float),
        ]) {
            return Ok(ty);
        }

        let variable_types = node
            .generic_types
            .iter()
            .map(|t| self.get_type_from_node(t, type_context))
            .collect::<Resolved<Vec<_>>>()?;

        let ty = if let Type::Collection(collection) = &ty {
            let as_list = collection.is_list();
            let key_type = collection.get_collection_key_type();
            let mut wrapped = collection.get_wrapped_type().clone();
            if let Type::Generic(generic) = &wrapped {
                wrapped = generic.get_wrapped_type().clone();
            }
            match variable_types.as_slice() {
                [value] => {
                    return Ok(Type::Collection(CollectionType::new(
                        Type::generic(wrapped, vec![key_type, value.clone()])?,
                        IsList::from(as_list),
                    )?));
                }
                [key, value] => {
                    if as_list {
                        return Err(Failure::Domain(format!(
                            "\"{}\" type cannot have a key type defined.",
                            node.r#type
                        )));
                    }
                    return Ok(Type::collection(
                        wrapped,
                        Some(value.clone()),
                        Some(key.clone()),
                        IsList::from(as_list),
                    )?);
                }
                _ => wrapped,
            }
        } else {
            ty
        };

        if type_is_collection_object(&ty) {
            let is_generator = ty.is_identified_by(&[Identifier::Name("Generator")]);
            let variable_types = match variable_types.as_slice() {
                // the types after the key and the value are the ones that
                // are sent and returned
                [key, value, _, ..] if is_generator => &[key.clone(), value.clone()],
                other => other,
            };
            return Ok(match variable_types {
                [value] => Type::collection(ty, Some(value.clone()), None, IsList::No)?,
                [key, value] => {
                    Type::collection(ty, Some(value.clone()), Some(key.clone()), IsList::No)?
                }
                _ => Type::collection(ty, None, None, IsList::No)?,
            });
        }

        if let Type::Builtin(builtin) = &ty
            && !matches!(
                builtin.get_type_identifier(),
                TypeIdentifier::Array | TypeIdentifier::Iterable
            )
        {
            return Ok(ty);
        }

        Ok(Type::generic(ty, variable_types)?)
    }

    fn resolve_custom_identifier(
        &self,
        identifier: &str,
        type_context: Option<&TypeContext>,
    ) -> Resolved {
        let class_name = type_context.map_or_else(
            || identifier.trim_start_matches('\\').to_owned(),
            |c| c.normalize(identifier),
        );

        if class_table::get(&class_name).is_some() {
            if class_table::is_subclass_of(&class_name, "UnitEnum")
                && !class_table::interface_exists(&class_name)
            {
                return Ok(Type::enum_of(&class_name, None)?);
            }
            return Ok(Type::object_of(&class_name));
        }

        if let Some(ty) = type_context.and_then(|c| c.inherited_template_type(identifier)) {
            return Ok(ty.clone());
        }

        if let Some(bound) = type_context.and_then(|c| c.template(identifier)) {
            return Ok(Type::template(identifier, Some(bound.clone())));
        }

        if let Some(alias) = type_context.and_then(|c| c.type_alias(identifier)) {
            return Ok(alias.clone());
        }

        if let Some((_, alias)) = self
            .extra_type_aliases
            .iter()
            .find(|(n, _)| n == identifier)
        {
            let mut resolving = self
                .resolving_extra_type_aliases
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if !resolving.insert(identifier.to_owned()) {
                return Err(Exception::Logic(format!(
                    "Cannot resolve \"{identifier}\" type alias as it is recursive."
                ))
                .into());
            }
            drop(resolving);
            let resolved = self.resolve_string(alias, None);
            self.resolving_extra_type_aliases
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(identifier);
            return Ok(resolved?);
        }

        let keyword = identifier.to_ascii_lowercase();
        if keyword != identifier
            && let Some(ty) = resolve_builtin_identifier(&keyword, type_context)?
        {
            return Ok(ty);
        }

        Err(Failure::Domain(format!(
            "Unhandled \"{identifier}\" identifier."
        )))
    }

    fn parse(&self, subject: &str) -> Resolved<TypeNode> {
        let lexer_tokens = self.lexer.tokenize(subject);
        let mut tokens = TokenIterator::new(lexer_tokens.clone(), 0);
        let node = self
            .parser
            .parse(&mut tokens)
            .map_err(|e| Failure::Parser(parser_exception(&e)))?;

        while tokens.try_consume_token_type(TokenKind::PhpdocEol) {}

        let mut i = tokens.current_token_index();
        if lexer_tokens.get(i).map(|t| t.kind) == Some(TokenKind::OpenCurlyBracket) {
            let value = loop {
                let Some(previous) = i.checked_sub(1) else {
                    break "";
                };
                i = previous;
                let token = &lexer_tokens[i];
                if !matches!(token.kind, TokenKind::HorizontalWs | TokenKind::PhpdocEol) {
                    break token.value.as_str();
                }
            };
            let keyword = value.to_ascii_lowercase();
            if keyword != value
                && matches!(
                    keyword.as_str(),
                    "array" | "list" | "non-empty-array" | "non-empty-list"
                )
            {
                return Err(Failure::Domain(format!(
                    "Use \"{keyword}{{...}}\" instead of \"{value}{{...}}\" for shape types."
                )));
            }
        }

        Ok(node)
    }
}

impl TypeResolverInterface for StringTypeResolver {
    fn resolve(
        &self,
        subject: &Subject<'_>,
        type_context: Option<&TypeContext>,
    ) -> Result<Type, Exception> {
        let string = match subject {
            Subject::String(s) => (*s).to_owned(),
            Subject::Value(value @ php2rs_compatibility_tools::value::Value::Object(_)) => {
                match value.to_php_string_or_stringable() {
                    Some(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
                    None => return Err(not_a_string(subject)),
                }
            }
            Subject::Value(php2rs_compatibility_tools::value::Value::String(s)) => {
                String::from_utf8_lossy(s.as_bytes()).into_owned()
            }
            _ => return Err(not_a_string(subject)),
        };
        self.resolve_string(&string, type_context)
    }
}

fn not_a_string(subject: &Subject<'_>) -> Exception {
    Exception::unsupported(
        format!(
            "Expected subject to be a \"string\", \"{}\" given.",
            subject.debug_type()
        ),
        subject.debug_type(),
        None,
    )
}

fn builtin_identifier(ty: &Type) -> Option<TypeIdentifier> {
    match ty {
        Type::Builtin(builtin) => Some(builtin.get_type_identifier()),
        _ => None,
    }
}

/// `mergeArrayShapes()`: the shape with the entries of all the `shapes`.
fn merge_array_shapes(shapes: &[&ArrayShapeType]) -> Resolved {
    let Some(first) = shapes.first() else {
        return Err(Failure::Domain("No array shape to merge.".to_owned()));
    };
    let text = |ty: Option<&Type>| ty.map(ToString::to_string);
    let extra = |shape: &ArrayShapeType| {
        (
            text(shape.get_extra_key_type()),
            text(shape.get_extra_value_type()),
        )
    };
    let mut merged: Vec<(Key, ShapeItem)> = Vec::new();
    let mut is_list = false;
    for shape in shapes {
        if extra(first) != extra(shape) {
            return Err(Failure::Domain(format!(
                "Cannot merge \"{first}\" and \"{shape}\"."
            )));
        }
        is_list = is_list || shape.as_collection().is_list();
        for (key, item) in shape.get_shape() {
            let mut item = item.clone();
            if let Some((_, existing)) = merged.iter().find(|(k, _)| k == key) {
                if existing.ty.to_string() != item.ty.to_string() {
                    let key = String::from_utf8_lossy(&key.bytes()).into_owned();
                    return Err(Failure::Domain(format!(
                        "Cannot merge array shapes that declare the \"{key}\" key with different types."
                    )));
                }
                item.optional = item.optional && existing.optional;
            }
            set_entry(&mut merged, key.clone(), item);
        }
    }
    Ok(ArrayShapeType::with_list(
        merged,
        first.get_extra_key_type().cloned(),
        first.get_extra_value_type().cloned(),
        is_list.into(),
    )
    .map(Type::ArrayShape)?)
}

/// `$typeIsCollectionObject`: an `ObjectType` of a `\Traversable` or an
/// `\ArrayAccess`.
fn type_is_collection_object(ty: &Type) -> bool {
    matches!(ty, Type::Object(_) | Type::Enum(_) | Type::BackedEnum(_))
        && (ty.is_identified_by(&[Identifier::Name("Traversable")])
            || ty.is_identified_by(&[Identifier::Name("ArrayAccess")]))
}

/// `resolveBuiltinIdentifier()`: `None` for a name that is not a
/// builtin type.
fn resolve_builtin_identifier(
    identifier: &str,
    type_context: Option<&TypeContext>,
) -> Result<Option<Type>, Exception> {
    let missing_context = |keyword: &str| {
        Exception::InvalidArgument(format!(
            "A \"{TYPE_CONTEXT_CLASS}\" must be provided to resolve \"{keyword}\"."
        ))
    };
    Ok(Some(match identifier {
        "bool" | "boolean" => Type::bool(),
        "true" => Type::true_type(),
        "false" => Type::false_type(),
        "int" | "integer" | "positive-int" | "negative-int" | "non-positive-int"
        | "non-negative-int" | "non-zero-int" => Type::int(),
        "float" | "double" | "positive-float" | "negative-float" | "non-positive-float"
        | "non-negative-float" | "finite-float" => Type::float(),
        "string"
        | "class-string"
        | "trait-string"
        | "interface-string"
        | "enum-string"
        | "callable-string"
        | "numeric-string"
        | "decimal-int-string"
        | "non-decimal-int-string"
        | "lowercase-string"
        | "non-empty-lowercase-string"
        | "uppercase-string"
        | "non-empty-uppercase-string"
        | "non-empty-string"
        | "non-falsy-string"
        | "truthy-string"
        | "literal-string"
        | "non-empty-literal-string"
        | "html-escaped-string" => Type::string(),
        "resource" => Type::resource(),
        "object" => Type::object(),
        "callable" => Type::callable(),
        "array" | "non-empty-array" => Type::array(None, None, IsList::No)?,
        "list" | "non-empty-list" => Type::list(None)?,
        "iterable" => Type::iterable(None, None)?,
        "mixed" => Type::mixed(),
        "null" => Type::null(),
        "array-key" => Type::array_key(),
        "scalar" => Type::union(vec![
            Type::int(),
            Type::float(),
            Type::string(),
            Type::bool(),
        ])?,
        "number" => Type::union(vec![Type::int(), Type::float()])?,
        "numeric" => Type::union(vec![Type::int(), Type::float(), Type::string()])?,
        "self" => Type::object_of(
            type_context
                .ok_or_else(|| missing_context("self"))?
                .get_declaring_class(),
        ),
        "static" => Type::object_of(
            type_context
                .ok_or_else(|| missing_context("static"))?
                .get_called_class(),
        ),
        "parent" => Type::object_of(
            &type_context
                .ok_or_else(|| missing_context("parent"))?
                .get_parent_class()?,
        ),
        "void" => Type::void(),
        "never" | "never-return" | "never-returns" | "no-return" => Type::never(),
        _ => return Ok(None),
    }))
}

/// The key `$shape[] = ...` takes: one more than the greatest integer
/// key, or 0.
fn next_index(shape: &[(Key, ShapeItem)]) -> i64 {
    shape
        .iter()
        .filter_map(|(k, _)| k.as_int())
        .max()
        .map_or(0, |max| max.saturating_add(1))
}

/// `$shape[$key] = $item`: replaces an entry in place, else appends.
fn set_entry(shape: &mut Vec<(Key, ShapeItem)>, key: Key, item: ShapeItem) {
    match shape.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 = item,
        None => shape.push((key, item)),
    }
}

/// `preg_match('/^'.str_replace('\*', '.*', preg_quote($pattern, '/')).'$/', $name)`.
fn wildcard_match(pattern: &str, name: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    let (Some(first), Some(last)) = (parts.first(), parts.last()) else {
        return false;
    };
    if parts.len() == 1 {
        return pattern == name;
    }
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    let middle = &parts[1..parts.len() - 1];
    for part in middle {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    rest.len() >= last.len() && rest.ends_with(last)
}
