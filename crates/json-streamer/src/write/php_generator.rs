//! Port of symfony/json-streamer Write/PhpGenerator.php: the PHP code of a
//! stream writer, from its data model.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Write/PhpGenerator.php

use std::collections::HashSet;

use php2rs_compatibility_tools::value::json::{
    JSON_PRESERVE_ZERO_FRACTION, JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE,
};
use php2rs_compatibility_tools::value::{Key, Value};
use symfony_type_info::{Identifier, Type, TypeIdentifier};

use crate::data_model::write::Node;
use crate::php::var_export_string;
use crate::transformers::{Transformers, ValueObjectTransformerIds};
use crate::{Error, Result};

const JSON_ENCODE_FLAGS: i64 =
    JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE;
const THROWING_JSON_ENCODE_FLAGS_EXPRESSION: &str = "\\JSON_THROW_ON_ERROR | \\JSON_PRESERVE_ZERO_FRACTION | \\JSON_UNESCAPED_SLASHES | \\JSON_UNESCAPED_UNICODE";
/// `PhpGenerator::MAX_DEPTH`.
pub const MAX_DEPTH: usize = 512;
/// `PhpGenerator::BUFFER_SIZE`.
pub(crate) const BUFFER_SIZE: usize = 8192;

const NOT_ENCODABLE: &str =
    "Symfony\\Component\\JsonStreamer\\Exception\\NotEncodableValueException";
const UNEXPECTED_VALUE: &str =
    "Symfony\\Component\\JsonStreamer\\Exception\\UnexpectedValueException";

/// The generator's `$context`.
#[derive(Debug, Clone, Default)]
struct Context {
    depth: usize,
    indentation_level: usize,
    mocks: Vec<String>,
    generated_generators: HashSet<String>,
    generating_generator: bool,
}

/// `PhpGenerator`.
pub struct PhpGenerator<'a> {
    transformers: &'a dyn Transformers,
    ids: &'a ValueObjectTransformerIds,
    pending_string: String,
    pending_expressions: Vec<String>,
    /// Whether the code generated so far defines `$buffer`.
    is_buffer_defined: bool,
}

/// `$this->line($line, $context)`.
fn line(line: &str, context: &Context) -> String {
    format!("{}{line}\n", "    ".repeat(context.indentation_level))
}

impl Context {
    /// `depthExpression()`: object generators receive the depth at which
    /// they are called, the context depth being relative to it.
    fn depth_expression(&self) -> String {
        match (self.generating_generator, self.depth) {
            (false, depth) => depth.to_string(),
            (true, 0) => "$depth".to_owned(),
            (true, depth) => format!("$depth + {depth}"),
        }
    }
}

/// `generateMaxDepthCheck($condition, $context)`.
fn max_depth_check(condition: &str, context: &Context) -> String {
    let mut php = line(&format!("if ({condition}) {{"), context);
    php.push_str(&line(
        &format!("    throw new \\{NOT_ENCODABLE}('Maximum stack depth exceeded');"),
        context,
    ));
    php.push_str(&line("}", context));
    php
}

/// `generateRuntimeDepthCheck($context)`.
fn runtime_depth_check(context: &Context) -> String {
    if !context.generating_generator {
        return String::new();
    }
    max_depth_check(
        &format!("{} >= {MAX_DEPTH}", context.depth_expression()),
        context,
    )
}

