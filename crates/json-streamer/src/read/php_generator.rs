//! Port of symfony/json-streamer Read/PhpGenerator.php: the PHP code of a
//! stream reader, from its data model.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Read/PhpGenerator.php

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use php_value::Key;
use symfony_type_info::{Identifier, Type, TypeIdentifier};

use crate::data_model::read::Node;
use crate::php::var_export_string;
use crate::transformers::{Transformer, Transformers, ValueObjectTransformerIds};
use crate::write::php_generator::type_class;
use crate::{Error, Result};

const CONTAINER: &str = "Psr\\Container\\ContainerInterface";
const DECODER: &str = "Symfony\\Component\\JsonStreamer\\Read\\Decoder";
const SPLITTER: &str = "Symfony\\Component\\JsonStreamer\\Read\\Splitter";
const INSTANTIATOR: &str = "Symfony\\Component\\JsonStreamer\\Read\\Instantiator";
const LAZY_INSTANTIATOR: &str = "Symfony\\Component\\JsonStreamer\\Read\\LazyInstantiator";
const UNEXPECTED_VALUE: &str =
    "Symfony\\Component\\JsonStreamer\\Exception\\UnexpectedValueException";

/// The generator's `$context`.
#[derive(Debug, Default)]
struct Context {
    indentation_level: usize,
    providers: HashSet<String>,
    cyclic_nodes: HashSet<String>,
}

impl Context {
    /// `isCyclic($node, $context)`.
    fn is_cyclic(&self, node: &Node) -> bool {
        self.cyclic_nodes.contains(&node.identifier())
    }

    /// `, []` for a cyclic node: nothing is known of its nested
    /// collections yet.
    fn empty_nested(&self, node: &Node) -> &'static str {
        if self.is_cyclic(node) { ", []" } else { "" }
    }

    /// `generateNestedArgument($parent, $child, $context)`.
    fn nested_argument(&self, parent: &Node, child: &Node) -> &'static str {
        if self.is_cyclic(child) && self.is_cyclic(parent) {
            ", $v[2]"
        } else {
            self.empty_nested(child)
        }
    }
}

/// `$this->line($line, $context)`.
fn line(line: &str, context: &Context) -> String {
    format!("{}{line}\n", "    ".repeat(context.indentation_level))
}

fn identified_by(ty: &Type, identifier: TypeIdentifier) -> bool {
    ty.is_identified_by(&[Identifier::from(identifier)])
}

/// `var_export($node->getIdentifier(), true)`.
fn exported_identifier(node: &Node) -> String {
    var_export_string(&node.identifier())
}

/// `var_export($key, true)`: an int key is written as a number.
fn var_export_key(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => var_export_string(&String::from_utf8_lossy(s.as_bytes())),
    }
}

/// `var_export((string) $key, true)`.
fn var_export_key_string(key: &Key) -> String {
    match key {
        Key::Int(i) => var_export_string(&i.to_string()),
        Key::Str(s) => var_export_string(&String::from_utf8_lossy(s.as_bytes())),
    }
}

/// The class name of an object or backed enum node's type.
fn class_name(node: &Node) -> String {
    match node.get_type() {
        Type::Object(o) => o.get_class_name().to_owned(),
        Type::Enum(e) => e.get_class_name().to_owned(),
        Type::BackedEnum(e) => e.get_class_name().to_owned(),
        other => other.to_string(),
    }
}

/// `canBeDecodedWithJsonDecode($node, $decodeFromStream)`.
pub(crate) fn can_be_decoded_with_json_decode(node: &Node, decode_from_stream: bool) -> bool {
    match node {
        Node::Composite(nodes) => nodes
            .iter()
            .all(|n| can_be_decoded_with_json_decode(n, decode_from_stream)),
        // json_decode() returns arrays, while collection objects are read as
        // generators
        Node::Collection { ty, item } => {
            !decode_from_stream
                && !identified_by(ty, TypeIdentifier::Object)
                && !needs_float_cast(item)
                && can_be_decoded_with_json_decode(item, decode_from_stream)
        }
        Node::Object { .. } | Node::BackedEnum(_) => false,
        Node::Scalar(ty) => !identified_by(ty, TypeIdentifier::Object),
    }
}

