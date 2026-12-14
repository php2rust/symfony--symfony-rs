//! Port of symfony/json-streamer Write/PhpGenerator.php: the PHP code of a
//! stream writer, from its data model.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Write/PhpGenerator.php

use std::collections::HashSet;

use php_value::json::{
    JSON_PRESERVE_ZERO_FRACTION, JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE,
};
use php_value::{Key, Value};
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
    yield_buffer: String,
}

/// `$this->line($line, $context)`.
fn line(line: &str, context: &Context) -> String {
    format!("{}{line}\n", "    ".repeat(context.indentation_level))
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
    let encoded = php_value::json::encode(&value, JSON_ENCODE_FLAGS, 512)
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
        Node::Collection {
            ty: Type::Collection(collection),
            ..
        } => {
            matches!(collection.get_collection_key_type(), Type::Builtin(b) if b.get_type_identifier() == identifier)
        }
        _ => false,
    }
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
        Node::Scalar { ty, .. } => identified_by(
            ty,
            &[
                TypeIdentifier::Int,
                TypeIdentifier::Float,
                TypeIdentifier::String,
                TypeIdentifier::Bool,
                TypeIdentifier::True,
                TypeIdentifier::False,
                TypeIdentifier::Null,
            ],
        ),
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
        Node::Composite { nodes, .. } => nodes
            .iter()
            .all(|n| can_be_encoded_with_json_encode(n, depth, split_dict_lists)),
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
    mut split_dict_lists: bool,
) -> bool {
    let Node::Collection { item, .. } = node else {
        return false;
    };
    if collection_key_is(node, TypeIdentifier::Int) {
        // dicts in a list are encoded one by one, so that
        // "\JSON_FORCE_OBJECT" can be used for each of them
        if split_dict_lists && should_force_object(item) {
            return false;
        }
    } else if !is_dict(node) {
        // keep json_encode() for "int|string" keys, since it writes lists
        // as JSON arrays while the generated loop writes a JSON object
        split_dict_lists = false;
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

impl<'a> PhpGenerator<'a> {
    /// `new PhpGenerator($transformers)`; `ids` is the value object
    /// transformer id cache.
    pub fn new(transformers: &'a dyn Transformers, ids: &'a ValueObjectTransformerIds) -> Self {
        Self {
            transformers,
            ids,
            yield_buffer: String::new(),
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
        let generators = self.generate_object_generators(data_model, &mut context)?;
        // filter generators to mock only
        let generators: Vec<(String, String)> = generators
            .into_iter()
            .filter(|(k, _)| context.mocks.contains(k))
            .collect();
        context
            .generated_generators
            .retain(|k| context.mocks.contains(k));
        context.indentation_level = 2;
        let mut yields = self.generate_yields(data_model, &context)?;
        yields.push_str(&self.flush_yield_buffer(&context));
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
                yields.push_str(&self.flush_yield_buffer(context));
                context.indentation_level -= 1;
                let identifier = node.identifier();
                let mut code = line(
                    &format!(
                        "$generators[{}] = static function ($data, $depth) use ($transformers, $options, &$generators) {{",
                        var_export_string(&identifier)
                    ),
                    context,
                );
                code.push_str(&line(
                    &format!("    if ($depth >= {MAX_DEPTH}) {{"),
                    context,
                ));
                code.push_str(&line(
                    &format!(
                        "        throw new \\{NOT_ENCODABLE}('Maximum stack depth exceeded');"
                    ),
                    context,
                ));
                code.push_str(&line("    }", context));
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
        let accessor = node.accessor().to_owned();
        if can_be_encoded_with_json_encode(node, 0, true) {
            let encoded = Self::encode(&accessor, context, should_force_object(node));
            return Ok(self.yield_(&encoded, context));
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
                    self.yield_interpolated_string("null", true);
                    return Ok(String::new());
                }
                if identified_by(ty, &[TypeIdentifier::Bool]) {
                    return Ok(self.yield_(&format!("{accessor} ? 'true' : 'false'"), context));
                }
                let encoded = Self::encode(&accessor, context, false);
                Ok(self.yield_(&encoded, context))
            }
            Node::BackedEnum { .. } => {
                let encoded = Self::encode(&format!("{accessor}->value"), context, false);
                Ok(self.yield_(&encoded, context))
            }
            Node::Composite { nodes, .. } => {
                let mut php = self.flush_yield_buffer(context);
                let mut context = context.clone();
                for (i, n) in nodes.iter().enumerate() {
                    let keyword = if i == 0 { "if" } else { "} elseif" };
                    php.push_str(&line(
                        &format!("{keyword} ({}) {{", composite_node_item_condition(n)?),
                        &context,
                    ));
                    context.indentation_level += 1;
                    php.push_str(&self.generate_yields(n, &context)?);
                    php.push_str(&self.flush_yield_buffer(&context));
                    context.indentation_level -= 1;
                }
                php.push_str(&self.flush_yield_buffer(&context));
                php.push_str(&line("} else {", &context));
                php.push_str(&line(
                    &format!("    throw new \\{UNEXPECTED_VALUE}(\\sprintf('Unexpected \"%s\" value.', \\get_debug_type({accessor})));"),
                    &context,
                ));
                php.push_str(&line("}", &context));
                Ok(php)
            }
            Node::Collection { ty, .. } => {
                if identified_by(ty, &[TypeIdentifier::Iterable])
                    && can_items_be_encoded_with_json_encode(node, 0, true)
                {
                    let mut context = context.clone();
                    let mut php = self.flush_yield_buffer(&context);
                    php.push_str(&line(&format!("if (\\is_array({accessor})) {{"), &context));
                    context.indentation_level += 1;
                    let encoded = Self::encode(&accessor, &context, should_force_object(node));
                    php.push_str(&self.yield_(&encoded, &context));
                    php.push_str(&self.flush_yield_buffer(&context));
                    context.indentation_level -= 1;
                    php.push_str(&line("} else {", &context));
                    context.indentation_level += 1;
                    php.push_str(&self.generate_collection_loop(node, &context)?);
                    php.push_str(&self.flush_yield_buffer(&context));
                    context.indentation_level -= 1;
                    php.push_str(&line("}", &context));
                    return Ok(php);
                }
                self.generate_collection_loop(node, context)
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
            return Ok(self.yield_(&encoded, context));
        }
        if context.generated_generators.contains(&node.identifier()) || mock {
            let depth = if context.generating_generator {
                "$depth + 1".to_owned()
            } else {
                context.depth.to_string()
            };
            let mut php = self.flush_yield_buffer(context);
            php.push_str(&line(
                &format!(
                    "yield from $generators[{}]({accessor}, {depth});",
                    var_export_string(&node.identifier())
                ),
                context,
            ));
            return Ok(php);
        }
        let mut context = context.clone();
        context.depth += 1;
        let depth = context.depth;
        let mut php = line(&format!("$prefix{depth} = '';"), &context);
        self.yield_interpolated_string("{", true);
        let mut prefix_is_comma_for_sure = false;
        let last = properties.len().saturating_sub(1);
        for (index, (name, property)) in properties.iter().enumerate() {
            let encoded = encoded_name(name)?;
            let is_last = index == last;
            if is_nullable_composite(property) {
                let property = non_nullable_part(property)?;
                php.push_str(&self.flush_yield_buffer(&context));
                php.push_str(&line(
                    &format!(
                        "if (null === {} && ($options['include_null_properties'] ?? false)) {{",
                        property.accessor()
                    ),
                    &context,
                ));
                context.indentation_level += 1;
                self.yield_interpolated_string(&format!("{{$prefix{depth}}}"), false);
                self.yield_interpolated_string(&format!("\"{encoded}\":"), true);
                self.yield_interpolated_string("null", true);
                php.push_str(&self.flush_yield_buffer(&context));
                if !prefix_is_comma_for_sure && !is_last {
                    php.push_str(&line(&format!("$prefix{depth} = ',';"), &context));
                }
                context.indentation_level -= 1;
                php.push_str(&line("}", &context));
                php.push_str(&self.flush_yield_buffer(&context));
                php.push_str(&line(
                    &format!("if (null !== {}) {{", property.accessor()),
                    &context,
                ));
                context.indentation_level += 1;
                self.yield_interpolated_string(&format!("{{$prefix{depth}}}"), false);
                self.yield_interpolated_string(&format!("\"{encoded}\":"), true);
                php.push_str(&self.flush_yield_buffer(&context));
                php.push_str(&self.generate_yields(&property, &context)?);
                php.push_str(&self.flush_yield_buffer(&context));
                if !prefix_is_comma_for_sure && !is_last {
                    php.push_str(&line(&format!("$prefix{depth} = ',';"), &context));
                }
                context.indentation_level -= 1;
                php.push_str(&line("}", &context));
            } else {
                self.yield_interpolated_string(&format!("{{$prefix{depth}}}"), false);
                self.yield_interpolated_string(&format!("\"{encoded}\":"), true);
                php.push_str(&self.flush_yield_buffer(&context));
                php.push_str(&self.generate_yields(property, &context)?);
                if !prefix_is_comma_for_sure && !is_last {
                    php.push_str(&line(&format!("$prefix{depth} = ',';"), &context));
                }
                prefix_is_comma_for_sure = true;
            }
        }
        self.yield_interpolated_string("}", true);
        Ok(php)
    }

    /// `encode($value, $context, $forceObject)`.
    fn encode(value: &str, context: &Context, force_object: bool) -> String {
        format!(
            "\\json_encode({value}, {THROWING_JSON_ENCODE_FLAGS_EXPRESSION}{}, {})",
            if force_object {
                " | \\JSON_FORCE_OBJECT"
            } else {
                ""
            },
            MAX_DEPTH.saturating_sub(context.depth)
        )
    }

    /// `yield($value, $context)`.
    fn yield_(&mut self, value: &str, context: &Context) -> String {
        let mut php = self.flush_yield_buffer(context);
        php.push_str(&line(&format!("yield {value};"), context));
        php
    }

    /// `yieldInterpolatedString($string, $context, $escapeDollar)`.
    fn yield_interpolated_string(&mut self, string: &str, escape_dollar: bool) {
        self.yield_buffer
            .push_str(&addcslashes(string, escape_dollar));
    }

    /// `flushYieldBuffer($context)`.
    fn flush_yield_buffer(&mut self, context: &Context) -> String {
        if self.yield_buffer.is_empty() {
            return String::new();
        }
        let buffer = std::mem::take(&mut self.yield_buffer);
        self.yield_(&format!("\"{buffer}\""), context)
    }

    /// `generateCollectionLoop($dataModelNode, $options, $context)`.
    fn generate_collection_loop(&mut self, node: &Node, context: &Context) -> Result<String> {
        let Node::Collection { item, key, .. } = node else {
            return Ok(String::new());
        };
        let accessor = node.accessor();
        let mut context = context.clone();
        context.depth += 1;
        let depth = context.depth;
        if collection_key_is(node, TypeIdentifier::Int) {
            self.yield_interpolated_string("[", true);
            let mut php = self.flush_yield_buffer(&context);
            php.push_str(&line(&format!("$prefix{depth} = '';"), &context));
            php.push_str(&line(
                &format!("foreach ({accessor} as {}) {{", item.accessor()),
                &context,
            ));
            context.indentation_level += 1;
            self.yield_interpolated_string(&format!("{{$prefix{depth}}}"), false);
            php.push_str(&self.generate_yields(item, &context)?);
            php.push_str(&self.flush_yield_buffer(&context));
            php.push_str(&line(&format!("$prefix{depth} = ',';"), &context));
            context.indentation_level -= 1;
            php.push_str(&line("}", &context));
            self.yield_interpolated_string("]", true);
            return Ok(php);
        }
        let key_accessor = key.accessor();
        let escaped_key = format!(
            "{key_accessor} = is_int({key_accessor}) ? {key_accessor} : \\substr(\\json_encode({key_accessor}, {THROWING_JSON_ENCODE_FLAGS_EXPRESSION}), 1, -1);"
        );
        self.yield_interpolated_string("{", true);
        let mut php = self.flush_yield_buffer(&context);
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
        self.yield_interpolated_string(
            &format!("{{$prefix{depth}}}\"{{{key_accessor}}}\":"),
            false,
        );
        php.push_str(&self.generate_yields(item, &context)?);
        php.push_str(&self.flush_yield_buffer(&context));
        php.push_str(&line(&format!("$prefix{depth} = ',';"), &context));
        context.indentation_level -= 1;
        php.push_str(&line("}", &context));
        self.yield_interpolated_string("}", true);
        Ok(php)
    }
}