/// `addcslashes($string, "\\\"\n\r\t\v\e\f" (and "$"))`.
pub(crate) fn addcslashes(string: &str, escape_dollar: bool) -> String {
    let mut out = String::with_capacity(string.len());
    for c in string.chars() {
        match c {
            '\\' | '"' => {
                out.push('\\');
                out.push(c);
            }
            '$' if escape_dollar => out.push_str("\\$"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x0B' => out.push_str("\\v"),
            '\x0C' => out.push_str("\\f"),
            '\x1B' => out.push_str("\\033"),
            _ => out.push(c),
        }
    }
    out
}

/// `json_encode((string) $name, JSON_ENCODE_FLAGS)` without its quotes.
pub(crate) fn encoded_name(name: &Key) -> Result<String> {
    let value = match name {
        Key::Int(i) => Value::from(i.to_string().as_str()),
        Key::Str(s) => Value::String(s.clone()),
    };
    let encoded = php2rs_compatibility_tools::value::json::encode(&value, JSON_ENCODE_FLAGS, 512)
        .ok()
        .and_then(|e| e.json)
        .ok_or_else(|| {
            let name = match name {
                Key::Int(i) => i.to_string(),
                Key::Str(s) => s.to_string_lossy().into_owned(),
            };
            Error::runtime(format!("Cannot encode \"{name}\""))
        })?;
    Ok(encoded[1..encoded.len() - 1].to_owned())
}

fn is_nullable(ty: &Type) -> bool {
    matches!(ty, Type::Nullable(_))
}

pub(crate) fn identified_by(ty: &Type, identifiers: &[TypeIdentifier]) -> bool {
    let identifiers: Vec<Identifier<'_>> = identifiers.iter().map(|i| (*i).into()).collect();
    ty.is_identified_by(&identifiers)
}

/// The key type of a collection node is an `int` builtin type.
pub(crate) fn collection_key_is(node: &Node, identifier: TypeIdentifier) -> bool {
    match node {
        Node::Collection { ty, .. } => {
            let key_type = match ty {
                Type::Collection(collection) => collection.get_collection_key_type(),
                Type::ArrayShape(shape) => shape.as_collection().get_collection_key_type(),
                _ => return false,
            };
            matches!(key_type, Type::Builtin(b) if b.get_type_identifier() == identifier)
        }
        _ => false,
    }
}

/// `isList($node)`: the keys are ints.
pub(crate) fn is_list(node: &Node) -> bool {
    collection_key_is(node, TypeIdentifier::Int)
}

/// `$node->getType()->isList()` of a collection node.
pub(crate) fn is_list_type(ty: &Type) -> bool {
    match ty {
        Type::Collection(collection) => collection.is_list(),
        Type::ArrayShape(shape) => shape.as_collection().is_list(),
        _ => false,
    }
}

/// `shouldCastToObject($node)`: a dict that `\JSON_FORCE_OBJECT` cannot
/// be used for, so that it is cast to an object when it is a list.
pub(crate) fn should_cast_to_object(node: &Node) -> bool {
    is_dict(node) && !can_be_encoded_as_object(node)
}

/// `isIntKeyedArray($node)`.
pub(crate) fn is_int_keyed_array(node: &Node) -> bool {
    matches!(node, Node::Collection { ty, .. } if identified_by(ty, &[TypeIdentifier::Array]))
        && is_list(node)
}

/// `isUnionOfCollections($node)`.
pub(crate) fn is_union_of_collections(nodes: &[Node]) -> bool {
    nodes
        .iter()
        .filter(|n| matches!(n, Node::Collection { .. }))
        .count()
        > 1
}

/// The nodes of a union in the order they are checked, each with what the
/// union gives to it: int-keyed arrays are told apart from the other
/// collections by being lists, so they are checked first.
pub(crate) fn checked_nodes(nodes: &[Node]) -> Vec<(&Node, InUnion)> {
    let in_union = if is_union_of_collections(nodes) {
        InUnion::OfCollections
    } else {
        InUnion::No
    };
    let check_lists = in_union == InUnion::OfCollections
        && nodes
            .iter()
            .any(|n| matches!(n, Node::Collection { .. }) && !is_list(n));
    let mut nodes: Vec<_> = nodes
        .iter()
        .map(|n| {
            if check_lists && is_int_keyed_array(n) {
                (n, InUnion::CheckedList)
            } else {
                (n, in_union)
            }
        })
        .collect();
    nodes.sort_by_key(|(_, in_union)| *in_union != InUnion::CheckedList);
    nodes
}

/// `isPlainScalar($node)`.
pub(crate) fn is_plain_scalar(node: &Node) -> bool {
    match node {
        Node::Composite { nodes, .. } => nodes.iter().all(is_plain_scalar),
        Node::Scalar { ty, .. } => identified_by(ty, &SCALARS),
        _ => false,
    }
}

/// `readsAccessorSeveralTimes($node, $context)`: `generated` tells whether
/// the generator of an identifier was generated already.
pub(crate) fn reads_accessor_several_times(node: &Node, generated: impl Fn(&str) -> bool) -> bool {
    match node {
        Node::Composite { .. } => true,
        Node::Collection { ty, .. } => {
            identified_by(ty, &[TypeIdentifier::Iterable])
                && can_items_be_encoded_with_json_encode(node, 0, true)
        }
        Node::Object { mock, .. } => !mock && !generated(&node.identifier()),
        _ => false,
    }
}

/// How a collection is written when its keys do not tell it.
pub(crate) enum Keys {
    /// As a JSON object or array, by what is found when it runs.
    Ambiguous,
    /// As a JSON array when it is a list, else as a JSON object.
    ListOrObject,
    /// By the type of the keys.
    Typed,
}

/// Which of the loops of `generateYields()` writes a collection.
pub(crate) fn keys(node: &Node, ty: &Type, in_union: InUnion) -> Keys {
    if !is_list(node) && !is_dict(node) && can_items_be_encoded_with_json_encode(node, 0, false) {
        Keys::Ambiguous
    } else if is_list(node) && !is_list_type(ty) && in_union != InUnion::CheckedList {
        Keys::ListOrObject
    } else {
        Keys::Typed
    }
}

/// The node of an ambiguous collection found to be a list.
pub(crate) fn as_list(node: &Node, accessor: &str) -> Result<Node> {
    let Node::Collection { ty, item, key, .. } = node else {
        return Ok(node.clone());
    };
    let value_type = match ty {
        Type::Collection(collection) => collection.get_collection_value_type(),
        Type::ArrayShape(shape) => shape.as_collection().get_collection_value_type(),
        other => other.clone(),
    };
    Ok(Node::collection(
        accessor,
        Type::list(Some(value_type))?,
        (**item).clone(),
        (**key).clone(),
    ))
}

const SCALARS: [TypeIdentifier; 7] = [
    TypeIdentifier::Int,
    TypeIdentifier::Float,
    TypeIdentifier::String,
    TypeIdentifier::Bool,
    TypeIdentifier::True,
    TypeIdentifier::False,
    TypeIdentifier::Null,
];

/// `$context['union_of_collections']` and `$context['is_checked_list']`,
/// which a union gives to its own nodes only.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum InUnion {
    /// Not a node of a union of collections.
    #[default]
    No,
    /// Collections in a union cannot be told apart at runtime, so they are
    /// encoded as is.
    OfCollections,
    /// As above, and the collection was checked to be a list.
    CheckedList,
}