/// `generateValueFormat($node, $accessor)`.
fn value_format(node: &Node, accessor: &str) -> String {
    match node {
        Node::Scalar(ty) if identified_by(ty, TypeIdentifier::Null) => "null".to_owned(),
        Node::Scalar(ty) if identified_by(ty, TypeIdentifier::Object) => {
            format!("(object) {accessor}")
        }
        _ => accessor.to_owned(),
    }
}

/// `needsFloatCast($node)`: `json_decode()` returns an int for a number
/// without fractional part, so a type that accepts float but not int must
/// cast it.
pub(crate) fn needs_float_cast(node: &Node) -> bool {
    let nodes = match node {
        Node::Composite(nodes) => nodes.as_slice(),
        other => std::slice::from_ref(other),
    };
    let accepts = |identifier| {
        nodes
            .iter()
            .any(|n| matches!(n, Node::Scalar(ty) if identified_by(ty, identifier)))
    };
    !accepts(TypeIdentifier::Int) && accepts(TypeIdentifier::Float)
}

/// `generateFloatCast($node, $accessor)`.
fn float_cast(node: &Node, accessor: String) -> String {
    if needs_float_cast(node) {
        format!("(\\is_int($value = {accessor}) ? (float) $value : $value)")
    } else {
        accessor
    }
}

/// `$node instanceof CollectionNode ? $node->getType()->isList() : null`.
pub(crate) fn collection_is_list(node: &Node) -> Option<bool> {
    match node {
        Node::Collection {
            ty: Type::Collection(c),
            ..
        } => Some(c.is_list()),
        Node::Collection {
            ty: Type::ArrayShape(s),
            ..
        } => Some(s.as_collection().is_list()),
        Node::Collection { .. } => Some(false),
        _ => None,
    }
}

/// `hasListAndOtherCollection($node)`: when reading a stream, JSON objects
/// then go to the other collection, as lists can only be split from JSON
/// arrays.
pub(crate) fn has_list_and_other_collection(nodes: &[Node]) -> bool {
    let has = |is_list| nodes.iter().any(|n| collection_is_list(n) == Some(is_list));
    has(true) && has(false)
}

/// Whether the branch of a backed enum of a union must check the value with
/// `tryFrom()`: it must not take the values of another type that has the
/// same check, or of a float type that takes integers.
pub(crate) fn enum_needs_try_from(
    condition: &str,
    conditions: &[String],
    needs_float_cast: bool,
) -> bool {
    conditions.iter().filter(|c| *c == condition).count() > 1
        || (needs_float_cast && condition == "\\is_int($data)")
}

/// `getChildNodes($node)`.
fn child_nodes(node: &Node) -> Vec<&Node> {
    match node {
        Node::Composite(nodes) => nodes.iter().collect(),
        Node::Collection { item, .. } => vec![item],
        Node::Object { properties, .. } => properties.iter().map(|(_, p)| &p.value).collect(),
        Node::Scalar(_) | Node::BackedEnum(_) => Vec::new(),
    }
}

/// `collectCyclicNodes($dataModel)`: the identifiers of the nodes that can
/// contain themselves, such as a class that refers to itself.
///
/// The stream providers of such nodes track the collections nested in what
/// they split, so that splitting them in turn skips the collections already
/// read: reading them again at each level would make the cost grow with the
/// depth.
pub(crate) fn collect_cyclic_nodes(data_model: &Node) -> HashSet<String> {
    // the first node of an identifier, or its object that is not a mock
    let mut nodes: HashMap<String, &Node> = HashMap::new();
    let mut pending = vec![data_model];
    while let Some(node) = pending.pop() {
        let real_object = matches!(node, Node::Object { mock: false, .. });
        let identifier = node.identifier();
        if real_object || !nodes.contains_key(&identifier) {
            nodes.insert(identifier, node);
            pending.extend(child_nodes(node));
        }
    }
    let contains_itself = |identifier: &String, node: &Node| {
        let mut visited = HashSet::new();
        let mut pending: Vec<String> = child_nodes(node).iter().map(|n| n.identifier()).collect();
        while let Some(child) = pending.pop() {
            if child == *identifier {
                return true;
            }
            if let Some(node) = nodes.get(&child)
                && visited.insert(child)
            {
                pending.extend(child_nodes(node).iter().map(|n| n.identifier()));
            }
        }
        false
    };
    nodes
        .iter()
        .filter(|(identifier, node)| contains_itself(identifier, node))
        .map(|(identifier, _)| identifier.clone())
        .collect()
}

/// `generateUnexpectedNullThrow($subject)`.
fn unexpected_null_throw(subject: &str) -> String {
    format!(
        "throw new \\{UNEXPECTED_VALUE}({})",
        var_export_string(&format!("Unexpected \"null\" value for \"{subject}\"."))
    )
}

/// `generateNullGuard($node, $accessor, $subject)`.
fn null_guard(node: &Node, accessor: &str, subject: Option<&str>) -> String {
    if node.get_type().is_nullable() {
        return accessor.to_owned();
    }
    let subject = subject.map_or_else(|| node.identifier(), str::to_owned);
    format!("({accessor} ?? {})", unexpected_null_throw(&subject))
}

/// The `throw` of an unexpected value for a node.
fn unexpected_value_throw(node: &Node) -> String {
    unexpected_value_throw_for(&node.identifier())
}

/// The `throw` of an unexpected value for `$subject`.
fn unexpected_value_throw_for(subject: &str) -> String {
    format!(
        "throw new \\{UNEXPECTED_VALUE}(\\sprintf('Unexpected \"%s\" value for \"%s\".', \\get_debug_type($data), {}));",
        var_export_string(subject)
    )
}

/// `generateTypeGuard($node, $decodeFromStream, $context)`.
fn type_guard(node: &Node, decode_from_stream: bool, context: &Context) -> String {
    // "Splitter" returns null for a JSON null, and throws for any other
    // non splittable value
    let condition = if decode_from_stream {
        "null === $data"
    } else {
        "!\\is_array($data)"
    };
    let mut php = line(&format!("if ({condition}) {{"), context);
    php.push_str(&line(
        &format!("    {}", unexpected_value_throw(node)),
        context,
    ));
    php.push_str(&line("}", context));
    php
}

/// `generate()`'s providers and the `$providers` closure arguments.
const fn arguments(decode_from_stream: bool) -> &'static str {
    if decode_from_stream {
        "$stream, $offset, $length"
    } else {
        "$data"
    }
}

/// The body of a backed enum's provider.
fn enum_body(class: &str, value: &str, context: &Context) -> String {
    let exported_class = var_export_string(class);
    [
        format!("    $data = {value};"),
        "    try {".to_owned(),
        format!("        $value = \\{class}::tryFrom($data);"),
        "    } catch (\\TypeError) {".to_owned(),
        format!("        {}", unexpected_value_throw_for(class)),
        "    }".to_owned(),
        format!("    return $value ?? throw new \\{UNEXPECTED_VALUE}(\\sprintf('\"%s\" is not a valid backing value for \"%s\".', $data, {exported_class}));"),
    ]
    .iter()
    .map(|code| line(code, context))
    .collect()
}

/// `PhpGenerator`.
pub struct PhpGenerator<'a> {
    transformers: &'a dyn Transformers,
    ids: &'a ValueObjectTransformerIds,
}

impl<'a> PhpGenerator<'a> {
    /// `new PhpGenerator($transformers)`; `ids` is the value object
    /// transformer id cache.
    pub const fn new(
        transformers: &'a dyn Transformers,
        ids: &'a ValueObjectTransformerIds,
    ) -> Self {
        Self { transformers, ids }
    }

    fn value_object_transformer_id(&self, class: &str) -> Option<String> {
        self.ids.get(self.transformers, class)
    }