/// `isDict($node)`.
fn is_dict(node: &Node) -> bool {
    collection_key_is(node, TypeIdentifier::String)
}

/// `containsDict($node)`.
fn contains_dict(node: &Node) -> bool {
    match node {
        Node::Composite { nodes, .. } => nodes.iter().any(contains_dict),
        Node::Collection { .. } => is_dict(node),
        _ => false,
    }
}

/// `canBeEncodedAsObject($node)`.
fn can_be_encoded_as_object(node: &Node) -> bool {
    match node {
        Node::Composite { nodes, .. } => nodes.iter().all(can_be_encoded_as_object),
        Node::Collection { item, .. } => is_dict(node) && can_be_encoded_as_object(item),
        Node::Scalar { ty, .. } => identified_by(ty, &SCALARS),
        _ => false,
    }
}

/// `shouldForceObject($node)`.
pub(crate) fn should_force_object(node: &Node) -> bool {
    contains_dict(node) && can_be_encoded_as_object(node)
}

/// `canBeEncodedWithJsonEncode($node, $depth, $splitDictLists)`.
pub(crate) fn can_be_encoded_with_json_encode(
    node: &Node,
    depth: usize,
    split_dict_lists: bool,
) -> bool {
    match node {
        Node::Composite { nodes, .. } => {
            let union = is_union_of_collections(nodes);
            nodes.iter().all(|n| {
                (union || !should_cast_to_object(n))
                    && can_be_encoded_with_json_encode(n, depth, split_dict_lists && !union)
            })
        }
        Node::Collection { ty, .. } => {
            identified_by(ty, &[TypeIdentifier::Array])
                && can_items_be_encoded_with_json_encode(node, depth, split_dict_lists)
        }
        Node::Scalar { ty, .. } => {
            // "null" and "bool" are written as their own strings, but they
            // must not prevent a json_encode() when nested.
            if identified_by(ty, &[TypeIdentifier::Null])
                || identified_by(ty, &[TypeIdentifier::Bool])
            {
                return depth > 0;
            }
            true
        }
        _ => false,
    }
}

/// `canItemsBeEncodedWithJsonEncode($node, $depth, $splitDictLists)`.
pub(crate) fn can_items_be_encoded_with_json_encode(
    node: &Node,
    depth: usize,
    split_dict_lists: bool,
) -> bool {
    let Node::Collection { item, .. } = node else {
        return false;
    };
    // dicts in a list or in an "int|string" keyed array are encoded one by
    // one, so that "\JSON_FORCE_OBJECT" can be used for each of them, and
    // only a dict encoded on its own can be cast to an object
    if split_dict_lists
        && if is_dict(node) {
            depth > 0 && should_cast_to_object(node)
        } else {
            should_force_object(item) || should_cast_to_object(item)
        }
    {
        return false;
    }
    can_be_encoded_with_json_encode(item, depth + 1, split_dict_lists)
}

/// The non-null parts of a nullable composite property node.
pub(crate) fn non_nullable_part(node: &Node) -> Result<Node> {
    let Node::Composite { accessor, nodes } = node else {
        return Ok(node.clone());
    };
    let parts: Vec<Node> = nodes
        .iter()
        .filter(
            |n| !matches!(n, Node::Scalar { ty, .. } if identified_by(ty, &[TypeIdentifier::Null])),
        )
        .cloned()
        .collect();
    if parts.len() == 1 {
        return Ok(parts.into_iter().next().unwrap_or_else(|| node.clone()));
    }
    Node::composite(accessor.clone(), parts)
}

/// Whether a property node is a nullable composite node
/// (`$propertyNode instanceof CompositeNode && $propertyNode->getType()
/// instanceof NullableType`).
pub(crate) fn is_nullable_composite(node: &Node) -> bool {
    matches!(node, Node::Composite { .. }) && is_nullable(&node.get_type())
}

/// The type a composite node item's condition tests, wrappers removed.
pub(crate) fn unwrapped(ty: &Type) -> &Type {
    match ty {
        Type::Generic(g) => unwrapped(g.get_wrapped_type()),
        Type::Collection(c) => unwrapped(c.get_wrapped_type()),
        Type::Nullable(n) => unwrapped(n.get_wrapped_type()),
        other => other,
    }
}