    /// `generate($dataModel, $decodeFromStream, $options)`.
    ///
    /// # Errors
    ///
    /// `LogicException` for a value object transformer whose stream value
    /// type is not a scalar, and the accessors' errors.
    pub fn generate(&self, data_model: &Node, decode_from_stream: bool) -> Result<String> {
        let mut context = Context {
            indentation_level: 1,
            cyclic_nodes: if decode_from_stream {
                collect_cyclic_nodes(data_model)
            } else {
                HashSet::new()
            },
            ..Context::default()
        };
        let providers = self.generate_providers(data_model, decode_from_stream, &mut context)?;
        context.indentation_level = 0;
        let doc_type = data_model.get_type().to_string().replace("*/", "*\\/");
        let mut php = line("<?php", &context);
        php.push_str(&line("", &context));
        php.push_str(&line("declare(strict_types=1);", &context));
        php.push_str(&line("", &context));
        php.push_str(&line("/**", &context));
        php.push_str(&line(&format!(" * @return {doc_type}"), &context));
        php.push_str(&line(" */", &context));
        let json_decode = can_be_decoded_with_json_decode(data_model, decode_from_stream);
        if decode_from_stream {
            php.push_str(&line(
                &format!("return static function (mixed $stream, \\{CONTAINER} $transformers, \\{LAZY_INSTANTIATOR} $instantiator, array $options): mixed {{"),
                &context,
            ));
            php.push_str(&providers);
            php.push_str(&line(
                &if json_decode {
                    format!(
                        "    return {};",
                        float_cast(
                            data_model,
                            null_guard(
                                data_model,
                                &format!("\\{DECODER}::decodeStream($stream, 0, null)"),
                                None
                            )
                        )
                    )
                } else {
                    format!(
                        "    return $providers[{}]($stream, 0, null{});",
                        exported_identifier(data_model),
                        context.empty_nested(data_model)
                    )
                },
                &context,
            ));
        } else {
            php.push_str(&line(
                &format!("return static function (string|\\Stringable $string, \\{CONTAINER} $transformers, \\{INSTANTIATOR} $instantiator, array $options): mixed {{"),
                &context,
            ));
            php.push_str(&providers);
            php.push_str(&line(
                &if json_decode {
                    format!(
                        "    return {};",
                        float_cast(
                            data_model,
                            null_guard(
                                data_model,
                                &format!("\\{DECODER}::decodeString((string) $string)"),
                                None
                            )
                        )
                    )
                } else {
                    format!(
                        "    return $providers[{}](\\{DECODER}::decodeString((string) $string));",
                        exported_identifier(data_model)
                    )
                },
                &context,
            ));
        }
        php.push_str(&line("};", &context));
        Ok(php)
    }

    /// `generateProviders($node, $decodeFromStream, $context)`.
    fn generate_providers(
        &self,
        node: &Node,
        decode_from_stream: bool,
        context: &mut Context,
    ) -> Result<String> {
        if matches!(node, Node::Object { mock: true, .. }) {
            return Ok(String::new());
        }
        if !context.providers.insert(node.identifier()) {
            return Ok(String::new());
        }
        if can_be_decoded_with_json_decode(node, decode_from_stream) {
            return Ok(String::new());
        }
        match node {
            Node::Scalar(_) | Node::BackedEnum(_) => {
                let accessor = if decode_from_stream {
                    format!("\\{DECODER}::decodeStream($stream, $offset, $length)")
                } else {
                    "$data".to_owned()
                };
                let mut php = line(
                    &format!(
                        "$providers[{}] = static function ({}) {{",
                        exported_identifier(node),
                        arguments(decode_from_stream)
                    ),
                    context,
                );
                let value = null_guard(node, &accessor, None);
                if let Node::BackedEnum(_) = node {
                    php.push_str(&enum_body(&class_name(node), &value, context));
                } else {
                    php.push_str(&line(
                        &format!("    return {};", value_format(node, &value)),
                        context,
                    ));
                }
                php.push_str(&line("};", context));
                Ok(php)
            }
            Node::Composite(nodes) => {
                self.generate_composite_provider(node, nodes, decode_from_stream, context)
            }
            Node::Collection { item, .. } => {
                self.generate_collection_provider(node, item, decode_from_stream, context)
            }
            Node::Object { properties, .. } => {
                self.generate_object_provider(node, properties, decode_from_stream, context)
            }
        }
    }

    /// The `CompositeNode` branch of `generateProviders()`.
    fn generate_composite_provider(
        &self,
        node: &Node,
        nodes: &[Node],
        decode_from_stream: bool,
        context: &mut Context,
    ) -> Result<String> {
        let mut php = String::new();
        for n in nodes {
            if !can_be_decoded_with_json_decode(n, decode_from_stream) {
                php.push_str(&self.generate_providers(n, decode_from_stream, context)?);
            }
        }
        let arguments = arguments(decode_from_stream);
        let cyclic = context.is_cyclic(node);
        let nested = if cyclic { ", $nested" } else { "" };
        php.push_str(&line(
            &format!(
                "$providers[{}] = static function ({arguments}{nested}) use ($options, $transformers, $instantiator, &$providers) {{",
                exported_identifier(node)
            ),
            context,
        ));
        context.indentation_level += 1;
        if cyclic {
            php.push_str(&self.cyclic_composite_collection_branches(node, nodes, context)?);
        }
        if decode_from_stream {
            php.push_str(&line(
                &format!("$data = \\{DECODER}::decodeStream($stream, $offset, $length);"),
                context,
            ));
        }
        let conditions = self.composite_conditions(nodes)?;
        let needs_float_cast = needs_float_cast(node);
        let check_json_lists = decode_from_stream && has_list_and_other_collection(nodes);
        for (n, condition) in nodes.iter().zip(&conditions) {
            let mut value = if can_be_decoded_with_json_decode(n, decode_from_stream) {
                value_format(n, "$data")
            } else {
                format!(
                    "$providers[{}]({arguments}{})",
                    exported_identifier(n),
                    context.empty_nested(n)
                )
            };
            let mut condition = condition.clone();
            match n {
                // JSON integers are decoded as int
                Node::Scalar(_) if condition == "\\is_float($data)" && needs_float_cast => {
                    condition.push_str(" || \\is_int($data)");
                    "(float) $data".clone_into(&mut value);
                }
                Node::BackedEnum(_)
                    if enum_needs_try_from(&condition, &conditions, needs_float_cast) =>
                {
                    let _ = write!(
                        condition,
                        " && null !== $value = \\{}::tryFrom($data)",
                        class_name(n)
                    );
                    "$value".clone_into(&mut value);
                }
                Node::Collection { .. }
                    if check_json_lists && collection_is_list(n) == Some(true) =>
                {
                    let _ = write!(
                        condition,
                        " && \\{SPLITTER}::isList($stream, $offset, $length)"
                    );
                }
                _ => {}
            }
            php.push_str(&line(&format!("if ({condition}) {{"), context));
            php.push_str(&line(&format!("    return {value};"), context));
            php.push_str(&line("}", context));
        }
        php.push_str(&line(&unexpected_value_throw(node), context));
        context.indentation_level -= 1;
        php.push_str(&line("};", context));
        Ok(php)
    }

    /// The condition of each node of a union, on `$data`.
    pub(crate) fn composite_conditions(&self, nodes: &[Node]) -> Result<Vec<String>> {
        nodes
            .iter()
            .map(|n| self.composite_node_item_condition(n, "$data"))
            .collect()
    }

    /// `generateCyclicCompositeCollectionBranches($node, $context)`: the
    /// branches of a composite provider for a JSON collection that a split
    /// already described.
    ///
    /// Decoding the collection to evaluate the conditions would make each
    /// level read all the nested ones again, so the conditions are evaluated
    /// on an array that is a list when the collection would be decoded as a
    /// list. When the union also has another collection, the array is a list
    /// only for JSON arrays.
    fn cyclic_composite_collection_branches(
        &self,
        node: &Node,
        nodes: &[Node],
        context: &Context,
    ) -> Result<String> {
        let data = if nodes.iter().any(|n| collection_is_list(n) == Some(true)) {
            let list_keys = if has_list_and_other_collection(nodes) {
                String::new()
            } else {
                format!(" || \\{SPLITTER}::hasListKeys($stream, $offset, $length, $nested)")
            };
            format!("'[' === stream_get_contents($stream, 1, $offset){list_keys} ? [] : [1 => 1]")
        } else {
            "[]".to_owned()
        };
        let mut lines = vec![
            "if ($nested) {".to_owned(),
            // "json_decode" fails on collections nested this deep
            "    if (512 <= $nested[2]) {".to_owned(),
            format!(
                "        throw new \\{UNEXPECTED_VALUE}('JSON is not valid: Maximum stack depth exceeded');"
            ),
            "    }".to_owned(),
            format!("    $data = {data};"),
        ];
        for n in nodes {
            let value = if can_be_decoded_with_json_decode(n, true) {
                value_format(
                    n,
                    &format!("\\{DECODER}::decodeStream($stream, $offset, $length)"),
                )
            } else {
                format!(
                    "$providers[{}]($stream, $offset, $length{})",
                    exported_identifier(n),
                    if context.is_cyclic(n) {
                        ", $nested"
                    } else {
                        ""
                    }
                )
            };
            lines.push(format!(
                "    if ({}) {{",
                self.composite_node_item_condition(n, "$data")?
            ));
            lines.push(format!("        return {value};"));
            lines.push("    }".to_owned());
        }
        lines.push(format!(
            "    throw new \\{UNEXPECTED_VALUE}({});",
            var_export_string(&format!(
                "Unexpected \"array\" value for \"{}\".",
                node.identifier()
            ))
        ));
        lines.push("}".to_owned());
        Ok(lines.iter().map(|code| line(code, context)).collect())
    }