/// `generateCompositeNodeItemCondition($node)`.
fn composite_node_item_condition(node: &Node) -> Result<String> {
    let accessor = node.accessor();
    let ty = node.get_type();
    if identified_by(
        &ty,
        &[
            TypeIdentifier::Null,
            TypeIdentifier::Never,
            TypeIdentifier::Void,
        ],
    ) {
        return Ok(format!("null === {accessor}"));
    }
    if identified_by(&ty, &[TypeIdentifier::True]) {
        return Ok(format!("true === {accessor}"));
    }
    if identified_by(&ty, &[TypeIdentifier::False]) {
        return Ok(format!("false === {accessor}"));
    }
    if identified_by(&ty, &[TypeIdentifier::Mixed]) {
        return Ok("true".to_owned());
    }
    match unwrapped(&ty) {
        Type::Object(o) => Ok(format!("{accessor} instanceof \\{}", o.get_class_name())),
        Type::Enum(e) => Ok(format!("{accessor} instanceof \\{}", e.get_class_name())),
        Type::BackedEnum(e) => Ok(format!("{accessor} instanceof \\{}", e.get_class_name())),
        Type::Builtin(b) => Ok(format!(
            "\\is_{}({accessor})",
            b.get_type_identifier().value()
        )),
        other => Err(Error::logic(format!(
            "Unexpected \"{}\" type.",
            type_class(other)
        ))),
    }
}

/// The PHP class of a type, for messages.
pub(crate) fn type_class(ty: &Type) -> &'static str {
    match ty {
        Type::Builtin(_) => "Symfony\\Component\\TypeInfo\\Type\\BuiltinType",
        Type::Object(_) => "Symfony\\Component\\TypeInfo\\Type\\ObjectType",
        Type::Enum(_) => "Symfony\\Component\\TypeInfo\\Type\\EnumType",
        Type::BackedEnum(_) => "Symfony\\Component\\TypeInfo\\Type\\BackedEnumType",
        Type::ObjectShape(_) => "Symfony\\Component\\TypeInfo\\Type\\ObjectShapeType",
        Type::Generic(_) => "Symfony\\Component\\TypeInfo\\Type\\GenericType",
        Type::Collection(_) => "Symfony\\Component\\TypeInfo\\Type\\CollectionType",
        Type::ArrayShape(_) => "Symfony\\Component\\TypeInfo\\Type\\ArrayShapeType",
        Type::Template(_) => "Symfony\\Component\\TypeInfo\\Type\\TemplateType",
        Type::Union(_) => "Symfony\\Component\\TypeInfo\\Type\\UnionType",
        Type::Nullable(_) => "Symfony\\Component\\TypeInfo\\Type\\NullableType",
        Type::Intersection(_) => "Symfony\\Component\\TypeInfo\\Type\\IntersectionType",
    }
}

/// The class name of an object node.
pub(crate) fn object_class(node: &Node) -> String {
    match node.get_type() {
        Type::Object(o) => o.get_class_name().to_owned(),
        Type::Enum(e) => e.get_class_name().to_owned(),
        Type::BackedEnum(e) => e.get_class_name().to_owned(),
        other => other.to_string(),
    }
}

/// `$generators`: code by identifier, in insertion order; a key set again
/// keeps its place (`[...$a, ...$b]`).
fn merge(into: &mut Vec<(String, String)>, from: Vec<(String, String)>) {
    for (key, code) in from {
        if let Some(entry) = into.iter_mut().find(|(k, _)| *k == key) {
            entry.1 = code;
        } else {
            into.push((key, code));
        }
    }
}

/// `$staticPrefix`: the separator before a property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prefix {
    Empty,
    /// The value of `$prefixN`.
    Runtime,
    Comma,
}

impl Prefix {
    fn code(self, depth: usize) -> String {
        match self {
            Self::Empty => String::new(),
            Self::Runtime => format!("{{$prefix{depth}}}"),
            Self::Comma => ",".to_owned(),
        }
    }
}

impl<'a> PhpGenerator<'a> {
    /// `new PhpGenerator($transformers)`; `ids` is the value object
    /// transformer id cache.
    pub fn new(transformers: &'a dyn Transformers, ids: &'a ValueObjectTransformerIds) -> Self {
        Self {
            transformers,
            ids,
            pending_string: String::new(),
            pending_expressions: Vec::new(),
            is_buffer_defined: true,
        }
    }

    fn value_object_transformer_id(&self, class: &str) -> Option<String> {
        self.ids.get(self.transformers, class)
    }

    /// `generate($dataModel, $options)`.
    pub fn generate(&mut self, data_model: &Node) -> Result<String> {
        let mut context = Context {
            indentation_level: 1,
            ..Context::default()
        };
        self.pending_string.clear();
        self.pending_expressions.clear();
        self.is_buffer_defined = true;
        let generators = self.generate_object_generators(data_model, &mut context)?;
        // filter generators to mock only
        let generators: Vec<(String, String)> = generators
            .into_iter()
            .filter(|(k, _)| context.mocks.contains(k))
            .collect();
        context
            .generated_generators
            .retain(|k| context.mocks.contains(k));
        self.is_buffer_defined = false;
        context.indentation_level = 2;
        let mut yields = self.generate_yields(data_model, &context)?;
        yields.push_str(&self.yield_buffer(&context));
        context.indentation_level = 0;

        let ty = data_model.get_type().to_string();
        let doc_type = ty.replace("*/", "*\\/");
        let exception_message_prefix =
            var_export_string(&format!("Cannot encode \"{ty}\" to JSON: "));
        let mut php = String::new();
        php.push_str(&line("<?php", &context));
        php.push_str(&line("", &context));
        php.push_str(&line("/**", &context));
        php.push_str(&line(&format!(" * @param {doc_type} $data"), &context));
        php.push_str(&line(" */", &context));
        php.push_str(&line(
            "return static function (mixed $data, \\Psr\\Container\\ContainerInterface $transformers, array $options): \\Traversable {",
            &context,
        ));
        for (_, code) in generators {
            php.push_str(&code);
        }
        php.push_str(&line("    try {", &context));
        php.push_str(&yields);
        php.push_str(&line("    } catch (\\JsonException $e) {", &context));
        php.push_str(&line(
            &format!("        throw new \\{NOT_ENCODABLE}({exception_message_prefix}.$e->getMessage(), 0, $e);"),
            &context,
        ));
        php.push_str(&line("    }", &context));
        php.push_str(&line("};", &context));
        Ok(php)
    }

    /// `generateObjectGenerators($node, $options, $context)`.
    fn generate_object_generators(
        &mut self,
        node: &Node,
        context: &mut Context,
    ) -> Result<Vec<(String, String)>> {
        if let Node::Object { mock: true, .. } = node {
            let identifier = node.identifier();
            if !context.mocks.contains(&identifier) {
                context.mocks.push(identifier);
            }
            return Ok(Vec::new());
        }
        if context.generated_generators.contains(&node.identifier()) {
            return Ok(Vec::new());
        }
        match node {
            Node::Collection { item, .. } => self.generate_object_generators(item, context),
            Node::Composite { nodes, .. } => {
                let mut generators = Vec::new();
                for n in nodes {
                    let more = self.generate_object_generators(n, context)?;
                    merge(&mut generators, more);
                }
                Ok(generators)
            }
            Node::Object { properties, .. } => {
                if self
                    .value_object_transformer_id(&object_class(node))
                    .is_some()
                {
                    return Ok(Vec::new());
                }
                context.generating_generator = true;
                context.indentation_level += 1;
                let mut yields = self.generate_yields(&node.with_accessor("$data"), context)?;
                yields.push_str(&self.yield_full_buffer(context));
                context.indentation_level -= 1;
                let identifier = node.identifier();
                let mut code = line(
                    &format!(
                        "$generators[{}] = static function ($data, $depth, &$buffer) use ($transformers, $options, &$generators) {{",
                        var_export_string(&identifier)
                    ),
                    context,
                );
                code.push_str(&yields);
                code.push_str(&line("};", context));
                let mut generators = vec![(identifier.clone(), code)];
                for (_, n) in properties {
                    let more = self.generate_object_generators(n, context)?;
                    merge(&mut generators, more);
                }
                context.generating_generator = false;
                context.generated_generators.insert(identifier);
                Ok(generators)
            }
            _ => Ok(Vec::new()),
        }
    }

    /// `generateYields($dataModelNode, $options, $context)`.
    fn generate_yields(&mut self, node: &Node, context: &Context) -> Result<String> {
        self.generate_yields_in(node, context, InUnion::default())
    }

    /// `generateYields()` of a node, in a union or not.
    fn generate_yields_in(
        &mut self,
        node: &Node,
        context: &Context,
        in_union: InUnion,
    ) -> Result<String> {
        let accessor = node.accessor().to_owned();
        let value = if in_union == InUnion::No && should_cast_to_object(node) {
            format!("\\array_is_list($dict = {accessor}) ? (object) $dict : $dict")
        } else {
            accessor.clone()
        };
        if can_be_encoded_with_json_encode(node, 0, true) {
            return Ok(self.append_encoded(node, &value, context));
        }
        if context.depth >= MAX_DEPTH {
            return Ok(line(
                &format!("throw new {NOT_ENCODABLE}('Maximum stack depth exceeded');"),
                context,
            ));
        }
        match node {
            Node::Scalar { ty, .. } => {
                if identified_by(ty, &[TypeIdentifier::Null]) {
                    self.append_string("null", true);
                    return Ok(String::new());
                }
                if identified_by(ty, &[TypeIdentifier::Bool]) {
                    self.append(format!("({accessor} ? 'true' : 'false')"));
                    return Ok(String::new());
                }
                let encoded = Self::encode(&accessor, context, false);
                self.append(encoded);
                Ok(String::new())
            }
            Node::BackedEnum { .. } => {
                let encoded = Self::encode(&format!("{accessor}->value"), context, false);
                self.append(encoded);
                Ok(String::new())
            }
            Node::Composite { nodes, .. } => self.generate_composite(nodes, &accessor, context),
            Node::Collection { ty, .. } => {
                if identified_by(ty, &[TypeIdentifier::Iterable])
                    && can_items_be_encoded_with_json_encode(node, 0, true)
                {
                    let mut context = context.clone();
                    let mut php = self.flush_buffer(&context);
                    php.push_str(&line(&format!("if (\\is_array({accessor})) {{"), &context));
                    context.indentation_level += 1;
                    php.push_str(&self.append_encoded(node, &value, &context));
                    php.push_str(&self.flush_buffer(&context));
                    context.indentation_level -= 1;
                    php.push_str(&line("} else {", &context));
                    context.indentation_level += 1;
                    php.push_str(&self.generate_collection_loop(node, &context)?);
                    php.push_str(&self.flush_buffer(&context));
                    context.indentation_level -= 1;
                    php.push_str(&line("}", &context));
                    return Ok(php);
                }
                let collection = format!("$collection{}", context.depth + 1);
                match keys(node, ty, in_union) {
                    Keys::Typed => self.generate_collection_loop(node, context),
                    // write lists as JSON arrays, like json_encode() does
                    // for "int|string" keys
                    Keys::Ambiguous => {
                        self.generate_ambiguous_collection(node, &accessor, &collection, context)
                    }
                    // keep int keys that are not a list, like json_encode()
                    // does
                    Keys::ListOrObject => self.generate_list_or_object_loop(
                        &node.with_accessor(&collection),
                        &format!(
                            "!\\is_array({collection} = {accessor}) || \\array_is_list({collection})"
                        ),
                        context,
                    ),
                }
            }
            Node::Object {
                mock, properties, ..
            } => self.generate_object_yields(node, *mock, properties, context),
        }
    }