    /// The `CollectionNode` branch of `generateProviders()`.
    fn generate_collection_provider(
        &self,
        node: &Node,
        item: &Node,
        decode_from_stream: bool,
        context: &mut Context,
    ) -> Result<String> {
        let nested = if context.is_cyclic(node) {
            ", $nested"
        } else {
            ""
        };
        let mut php = line(
            &format!(
                "$providers[{}] = static function ({}{nested}) use ($options, $transformers, $instantiator, &$providers) {{",
                exported_identifier(node),
                arguments(decode_from_stream)
            ),
            context,
        );
        context.indentation_level += 1;
        let ty = node.get_type();
        let key_type = match &ty {
            Type::Collection(c) => Some(c.get_collection_key_type()),
            Type::ArrayShape(s) => Some(s.as_collection().get_collection_key_type()),
            _ => None,
        };
        let split_method = match key_type {
            _ if collection_is_list(node) == Some(true) => "splitList",
            Some(Type::Builtin(b)) if b.get_type_identifier() == TypeIdentifier::String => {
                "splitDict"
            }
            _ => "splitCollection",
        };
        let arguments = if decode_from_stream {
            "$stream, $data"
        } else {
            "$data"
        };
        if decode_from_stream {
            php.push_str(&line(
                &format!(
                    "$data = \\{SPLITTER}::{split_method}($stream, $offset, $length{nested});"
                ),
                context,
            ));
        }
        php.push_str(&type_guard(node, decode_from_stream, context));
        php.push_str(&line(
            &format!("$iterable = static function ({arguments}) use ($options, $transformers, $instantiator, &$providers) {{"),
            context,
        ));
        php.push_str(&line("    foreach ($data as $k => $v) {", context));
        let json_decode = can_be_decoded_with_json_decode(item, decode_from_stream);
        php.push_str(&line(
            &match (decode_from_stream, json_decode) {
                (true, true) => format!(
                    "        yield $k => {};",
                    float_cast(
                        item,
                        value_format(
                            item,
                            &format!("\\{DECODER}::decodeStream($stream, $v[0], $v[1])")
                        )
                    )
                ),
                (true, false) => format!(
                    "        yield $k => $providers[{}]($stream, $v[0], $v[1]{});",
                    exported_identifier(item),
                    context.nested_argument(node, item)
                ),
                (false, true) => {
                    format!("        yield $k => {};", float_cast(item, "$v".to_owned()))
                }
                (false, false) => format!(
                    "        yield $k => $providers[{}]($v);",
                    exported_identifier(item)
                ),
            },
            context,
        ));
        php.push_str(&line("    }", context));
        php.push_str(&line("};", context));
        php.push_str(&line(
            &format!(
                "return {};",
                if identified_by(&ty, TypeIdentifier::Array) {
                    format!("\\iterator_to_array($iterable({arguments}))")
                } else {
                    format!("$iterable({arguments})")
                }
            ),
            context,
        ));
        context.indentation_level -= 1;
        php.push_str(&line("};", context));
        if !json_decode {
            php.push_str(&self.generate_providers(item, decode_from_stream, context)?);
        }
        Ok(php)
    }

    /// The `ObjectNode` branch of `generateProviders()`.
    fn generate_object_provider(
        &self,
        node: &Node,
        properties: &[(Key, crate::data_model::read::Property)],
        decode_from_stream: bool,
        context: &mut Context,
    ) -> Result<String> {
        let class = class_name(node);
        let nested = if context.is_cyclic(node) {
            ", $nested"
        } else {
            ""
        };
        let mut php = line(
            &format!(
                "$providers[{}] = static function ({}{nested}) use ($options, $transformers, $instantiator, &$providers) {{",
                exported_identifier(node),
                arguments(decode_from_stream)
            ),
            context,
        );
        context.indentation_level += 1;
        if let Some(id) = self.value_object_transformer_id(&class) {
            let data = null_guard(
                node,
                if decode_from_stream {
                    "\\Symfony\\Component\\JsonStreamer\\Read\\Decoder::decodeStream($stream, $offset, $length)"
                } else {
                    "$data"
                },
                None,
            );
            // value object transformers only get scalars
            for code in [
                format!("$data = {data};"),
                "if (\\is_array($data)) {".to_owned(),
                format!("    {}", unexpected_value_throw(node)),
                "}".to_owned(),
                format!(
                    "return $transformers->get({})->reverseTransform($data, $options);",
                    var_export_string(&id)
                ),
            ] {
                php.push_str(&line(&code, context));
            }
            context.indentation_level -= 1;
            php.push_str(&line("};", context));
            return Ok(php);
        }
        if decode_from_stream {
            php.push_str(&line(
                &format!("$data = \\{SPLITTER}::splitDict($stream, $offset, $length{nested});"),
                context,
            ));
        }
        php.push_str(&type_guard(node, decode_from_stream, context));
        if decode_from_stream {
            php.push_str(&Self::object_stream_body(node, properties, context)?);
        } else {
            php.push_str(&Self::object_string_body(&class, properties, context)?);
        }
        context.indentation_level -= 1;
        php.push_str(&line("};", context));
        for (_, property) in properties {
            if !can_be_decoded_with_json_decode(&property.value, decode_from_stream) {
                php.push_str(&self.generate_providers(
                    &property.value,
                    decode_from_stream,
                    context,
                )?);
            }
        }
        Ok(php)
    }

    /// The stream reader's object provider body: a lazy ghost.
    fn object_stream_body(
        node: &Node,
        properties: &[(Key, crate::data_model::read::Property)],
        context: &Context,
    ) -> Result<String> {
        let decode_from_stream = true;
        let class = class_name(node);
        let mut php = String::new();
        php.push_str(&line(
            &format!("return $instantiator->instantiate(\\{class}::class, static function ($object) use ($stream, $data, $options, $transformers, $instantiator, &$providers) {{"),
            context,
        ));
        php.push_str(&line("    $properties = [];", context));
        php.push_str(&line("    foreach ($data as $k => $v) {", context));
        php.push_str(&line("        match ($k) {", context));
        for (streamed_name, property) in properties {
            let subject = format!("{class}::${}", property.name);
            let provider_php = format!(
                "$providers[{}]($stream, $v[0], $v[1]{})",
                exported_identifier(&property.value),
                context.nested_argument(node, &property.value)
            );
            let property_value_php =
                if can_be_decoded_with_json_decode(&property.value, decode_from_stream) {
                    value_format(
                        &property.value,
                        &null_guard(
                            &property.value,
                            &format!("\\{DECODER}::decodeStream($stream, $v[0], $v[1])"),
                            Some(&subject),
                        ),
                    )
                } else if property.value.get_type().is_nullable() {
                    provider_php
                } else {
                    format!(
                        "(\\{DECODER}::isNull($stream, $v[0]) ? {} : {provider_php})",
                        unexpected_null_throw(&subject)
                    )
                };
            // numeric streamed names are int array keys, while split
            // dict keys are strings
            php.push_str(&line(
                &format!(
                    "            {} => $properties[{}] = {},",
                    var_export_key_string(streamed_name),
                    var_export_string(&property.name),
                    property.accessor(&property_value_php, &class)?
                ),
                context,
            ));
        }
        for code in [
            "            default => null,",
            "        };",
            "    }",
            "    foreach ($properties as $name => $value) {",
            "        try {",
            "            $object->{$name} = $value;",
            "        } catch (\\TypeError $e) {",
        ] {
            php.push_str(&line(code, context));
        }
        php.push_str(&line(
            &format!("            throw new \\{UNEXPECTED_VALUE}($e->getMessage(), 0, $e);"),
            context,
        ));
        for code in ["        }", "    }", "});"] {
            php.push_str(&line(code, context));
        }
        Ok(php)
    }