    /// The object branch of `generateYields()`.
    fn generate_object_yields(
        &mut self,
        node: &Node,
        mock: bool,
        properties: &[(Key, Node)],
        context: &Context,
    ) -> Result<String> {
        let accessor = node.accessor().to_owned();
        if let Some(id) = self.value_object_transformer_id(&object_class(node)) {
            let raw = format!(
                "$transformers->get({})->transform({accessor}, $options)",
                var_export_string(&id)
            );
            let encoded = Self::encode(&raw, context, false);
            self.append(encoded);
            return Ok(String::new());
        }
        if context.generated_generators.contains(&node.identifier()) || mock {
            let depth = context.depth_expression();
            let mut php = self.flush_buffer(context);
            php.push_str(&line(
                &format!(
                    "yield from $generators[{}]({accessor}, {depth}, $buffer);",
                    var_export_string(&node.identifier())
                ),
                context,
            ));
            return Ok(php);
        }
        let mut php = runtime_depth_check(context);
        let mut context = context.clone();
        context.depth += 1;
        let depth = context.depth;
        // the separator is only resolved at runtime while every written
        // property may be null
        let mut prefix = Prefix::Empty;
        self.append_string("{", true);
        let last = properties.len().saturating_sub(1);
        for (index, (name, property)) in properties.iter().enumerate() {
            let name = format!("\"{}\":", encoded_name(name)?);
            let mut property = property;
            let once;
            // the accessor can be a hook or a value transformer call, so it
            // must be evaluated once
            if reads_accessor_several_times(property, |id| {
                context.generated_generators.contains(id)
            }) {
                let variable = format!("$property{depth}");
                php.push_str(&self.flush_buffer(&context));
                php.push_str(&line(
                    &format!("{variable} = {};", property.accessor()),
                    &context,
                ));
                once = property.with_accessor(&variable);
                property = &once;
            }
            if !is_nullable_composite(property) {
                self.append_string(&prefix.code(depth), false);
                self.append_string(&name, true);
                php.push_str(&self.generate_yields(property, &context)?);
                prefix = Prefix::Comma;
                continue;
            }
            let property = non_nullable_part(property)?;
            php.push_str(&self.flush_buffer(&context));
            if prefix == Prefix::Empty {
                php.push_str(&line(&format!("$prefix{depth} = '';"), &context));
                prefix = Prefix::Runtime;
            }
            let update_prefix = prefix == Prefix::Runtime && index != last;
            php.push_str(&line(
                &format!(
                    "if (null === {} && ($options['include_null_properties'] ?? false)) {{",
                    property.accessor()
                ),
                &context,
            ));
            context.indentation_level += 1;
            self.append_string(&prefix.code(depth), false);
            self.append_string(&name, true);
            self.append_string("null", true);
            php.push_str(&self.flush_buffer(&context));
            if update_prefix {
                php.push_str(&line(&format!("$prefix{depth} = ',';"), &context));
            }
            context.indentation_level -= 1;
            php.push_str(&line("}", &context));
            php.push_str(&line(
                &format!("if (null !== {}) {{", property.accessor()),
                &context,
            ));
            context.indentation_level += 1;
            self.append_string(&prefix.code(depth), false);
            self.append_string(&name, true);
            php.push_str(&self.generate_yields(&property, &context)?);
            php.push_str(&self.flush_buffer(&context));
            if update_prefix {
                php.push_str(&line(&format!("$prefix{depth} = ',';"), &context));
            }
            context.indentation_level -= 1;
            php.push_str(&line("}", &context));
        }
        self.append_string("}", true);
        Ok(php)
    }

    /// The yields of a composite node: a branch for each of its nodes.
    fn generate_composite(
        &mut self,
        nodes: &[Node],
        accessor: &str,
        context: &Context,
    ) -> Result<String> {
        let mut php = self.flush_buffer(context);
        let mut inner = context.clone();
        inner.indentation_level += 1;
        for (i, (n, in_union)) in checked_nodes(nodes).into_iter().enumerate() {
            let keyword = if i == 0 { "if" } else { "} elseif" };
            let mut condition = composite_node_item_condition(n)?;
            if in_union == InUnion::CheckedList {
                condition = format!("{condition} && \\array_is_list({})", n.accessor());
            }
            php.push_str(&line(&format!("{keyword} ({condition}) {{"), context));
            php.push_str(&self.generate_yields_in(n, &inner, in_union)?);
            php.push_str(&self.flush_buffer(&inner));
        }
        php.push_str(&line("} else {", context));
        php.push_str(&line(
            &format!("    throw new \\{UNEXPECTED_VALUE}(\\sprintf('Unexpected \"%s\" value.', \\get_debug_type({accessor})));"),
            context,
        ));
        php.push_str(&line("}", context));
        Ok(php)
    }

    /// `appendEncoded($value, $context, $forceObject, $mayBeContainer)`, the
    /// last two told by the node.
    fn append_encoded(&mut self, node: &Node, value: &str, context: &Context) -> String {
        let force_object = should_force_object(node);
        if is_plain_scalar(node) || !context.generating_generator {
            self.append(Self::encode(value, context, force_object));
            return String::new();
        }
        let max_depth = MAX_DEPTH.saturating_sub(context.depth);
        let encoded = Self::encode_with_depth(
            value,
            force_object,
            &format!("\\max(1, {max_depth} - $depth)"),
        );
        let mut php = line(&format!("$encoded = {encoded};"), context);
        php.push_str(&max_depth_check(
            &format!("$depth >= {max_depth} && ('[' === $encoded[0] || '{{' === $encoded[0])"),
            context,
        ));
        self.append("$encoded".to_owned());
        php.push_str(&self.flush_buffer(context));
        php.push_str(&line("unset($encoded);", context));
        php
    }

    /// `encode($value, $context, $forceObject)`.
    fn encode(value: &str, context: &Context, force_object: bool) -> String {
        let max_depth = MAX_DEPTH.saturating_sub(context.depth).to_string();
        Self::encode_with_depth(value, force_object, &max_depth)
    }

    /// `encode($value, $context, $forceObject, $maxDepth)`.
    fn encode_with_depth(value: &str, force_object: bool, max_depth: &str) -> String {
        format!(
            "\\json_encode({value}, {THROWING_JSON_ENCODE_FLAGS_EXPRESSION}{}, {max_depth})",
            if force_object {
                " | \\JSON_FORCE_OBJECT"
            } else {
                ""
            }
        )
    }

    /// `append($expression)`.
    fn append(&mut self, expression: String) {
        self.close_pending_string();
        self.pending_expressions.push(expression);
    }

    /// `appendString($string, $escapeDollar)`.
    fn append_string(&mut self, string: &str, escape_dollar: bool) {
        self.pending_string
            .push_str(&addcslashes(string, escape_dollar));
    }

    /// `closePendingString()`.
    fn close_pending_string(&mut self) {
        if !self.pending_string.is_empty() {
            let string = std::mem::take(&mut self.pending_string);
            self.pending_expressions.push(format!("\"{string}\""));
        }
    }

    /// `takePendingExpression()`.
    fn take_pending_expression(&mut self) -> Option<String> {
        self.close_pending_string();
        if self.pending_expressions.is_empty() {
            return None;
        }
        Some(std::mem::take(&mut self.pending_expressions).join("."))
    }

    /// `flushBuffer($context)`.
    fn flush_buffer(&mut self, context: &Context) -> String {
        let expression = self.take_pending_expression();
        if self.is_buffer_defined {
            return expression.map_or_else(String::new, |expression| {
                line(&format!("$buffer .= {expression};"), context)
            });
        }
        self.is_buffer_defined = true;
        line(
            &format!("$buffer = {};", expression.as_deref().unwrap_or("''")),
            context,
        )
    }

    /// `yieldBuffer($context)`.
    fn yield_buffer(&mut self, context: &Context) -> String {
        if !self.is_buffer_defined {
            return self
                .take_pending_expression()
                .map_or_else(String::new, |expression| {
                    line(&format!("yield {expression};"), context)
                });
        }
        let mut php = self.flush_buffer(context);
        for code in ["if ('' !== $buffer) {", "    yield $buffer;", "}"] {
            php.push_str(&line(code, context));
        }
        php
    }

    /// `yieldBuffer($context, true)`.
    fn yield_full_buffer(&mut self, context: &Context) -> String {
        let mut php = self.flush_buffer(context);
        for code in [
            &format!("if (\\strlen($buffer) >= {BUFFER_SIZE}) {{"),
            "    yield $buffer;",
            "    $buffer = '';",
            "}",
        ] {
            php.push_str(&line(code, context));
        }
        php
    }