    /// The string reader's object provider body: a new object.
    fn object_string_body(
        class: &str,
        properties: &[(Key, crate::data_model::read::Property)],
        context: &Context,
    ) -> Result<String> {
        let decode_from_stream = false;
        let mut php = String::new();
        php.push_str(&line(&format!("$object = new \\{class}();"), context));
        for (streamed_name, property) in properties {
            let quoted_streamed_name = var_export_key(streamed_name);
            let mut property_value_php = null_guard(
                &property.value,
                &format!("$data[{quoted_streamed_name}]"),
                Some(&format!("{class}::${}", property.name)),
            );
            if !can_be_decoded_with_json_decode(&property.value, decode_from_stream) {
                property_value_php = format!(
                    "$providers[{}]({property_value_php})",
                    exported_identifier(&property.value)
                );
            }
            php.push_str(&line(
                &format!("if (\\array_key_exists({quoted_streamed_name}, $data)) {{"),
                context,
            ));
            php.push_str(&line(
                &format!(
                    "    $value = {};",
                    property.accessor(&property_value_php, class)?
                ),
                context,
            ));
            php.push_str(&line("    try {", context));
            php.push_str(&line(
                &format!(
                    "        $object->{{{}}} = $value;",
                    var_export_string(&property.name)
                ),
                context,
            ));
            php.push_str(&line("    } catch (\\TypeError $e) {", context));
            php.push_str(&line(
                &format!("        throw new \\{UNEXPECTED_VALUE}($e->getMessage(), 0, $e);"),
                context,
            ));
            php.push_str(&line("    }", context));
            php.push_str(&line("}", context));
        }
        php.push_str(&line("return $object;", context));
        Ok(php)
    }

    /// `generateCompositeNodeItemCondition($node, $accessor)`.
    fn composite_node_item_condition(&self, node: &Node, accessor: &str) -> Result<String> {
        let ty = node.get_type();
        if identified_by(&ty, TypeIdentifier::Null) {
            return Ok(format!("null === {accessor}"));
        }
        if identified_by(&ty, TypeIdentifier::True) {
            return Ok(format!("true === {accessor}"));
        }
        if identified_by(&ty, TypeIdentifier::False) {
            return Ok(format!("false === {accessor}"));
        }
        if identified_by(&ty, TypeIdentifier::Mixed) {
            return Ok("true".to_owned());
        }
        let is_list = match &ty {
            Type::Collection(c) => Some(c.is_list()),
            Type::ArrayShape(s) => Some(s.as_collection().is_list()),
            _ => None,
        };
        if let Some(is_list) = is_list {
            return Ok(if is_list {
                format!("\\is_array({accessor}) && \\array_is_list({accessor})")
            } else {
                format!("\\is_array({accessor})")
            });
        }
        let mut ty = &ty;
        loop {
            ty = match ty {
                Type::Generic(g) => g.get_wrapped_type(),
                Type::Nullable(n) => n.get_wrapped_type(),
                _ => break,
            };
        }
        if let Type::BackedEnum(e) = ty {
            return Ok(format!(
                "\\is_{}({accessor})",
                e.get_backing_type().get_type_identifier().value()
            ));
        }
        if matches!(node, Node::Object { .. })
            && let Some(id) = self.value_object_transformer_id(&class_name(node))
        {
            return self.value_object_condition(&id, accessor);
        }
        match ty {
            Type::Object(_) => Ok(format!("\\is_array({accessor})")),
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

    /// The condition of a value object read with its transformer.
    fn value_object_condition(&self, id: &str, accessor: &str) -> Result<String> {
        let Some(Transformer::ValueObject(transformer)) = self.transformers.get(id) else {
            return Err(Error::logic(format!(
                "\"{id}\" is not a value object transformer."
            )));
        };
        let identifier = match transformer.stream_value_type() {
            Type::Builtin(b) => b.get_type_identifier(),
            other => {
                return Err(Error::logic(format!(
                    "Unexpected \"{}\" type.",
                    type_class(&other)
                )));
            }
        };
        Ok(match identifier {
            TypeIdentifier::Int => format!("\\is_int({accessor})"),
            TypeIdentifier::Float => format!("\\is_float({accessor})"),
            TypeIdentifier::Bool => format!("\\is_bool({accessor})"),
            TypeIdentifier::True => format!("true === {accessor}"),
            TypeIdentifier::False => format!("false === {accessor}"),
            TypeIdentifier::String => format!("\\is_string({accessor})"),
            TypeIdentifier::Null => format!("null === {accessor}"),
            other => {
                return Err(Error::logic(format!(
                    "Expected \"{}\" stream value type to be one of \"int\", \"float\", \"bool\", \"true\", \"false\", \"string\", \"null\", but got \"{}\".",
                    transformer.class(),
                    other.value()
                )));
            }
        })
    }
}