    /// The loops of a collection with "int|string" keys.
    fn generate_ambiguous_collection(
        &mut self,
        node: &Node,
        accessor: &str,
        collection: &str,
        context: &Context,
    ) -> Result<String> {
        let mut context = context.clone();
        let mut php = self.flush_buffer(&context);
        php.push_str(&line(
            &format!(
                "if (\\is_array({collection} = {accessor}) && \\array_is_list({collection})) {{"
            ),
            &context,
        ));
        context.indentation_level += 1;
        php.push_str(&self.generate_collection_loop(&as_list(node, collection)?, &context)?);
        php.push_str(&self.flush_buffer(&context));
        context.indentation_level -= 1;
        php.push_str(&line("} else {", &context));
        context.indentation_level += 1;
        php.push_str(&self.generate_collection_loop(&node.with_accessor(collection), &context)?);
        php.push_str(&self.flush_buffer(&context));
        context.indentation_level -= 1;
        php.push_str(&line("}", &context));
        Ok(php)
    }

    /// `generateCollectionLoop()` with its `$isListCondition`.
    fn generate_list_or_object_loop(
        &mut self,
        node: &Node,
        is_list_condition: &str,
        context: &Context,
    ) -> Result<String> {
        let Node::Collection { item, key, .. } = node else {
            return Ok(String::new());
        };
        let accessor = node.accessor();
        let key_accessor = key.accessor();
        let mut php = runtime_depth_check(context);
        let mut context = context.clone();
        context.depth += 1;
        let depth = context.depth;
        let is_list = format!("$isList{depth}");
        php.push_str(&self.flush_buffer(&context));
        php.push_str(&line(
            &format!("{is_list} = {is_list_condition};"),
            &context,
        ));
        self.append(format!("({is_list} ? '[' : '{{')"));
        php.push_str(&self.flush_buffer(&context));
        php.push_str(&line(&format!("$prefix{depth} = '';"), &context));
        php.push_str(&line(
            &format!(
                "foreach ({accessor} as {key_accessor} => {}) {{",
                item.accessor()
            ),
            &context,
        ));
        context.indentation_level += 1;
        php.push_str(&line(
            &format!("{key_accessor} = {is_list} ? '' : '\"'.(is_int({key_accessor}) ? {key_accessor} : \\substr(\\json_encode({key_accessor}, {THROWING_JSON_ENCODE_FLAGS_EXPRESSION}), 1, -1)).'\":';"),
            &context,
        ));
        self.append_string(&format!("{{$prefix{depth}}}{{{key_accessor}}}"), false);
        php.push_str(&self.generate_yields(item, &context)?);
        php.push_str(&self.flush_buffer(&context));
        php.push_str(&line(&format!("$prefix{depth} = ',';"), &context));
        php.push_str(&self.yield_full_buffer(&context));
        context.indentation_level -= 1;
        php.push_str(&line("}", &context));
        self.append(format!("({is_list} ? ']' : '}}')"));
        Ok(php)
    }

    /// `generateCollectionLoop($dataModelNode, $options, $context)`.
    fn generate_collection_loop(&mut self, node: &Node, context: &Context) -> Result<String> {
        let Node::Collection { item, key, .. } = node else {
            return Ok(String::new());
        };
        let accessor = node.accessor();
        let mut php = runtime_depth_check(context);
        let mut context = context.clone();
        context.depth += 1;
        let depth = context.depth;
        if is_list(node) {
            self.append_string("[", true);
            php.push_str(&self.flush_buffer(&context));
            php.push_str(&line(&format!("$prefix{depth} = '';"), &context));
            php.push_str(&line(
                &format!("foreach ({accessor} as {}) {{", item.accessor()),
                &context,
            ));
            context.indentation_level += 1;
            self.append_string(&format!("{{$prefix{depth}}}"), false);
            php.push_str(&self.generate_yields(item, &context)?);
            php.push_str(&self.flush_buffer(&context));
            php.push_str(&line(&format!("$prefix{depth} = ',';"), &context));
            php.push_str(&self.yield_full_buffer(&context));
            context.indentation_level -= 1;
            php.push_str(&line("}", &context));
            self.append_string("]", true);
            return Ok(php);
        }
        let key_accessor = key.accessor();
        let escaped_key = format!(
            "{key_accessor} = is_int({key_accessor}) ? {key_accessor} : \\substr(\\json_encode({key_accessor}, {THROWING_JSON_ENCODE_FLAGS_EXPRESSION}), 1, -1);"
        );
        self.append_string("{", true);
        php.push_str(&self.flush_buffer(&context));
        php.push_str(&line(&format!("$prefix{depth} = '';"), &context));
        php.push_str(&line(
            &format!(
                "foreach ({accessor} as {key_accessor} => {}) {{",
                item.accessor()
            ),
            &context,
        ));
        context.indentation_level += 1;
        php.push_str(&line(&escaped_key, &context));
        self.append_string(&format!("{{$prefix{depth}}}\"{{{key_accessor}}}\":"), false);
        php.push_str(&self.generate_yields(item, &context)?);
        php.push_str(&self.flush_buffer(&context));
        php.push_str(&line(&format!("$prefix{depth} = ',';"), &context));
        php.push_str(&self.yield_full_buffer(&context));
        context.indentation_level -= 1;
        php.push_str(&line("}", &context));
        self.append_string("}", true);
        Ok(php)
    }
}
