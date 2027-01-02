//! Port of symfony/json-streamer Read/PhpGenerator.php: the PHP code of a
//! stream reader, from its data model.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Read/PhpGenerator.php

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use php2rs_compatibility_tools::value::Key;
use symfony_type_info::{Identifier, Type, TypeIdentifier};

use crate::data_model::read::{Node, Property};
use crate::php::var_export_string;
use crate::transformers::{Transformer, Transformers, ValueObjectTransformerIds};
use crate::write::php_generator::type_class;
use crate::{Error, Result};

const CONTAINER: &str = "Psr\\Container\\ContainerInterface";
const DECODER: &str = "Symfony\\Component\\JsonStreamer\\Read\\Decoder";
const SPLITTER: &str = "Symfony\\Component\\JsonStreamer\\Read\\Splitter";
const LAZY_INSTANTIATOR: &str = "Symfony\\Component\\JsonStreamer\\Read\\LazyInstantiator";
const INVALID_STREAM: &str = "Symfony\\Component\\JsonStreamer\\Exception\\InvalidStreamException";
const UNEXPECTED_VALUE: &str =
    "Symfony\\Component\\JsonStreamer\\Exception\\UnexpectedValueException";

/// The nodes of the classes of a data model, which its mocks stand for.
pub(crate) type ObjectNodes<'n> = HashMap<String, &'n Node>;

/// The generator's `$context`.
#[derive(Debug, Default)]
struct Context<'n> {
    indentation_level: usize,
    /// The providers that are generated already, by accessor.
    providers: HashSet<String>,
    readers: HashSet<String>,
    validators: HashSet<String>,
    /// Whether the providers read what `json_decode()` gave for the items
    /// of a stream that are read at once.
    denormalize: bool,
    object_nodes: ObjectNodes<'n>,
    cyclic_nodes: HashSet<String>,
}

impl Context<'_> {
    /// `isCyclic($node, $context)`: whether the stream provider of the node
    /// can be called again while reading the value it is called for.
    ///
    /// The stream providers of cyclic nodes track the collections nested in
    /// what they split. When a cyclic provider splits a nested value in
    /// turn, it skips the collections that were read already. Cyclic
    /// providers also pass on whether the value was decoded already, as
    /// decoding validated the whole value.
    fn is_cyclic(&self, node: &Node) -> bool {
        self.cyclic_nodes.contains(&node.identifier())
    }

    /// `generateNestedArguments($cyclicParent, $child, $context)`: the
    /// arguments that pass the description of a nested collection to the
    /// stream provider or the reader of a cyclic node.
    fn nested_arguments(&self, cyclic_parent: bool, child: &Node) -> &'static str {
        if !self.is_cyclic(child) {
            ""
        } else if cyclic_parent {
            ", $v[2], $decoded"
        } else {
            ", [], false"
        }
    }

    /// `providerAccessor($node, $context)`.
    fn provider_accessor(&self, node: &Node) -> String {
        format!(
            "{}[{}]",
            if self.denormalize {
                "$denormalizers"
            } else {
                "$providers"
            },
            exported_identifier(node)
        )
    }
}

/// `$this->line($line, $context)`.
fn line(line: &str, context: &Context<'_>) -> String {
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

/// `canBeDecodedWithJsonDecode($node, $keepDecodedCollections)`.
pub(crate) fn can_be_decoded_with_json_decode(node: &Node, keep_decoded_collections: bool) -> bool {
    match node {
        Node::Composite(nodes) => nodes
            .iter()
            .all(|n| can_be_decoded_with_json_decode(n, keep_decoded_collections)),
        // json_decode() returns arrays, while collection objects are read as
        // generators
        Node::Collection { ty, item } => {
            keep_decoded_collections
                && !identified_by(ty, TypeIdentifier::Object)
                && !needs_float_cast(item)
                && can_be_decoded_with_json_decode(item, keep_decoded_collections)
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

/// `collectObjectNodes($node, $nodes)`.
pub(crate) fn collect_object_nodes(data_model: &Node) -> ObjectNodes<'_> {
    fn collect<'n>(node: &'n Node, nodes: &mut ObjectNodes<'n>) {
        match node {
            Node::Collection { item, .. } => collect(item, nodes),
            Node::Composite(children) => {
                for child in children {
                    collect(child, nodes);
                }
            }
            Node::Object {
                mock: false,
                properties,
                ..
            } => {
                let identifier = node.identifier();
                if nodes.contains_key(&identifier) {
                    return;
                }
                nodes.insert(identifier, node);
                for (_, property) in properties {
                    collect(&property.value, nodes);
                }
            }
            Node::Object { .. } | Node::Scalar(_) | Node::BackedEnum(_) => {}
        }
    }
    let mut nodes = HashMap::new();
    collect(data_model, &mut nodes);
    nodes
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

/// `generateUnexpectedValueThrow($node, $accessor)`, without the `;`.
fn unexpected_value_throw(node: &Node, accessor: &str) -> String {
    unexpected_value_throw_for(&node.identifier(), accessor)
}

/// The `throw` of an unexpected value for `$subject`.
fn unexpected_value_throw_for(subject: &str, accessor: &str) -> String {
    format!(
        "throw new \\{UNEXPECTED_VALUE}(\\sprintf('Unexpected \"%s\" value for \"%s\".', \\get_debug_type({accessor}), {}))",
        var_export_string(subject)
    )
}

/// `generateCheckedScalarValue($node, $accessor)`.
fn checked_scalar_value(node: &Node, accessor: &str) -> String {
    format!(
        "(null === {accessor} || \\is_scalar({accessor}) ? {} : {})",
        value_format(node, accessor),
        unexpected_value_throw(node, accessor)
    )
}

/// The key type of a collection's type.
fn collection_key_type(ty: &Type) -> Option<Type> {
    match ty {
        Type::Collection(c) => Some(c.get_collection_key_type()),
        Type::ArrayShape(s) => Some(s.as_collection().get_collection_key_type()),
        _ => None,
    }
}

/// How a collection is split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SplitMethod {
    List,
    Dict,
    Collection,
}

impl SplitMethod {
    pub(crate) fn of(ty: &Type) -> Self {
        let is_list = match ty {
            Type::Collection(c) => c.is_list(),
            Type::ArrayShape(s) => s.as_collection().is_list(),
            _ => false,
        };
        if is_list {
            return Self::List;
        }
        match collection_key_type(ty) {
            Some(Type::Builtin(b)) if b.get_type_identifier() == TypeIdentifier::String => {
                Self::Dict
            }
            _ => Self::Collection,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::List => "splitList",
            Self::Dict => "splitDict",
            Self::Collection => "splitCollection",
        }
    }
}

/// The condition of a node that is read from an object of the decoded data.
pub(crate) const IS_OBJECT: &str = "$data instanceof \\stdClass";

/// `generateCollectionCondition($type, $accessor)`.
fn collection_condition(ty: &Type, accessor: &str) -> String {
    match SplitMethod::of(ty) {
        SplitMethod::List => format!("\\is_array({accessor})"),
        SplitMethod::Dict => format!("{accessor} instanceof \\stdClass"),
        SplitMethod::Collection => {
            format!("\\is_array({accessor}) || {accessor} instanceof \\stdClass")
        }
    }
}

/// `generateTypeGuard($node, $decodeFromStream, $context)`.
fn type_guard(node: &Node, decode_from_stream: bool, context: &Context<'_>) -> String {
    // "Splitter" returns null for a JSON null, and throws for any other
    // non splittable value
    let condition = if decode_from_stream {
        "null === $data"
    } else {
        "!\\is_array($data)"
    };
    let mut php = line(&format!("if ({condition}) {{"), context);
    php.push_str(&line(
        &format!("    {};", unexpected_value_throw(node, "$data")),
        context,
    ));
    php.push_str(&line("}", context));
    php
}

/// What the providers of a node read.
#[derive(Debug, Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream passes the same two flags"
)]
struct Source {
    /// A part of the stream, or decoded data.
    stream: bool,
    /// Data decoded with objects, for the items of a stream that are read
    /// at once.
    denormalize: bool,
}

impl Source {
    /// `$keepDecodedCollections`.
    const fn keeps_decoded_collections(self) -> bool {
        !self.stream && !self.denormalize
    }

    /// `$arguments`.
    const fn arguments(self) -> &'static str {
        if self.stream {
            "$stream, $offset, $length"
        } else {
            "$data"
        }
    }

    /// `$uses`.
    const fn uses(self) -> &'static str {
        if self.stream {
            "$options, $transformers, $instantiator, &$providers"
        } else if self.denormalize {
            "$options, $transformers, &$denormalizers"
        } else {
            "$options, $transformers, &$providers"
        }
    }
}

const fn cyclic_parameters(cyclic: bool) -> &'static str {
    if cyclic { ", $nested, $decoded" } else { "" }
}

/// The node that a mock stands for, or the node itself.
fn object_node<'n>(node: &'n Node, object_nodes: &ObjectNodes<'n>) -> &'n Node {
    match node {
        Node::Object { .. } => object_nodes
            .get(&node.identifier())
            .copied()
            .unwrap_or(node),
        _ => node,
    }
}

fn object_properties<'n>(node: &'n Node, object_nodes: &ObjectNodes<'n>) -> &'n [(Key, Property)] {
    match object_node(node, object_nodes) {
        Node::Object { properties, .. } => properties,
        _ => &[],
    }
}

/// The code that reads `$v`, an item of a collection.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "two independent facts about the collection"
)]
fn collection_item(
    item: &Node,
    source: Source,
    read_at_once: bool,
    cyclic: bool,
    context: &Context<'_>,
) -> String {
    if can_be_decoded_with_json_decode(item, source.keeps_decoded_collections()) {
        let value = if source.stream {
            value_format(
                item,
                &format!("\\{DECODER}::decodeStream($stream, $v[0], $v[1])"),
            )
        } else if source.denormalize {
            checked_scalar_value(item, "$v")
        } else {
            value_format(item, "$v")
        };
        return float_cast(item, value);
    }
    if !source.stream {
        return format!("{}($v)", context.provider_accessor(item));
    }
    let accessor = if read_at_once {
        format!("$readers[{}]", exported_identifier(item))
    } else {
        context.provider_accessor(item)
    };
    format!(
        "{accessor}($stream, $v[0], $v[1]{})",
        context.nested_arguments(cyclic, item)
    )
}

/// `generateDescribedCollectionBranches($node, $conditions, $context)`: the
/// branches of a composite provider for a JSON collection that was described
/// by a split and decoded already.
///
/// Decoding the collection again would read all its nested collections again
/// at each level. Instead, the conditions are evaluated on a small array
/// that is a list only when `json_decode()` would return a list. When the
/// union also has another collection, the array is a list only for JSON
/// arrays.
fn described_collection_branches(
    node: &Node,
    nodes: &[Node],
    conditions: &[String],
    context: &Context<'_>,
) -> String {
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
        "if ($nested && $decoded) {".to_owned(),
        format!("    $data = {data};"),
    ];
    for (n, condition) in nodes.iter().zip(conditions) {
        let value = if can_be_decoded_with_json_decode(n, false) {
            value_format(
                n,
                &format!("\\{DECODER}::decodeStream($stream, $offset, $length)"),
            )
        } else {
            format!(
                "{}($stream, $offset, $length{})",
                context.provider_accessor(n),
                if context.is_cyclic(n) {
                    ", $nested, true"
                } else {
                    ""
                }
            )
        };
        lines.push(format!("    if ({condition}) {{"));
        lines.push(format!("        return {value};"));
        lines.push("    }".to_owned());
    }
    lines.push(format!("    {};", unexpected_value_throw(node, "$data")));
    lines.push("}".to_owned());
    lines.iter().map(|code| line(code, context)).collect()
}

/// The body of a backed enum's provider.
fn enum_body(class: &str, value: &str, context: &Context<'_>) -> String {
    let exported_class = var_export_string(class);
    [
        format!("    $data = {value};"),
        "    try {".to_owned(),
        format!("        $value = \\{class}::tryFrom($data);"),
        "    } catch (\\TypeError) {".to_owned(),
        format!("        {};", unexpected_value_throw_for(class, "$data")),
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
            ..Context::default()
        };
        if decode_from_stream {
            context.object_nodes = collect_object_nodes(data_model);
            context.cyclic_nodes = self.collect_cyclic_nodes(data_model, &context.object_nodes);
        }
        let providers = self.generate_providers(data_model, decode_from_stream, &mut context)?;
        context.indentation_level = 0;
        let doc_type = data_model.get_type().to_string().replace("*/", "*\\/");
        let accessor = if decode_from_stream {
            format!("\\{DECODER}::decodeStream($stream, 0, null)")
        } else {
            format!("\\{DECODER}::decodeString((string) $string)")
        };
        let value = if can_be_decoded_with_json_decode(data_model, !decode_from_stream) {
            float_cast(data_model, null_guard(data_model, &accessor, None))
        } else if decode_from_stream {
            format!(
                "$providers[{}]($stream, 0, null{})",
                exported_identifier(data_model),
                context.nested_arguments(false, data_model)
            )
        } else {
            format!(
                "$providers[{}]({accessor})",
                exported_identifier(data_model)
            )
        };
        let parameters = if decode_from_stream {
            format!(
                "mixed $stream, \\{CONTAINER} $transformers, \\{LAZY_INSTANTIATOR} $instantiator"
            )
        } else {
            format!("string|\\Stringable $string, \\{CONTAINER} $transformers")
        };
        let mut php = String::new();
        for code in [
            "<?php",
            "",
            "declare(strict_types=1);",
            "",
            "/**",
            &format!(" * @return {doc_type}"),
            " */",
            &format!("return static function ({parameters}, array $options): mixed {{"),
        ] {
            php.push_str(&line(code, &context));
        }
        php.push_str(&providers);
        php.push_str(&line(&format!("    return {value};"), &context));
        php.push_str(&line("};", &context));
        Ok(php)
    }

    /// `collectCyclicNodes($dataModel, $objectNodes)`.
    pub(crate) fn collect_cyclic_nodes(
        &self,
        data_model: &Node,
        object_nodes: &ObjectNodes<'_>,
    ) -> HashSet<String> {
        let mut children: HashMap<String, Vec<String>> = HashMap::new();
        let mut pending = vec![data_model];
        while let Some(node) = pending.pop() {
            let identifier = node.identifier();
            if children.contains_key(&identifier) {
                continue;
            }
            let nodes = self.stream_child_nodes(node, object_nodes);
            children.insert(identifier, nodes.iter().map(|n| n.identifier()).collect());
            pending.extend(nodes);
        }
        let contains_itself = |identifier: &String| {
            let mut visited = HashSet::new();
            let mut pending: Vec<&String> = children[identifier].iter().collect();
            while let Some(child) = pending.pop() {
                if child == identifier {
                    return true;
                }
                if visited.insert(child) {
                    pending.extend(&children[child]);
                }
            }
            false
        };
        children
            .keys()
            .filter(|identifier| contains_itself(identifier))
            .cloned()
            .collect()
    }

    /// `getStreamChildNodes($node, $objectNodes)`: the nodes whose stream
    /// providers are called by the stream provider of the given node.
    fn stream_child_nodes<'n>(
        &self,
        node: &'n Node,
        object_nodes: &ObjectNodes<'n>,
    ) -> Vec<&'n Node> {
        match node {
            Node::Composite(nodes) => nodes.iter().collect(),
            // items that are read at once fall back to their stream provider
            // when they cannot be decoded
            Node::Collection { item, .. } => vec![item],
            Node::Object { .. } if !self.is_value_object(node) => {
                object_properties(node, object_nodes)
                    .iter()
                    .map(|(_, property)| &property.value)
                    .collect()
            }
            Node::Object { .. } | Node::Scalar(_) | Node::BackedEnum(_) => Vec::new(),
        }
    }

    /// Whether an object node is read by a value object transformer.
    fn is_value_object(&self, node: &Node) -> bool {
        self.value_object_transformer_id(&class_name(node))
            .is_some()
    }

    /// `isStructured($node)`.
    pub(crate) fn is_structured(&self, node: &Node) -> bool {
        match node {
            Node::Composite(nodes) => nodes.iter().any(|n| self.is_structured(n)),
            Node::Collection { .. } => true,
            Node::Object { .. } => !self.is_value_object(node),
            Node::Scalar(_) | Node::BackedEnum(_) => false,
        }
    }

    /// `canBeReadAtOnce($node, $objectNodes)`.
    pub(crate) fn can_be_read_at_once(&self, node: &Node, object_nodes: &ObjectNodes<'_>) -> bool {
        self.can_be_read_at_once_visiting(node, object_nodes, &mut HashSet::new())
    }

    fn can_be_read_at_once_visiting(
        &self,
        node: &Node,
        object_nodes: &ObjectNodes<'_>,
        visited: &mut HashSet<String>,
    ) -> bool {
        match node {
            Node::Collection { ty, item } => {
                identified_by(ty, TypeIdentifier::Array)
                    && self.can_be_read_at_once_visiting(item, object_nodes, visited)
            }
            Node::Composite(nodes) => nodes
                .iter()
                .all(|n| self.can_be_read_at_once_visiting(n, object_nodes, visited)),
            Node::Scalar(ty) => ![
                TypeIdentifier::Mixed,
                TypeIdentifier::Array,
                TypeIdentifier::Iterable,
                TypeIdentifier::Object,
            ]
            .into_iter()
            .any(|identifier| identified_by(ty, identifier)),
            Node::BackedEnum(_) => true,
            Node::Object { .. } => {
                if visited.contains(&node.identifier()) || self.is_value_object(node) {
                    return true;
                }
                visited.insert(node.identifier());
                object_properties(node, object_nodes)
                    .iter()
                    .all(|(_, property)| {
                        self.can_be_read_at_once_visiting(&property.value, object_nodes, visited)
                    })
            }
        }
    }

    /// `generateProviders($node, $decodeFromStream, $context)`.
    fn generate_providers<'n>(
        &self,
        node: &'n Node,
        decode_from_stream: bool,
        context: &mut Context<'n>,
    ) -> Result<String> {
        let node = if matches!(node, Node::Object { mock: true, .. }) {
            let Some(node) = context.object_nodes.get(&node.identifier()) else {
                return Ok(String::new());
            };
            *node
        } else {
            node
        };
        let accessor = context.provider_accessor(node);
        if !context.providers.insert(accessor.clone()) {
            return Ok(String::new());
        }
        let source = Source {
            stream: decode_from_stream,
            denormalize: context.denormalize,
        };
        if can_be_decoded_with_json_decode(node, source.keeps_decoded_collections()) {
            return Ok(String::new());
        }
        match node {
            Node::Scalar(_) | Node::BackedEnum(_) => {
                let data = if decode_from_stream {
                    format!("\\{DECODER}::decodeStream($stream, $offset, $length)")
                } else {
                    "$data".to_owned()
                };
                let mut php = line(
                    &format!("{accessor} = static function ({}) {{", source.arguments()),
                    context,
                );
                let value = null_guard(node, &data, None);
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
                self.generate_composite_provider(node, nodes, source, context)
            }
            Node::Collection { item, .. } => {
                self.generate_collection_provider(node, item, source, context)
            }
            Node::Object { properties, .. } => {
                self.generate_object_provider(node, properties, source, context)
            }
        }
    }

    /// The `CompositeNode` branch of `generateProviders()`.
    fn generate_composite_provider<'n>(
        &self,
        node: &Node,
        nodes: &'n [Node],
        source: Source,
        context: &mut Context<'n>,
    ) -> Result<String> {
        let keep_decoded_collections = source.keeps_decoded_collections();
        let mut php = String::new();
        for n in nodes {
            if !can_be_decoded_with_json_decode(n, keep_decoded_collections) {
                php.push_str(&self.generate_providers(n, source.stream, context)?);
            }
        }
        let arguments = source.arguments();
        let cyclic = source.stream && context.is_cyclic(node);
        php.push_str(&line(
            &format!(
                "{} = static function ({arguments}{}) use ({}) {{",
                context.provider_accessor(node),
                cyclic_parameters(cyclic),
                source.uses()
            ),
            context,
        ));
        context.indentation_level += 1;
        let conditions = self.composite_conditions(nodes, context.denormalize)?;
        let needs_float_cast = needs_float_cast(node);
        let check_json_lists = source.stream && has_list_and_other_collection(nodes);
        if cyclic {
            php.push_str(&described_collection_branches(
                node,
                nodes,
                &conditions,
                context,
            ));
        }
        if source.stream {
            php.push_str(&line(
                &format!("$data = \\{DECODER}::decodeStream($stream, $offset, $length);"),
                context,
            ));
        }
        let mut empty_value = None;
        for (n, condition) in nodes.iter().zip(&conditions) {
            let mut value = if can_be_decoded_with_json_decode(n, keep_decoded_collections) {
                value_format(n, "$data")
            } else {
                let nested = match (source.stream && context.is_cyclic(n), cyclic) {
                    (false, _) => "",
                    (true, true) => ", $nested, true",
                    (true, false) => ", [], true",
                };
                format!("{}({arguments}{nested})", context.provider_accessor(n))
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
            if condition == IS_OBJECT && empty_value.is_none() {
                empty_value = Some(value.clone());
            }
            php.push_str(&line(&format!("if ({condition}) {{"), context));
            php.push_str(&line(&format!("    return {value};"), context));
            php.push_str(&line("}", context));
        }
        if let Some(value) = empty_value {
            php.push_str(&line("if ([] === $data) {", context));
            php.push_str(&line(&format!("    return {value};"), context));
            php.push_str(&line("}", context));
        }
        php.push_str(&line(
            &format!("{};", unexpected_value_throw(node, "$data")),
            context,
        ));
        context.indentation_level -= 1;
        php.push_str(&line("};", context));
        Ok(php)
    }

    /// The condition of each node of a union, on `$data`.
    pub(crate) fn composite_conditions(
        &self,
        nodes: &[Node],
        denormalize: bool,
    ) -> Result<Vec<String>> {
        nodes
            .iter()
            .map(|n| self.composite_node_item_condition(n, "$data", denormalize))
            .collect()
    }

    /// The `CollectionNode` branch of `generateProviders()`.
    fn generate_collection_provider<'n>(
        &self,
        node: &Node,
        item: &'n Node,
        source: Source,
        context: &mut Context<'n>,
    ) -> Result<String> {
        let accessor = context.provider_accessor(node);
        let read_at_once = source.stream
            && self.is_structured(item)
            && self.can_be_read_at_once(item, &context.object_nodes);
        let uses = format!(
            "{}{}",
            source.uses(),
            if read_at_once { ", &$readers" } else { "" }
        );
        let cyclic = source.stream && context.is_cyclic(node);
        let mut php = line(
            &format!(
                "{accessor} = static function ({}{}) use ({uses}) {{",
                source.arguments(),
                cyclic_parameters(cyclic)
            ),
            context,
        );
        context.indentation_level += 1;
        php.push_str(&Self::collection_guard(node, source, cyclic, context));
        let item_php = collection_item(item, source, read_at_once, cyclic, context);
        if identified_by(&node.get_type(), TypeIdentifier::Array) {
            for code in [
                "$collection = [];",
                "foreach ($data as $k => $v) {",
                &format!("    $collection[$k] = {item_php};"),
                "}",
                "return $collection;",
            ] {
                php.push_str(&line(code, context));
            }
        } else {
            let arguments = match (source.stream, cyclic) {
                (true, true) => "$stream, $data, $decoded",
                (true, false) => "$stream, $data",
                (false, _) => "$data",
            };
            for code in [
                &format!("$iterable = static function ({arguments}) use ({uses}) {{"),
                "    foreach ($data as $k => $v) {",
                &format!("        yield $k => {item_php};"),
                "    }",
                "};",
                &format!("return $iterable({arguments});"),
            ] {
                php.push_str(&line(code, context));
            }
        }
        context.indentation_level -= 1;
        php.push_str(&line("};", context));
        if !can_be_decoded_with_json_decode(item, source.keeps_decoded_collections()) {
            let denormalize = context.denormalize;
            context.denormalize |= read_at_once;
            let providers = self.generate_providers(item, source.stream && !read_at_once, context);
            context.denormalize = denormalize;
            php.push_str(&providers?);
        }
        if read_at_once {
            php.push_str(&self.generate_validators(item, context)?);
            php.push_str(&self.generate_eager_reader(item, context)?);
        }
        Ok(php)
    }

    /// The split or the check of a collection's data.
    fn collection_guard(
        node: &Node,
        source: Source,
        cyclic: bool,
        context: &Context<'_>,
    ) -> String {
        let ty = node.get_type();
        if source.stream {
            let mut php = line(
                &format!(
                    "$data = \\{SPLITTER}::{}($stream, $offset, $length{});",
                    SplitMethod::of(&ty).name(),
                    if cyclic { ", $nested" } else { "" }
                ),
                context,
            );
            php.push_str(&type_guard(node, true, context));
            return php;
        }
        if !source.denormalize {
            return type_guard(node, false, context);
        }
        let or_empty = match SplitMethod::of(&ty) {
            SplitMethod::Dict => " && [] !== $data",
            SplitMethod::List | SplitMethod::Collection => "",
        };
        [
            format!(
                "if (!({}){or_empty}) {{",
                collection_condition(&ty, "$data")
            ),
            format!("    {};", unexpected_value_throw(node, "$data")),
            "}".to_owned(),
        ]
        .iter()
        .map(|code| line(code, context))
        .collect()
    }

    /// `generateEagerReader($node, $context)`.
    fn generate_eager_reader<'n>(
        &self,
        node: &'n Node,
        context: &mut Context<'n>,
    ) -> Result<String> {
        if !context.readers.insert(node.identifier()) {
            return Ok(String::new());
        }
        let identifier = exported_identifier(node);
        let nested = cyclic_parameters(context.is_cyclic(node));
        let mut php: String = [
            format!("$readers[{identifier}] = static function ($stream, $offset, $length{nested}) use (&$providers, &$denormalizers, &$validators) {{"),
            "    try {".to_owned(),
            format!("        $data = \\{DECODER}::decodeStream($stream, $offset, $length, false);"),
            format!("    }} catch (\\{INVALID_STREAM} $e) {{"),
            "        if (\\JSON_ERROR_INVALID_PROPERTY_NAME !== $e->getPrevious()?->getCode()) {".to_owned(),
            "            throw $e;".to_owned(),
            "        }".to_owned(),
            format!("        return $providers[{identifier}]($stream, $offset, $length{nested});"),
            "    }".to_owned(),
            // duplicated keys are tolerated inside the values of unmapped
            // keys, so the validators decide
            format!("    if (\\{DECODER}::hasDuplicateKeys($stream, $offset, $length, $data)) {{"),
            format!("        $validators[{identifier}]($stream, $offset, $length, $data, []);"),
            "    }".to_owned(),
            format!("    return $denormalizers[{identifier}]($data);"),
            "};".to_owned(),
        ]
        .iter()
        .map(|code| line(code, context))
        .collect();
        php.push_str(&self.generate_providers(node, true, context)?);
        Ok(php)
    }

    /// `generateValidators($node, $context)`.
    fn generate_validators<'n>(&self, node: &'n Node, context: &mut Context<'n>) -> Result<String> {
        let node = object_node(node, &context.object_nodes);
        if !self.is_structured(node) || !context.validators.insert(node.identifier()) {
            return Ok(String::new());
        }
        let validator = |n: &Node| format!("$validators[{}]", exported_identifier(n));
        // $nested is what splitting the parent value returned about the
        // value, so that splitting the value skips the nested collections
        // read already
        let mut php = line(
            &format!(
                "{} = static function ($stream, $offset, $length, $data, $nested) use (&$validators) {{",
                validator(node)
            ),
            context,
        );
        context.indentation_level += 1;
        let mut children = Vec::new();
        let mut lines = Vec::new();
        // for a duplicated key, $data is the last value while the splits
        // read the first value, which can be null: the split then returns
        // null, and the split of the parent value rejects the key just after
        match node {
            Node::Composite(nodes) => {
                // unstructured nodes hold no keys, and as structured nodes
                // conditions may overlap, the first match wins
                for child in nodes.iter().filter(|n| self.is_structured(n)) {
                    let condition = self.composite_node_item_condition(child, "$data", true)?;
                    lines.push(format!("if ({condition}) {{"));
                    lines.push(format!(
                        "    {}($stream, $offset, $length, $data, $nested);",
                        validator(child)
                    ));
                    lines.push("    return;".to_owned());
                    lines.push("}".to_owned());
                    children.push(child);
                }
            }
            Node::Collection { ty, item } => {
                lines.push(format!("if ({}) {{", collection_condition(ty, "$data")));
                lines.push(format!(
                    "    foreach (\\{SPLITTER}::{}($stream, $offset, $length, $nested) ?? [] as $k => $v) {{",
                    SplitMethod::of(ty).name()
                ));
                if self.is_structured(item) {
                    // json_decode() keeps the last value of a duplicated
                    // key, so the keys of the first value can be missing
                    lines.push(format!(
                        "        {}($stream, $v[0], $v[1], \\is_array($data) ? ($data[$k] ?? null) : ($data->{{$k}} ?? null), $v[2]);",
                        validator(item)
                    ));
                }
                lines.push("    }".to_owned());
                lines.push("}".to_owned());
                children.push(item);
            }
            Node::Object { properties, .. } => {
                lines.push("if ($data instanceof \\stdClass) {".to_owned());
                lines.push(format!(
                    "    foreach (\\{SPLITTER}::splitDict($stream, $offset, $length, $nested) ?? [] as $k => $v) {{"
                ));
                let structured: Vec<_> = properties
                    .iter()
                    .filter(|(_, property)| self.is_structured(&property.value))
                    .collect();
                if !structured.is_empty() {
                    lines.push("        match ($k) {".to_owned());
                    for (name, property) in structured {
                        lines.push(format!(
                            "            {} => {}($stream, $v[0], $v[1], $data->{{$k}} ?? null, $v[2]),",
                            var_export_key_string(name),
                            validator(&property.value)
                        ));
                        children.push(&property.value);
                    }
                    lines.push("            default => null,".to_owned());
                    lines.push("        };".to_owned());
                }
                lines.push("    }".to_owned());
                lines.push("}".to_owned());
            }
            Node::Scalar(_) | Node::BackedEnum(_) => {}
        }
        for code in &lines {
            php.push_str(&line(code, context));
        }
        context.indentation_level -= 1;
        php.push_str(&line("};", context));
        for child in children {
            php.push_str(&self.generate_validators(child, context)?);
        }
        Ok(php)
    }

    /// The `ObjectNode` branch of `generateProviders()`.
    fn generate_object_provider<'n>(
        &self,
        node: &Node,
        properties: &'n [(Key, Property)],
        source: Source,
        context: &mut Context<'n>,
    ) -> Result<String> {
        let class = class_name(node);
        let cyclic = source.stream && context.is_cyclic(node);
        let mut php = line(
            &format!(
                "{} = static function ({}{}) use ({}) {{",
                context.provider_accessor(node),
                source.arguments(),
                cyclic_parameters(cyclic),
                source.uses()
            ),
            context,
        );
        context.indentation_level += 1;
        if let Some(id) = self.value_object_transformer_id(&class) {
            let data = if source.stream {
                format!("\\{DECODER}::decodeStream($stream, $offset, $length)")
            } else {
                "$data".to_owned()
            };
            php.push_str(&line(
                &format!("$data = {};", null_guard(node, &data, None)),
                context,
            ));
            php.push_str(&line(
                &format!(
                    "return $transformers->get({})->reverseTransform({}, $options);",
                    var_export_string(&id),
                    checked_scalar_value(node, "$data")
                ),
                context,
            ));
            context.indentation_level -= 1;
            php.push_str(&line("};", context));
            return Ok(php);
        }
        if source.stream {
            php.push_str(&line(
                &format!(
                    "$data = \\{SPLITTER}::splitDict($stream, $offset, $length{});",
                    if cyclic { ", $nested" } else { "" }
                ),
                context,
            ));
            php.push_str(&type_guard(node, true, context));
            php.push_str(&Self::object_stream_body(
                node, properties, cyclic, context,
            )?);
        } else {
            if source.denormalize {
                for code in [
                    "if (!$data instanceof \\stdClass && [] !== $data) {",
                    &format!("    {};", unexpected_value_throw(node, "$data")),
                    "}",
                    "$data = (array) $data;",
                ] {
                    php.push_str(&line(code, context));
                }
            } else {
                php.push_str(&type_guard(node, false, context));
            }
            php.push_str(&Self::object_body(&class, properties, source, context)?);
        }
        context.indentation_level -= 1;
        php.push_str(&line("};", context));
        for (_, property) in properties {
            if !can_be_decoded_with_json_decode(&property.value, source.keeps_decoded_collections())
            {
                php.push_str(&self.generate_providers(&property.value, source.stream, context)?);
            }
        }
        Ok(php)
    }

    /// The stream reader's object provider body: a lazy ghost.
    fn object_stream_body(
        node: &Node,
        properties: &[(Key, Property)],
        cyclic: bool,
        context: &Context<'_>,
    ) -> Result<String> {
        let class = class_name(node);
        let mut php: String = [
            &format!(
                "return $instantiator->instantiate(\\{class}::class, static function ($object) use ($stream, $data{}, $options, $transformers, $instantiator, &$providers) {{",
                if cyclic { ", $decoded" } else { "" }
            ),
            "    $properties = [];",
            "    foreach ($data as $k => $v) {",
            "        match ($k) {",
        ]
        .iter()
        .map(|code| line(code, context))
        .collect();
        for (streamed_name, property) in properties {
            let subject = format!("{class}::${}", property.name);
            let provider_php = format!(
                "{}($stream, $v[0], $v[1]{})",
                context.provider_accessor(&property.value),
                context.nested_arguments(cyclic, &property.value)
            );
            let property_value_php = if can_be_decoded_with_json_decode(&property.value, false) {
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
            // numeric streamed names are int array keys, while split dict
            // keys are strings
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
            &format!("            default => \\{DECODER}::validateStream($stream, $v[0], $v[1]),"),
            "        };",
            "    }",
            "    foreach ($properties as $name => $value) {",
            "        try {",
            "            $object->{$name} = $value;",
            "        } catch (\\TypeError $e) {",
            &format!("            throw new \\{UNEXPECTED_VALUE}($e->getMessage(), 0, $e);"),
            "        }",
            "    }",
            "});",
        ] {
            php.push_str(&line(code, context));
        }
        Ok(php)
    }

    /// The body of an object provider that reads decoded data: a new
    /// object.
    fn object_body(
        class: &str,
        properties: &[(Key, Property)],
        source: Source,
        context: &Context<'_>,
    ) -> Result<String> {
        let mut php = line(
            &if source.denormalize {
                format!(
                    "$object = (new \\ReflectionClass(\\{class}::class))->newInstanceWithoutConstructor();"
                )
            } else {
                format!("$object = new \\{class}();")
            },
            context,
        );
        for (streamed_name, property) in properties {
            let quoted_streamed_name = var_export_key(streamed_name);
            let value_php = null_guard(
                &property.value,
                &format!("$data[{quoted_streamed_name}]"),
                Some(&format!("{class}::${}", property.name)),
            );
            let property_value_php = if !can_be_decoded_with_json_decode(
                &property.value,
                source.keeps_decoded_collections(),
            ) {
                format!(
                    "{}({value_php})",
                    context.provider_accessor(&property.value)
                )
            } else if source.denormalize {
                checked_scalar_value(&property.value, &value_php)
            } else {
                value_php
            };
            for code in [
                &format!("if (\\array_key_exists({quoted_streamed_name}, $data)) {{"),
                &format!(
                    "    $value = {};",
                    property.accessor(&property_value_php, class)?
                ),
                "    try {",
                &format!(
                    "        $object->{{{}}} = $value;",
                    var_export_string(&property.name)
                ),
                "    } catch (\\TypeError $e) {",
                &format!("        throw new \\{UNEXPECTED_VALUE}($e->getMessage(), 0, $e);"),
                "    }",
                "}",
            ] {
                php.push_str(&line(code, context));
            }
        }
        php.push_str(&line("return $object;", context));
        Ok(php)
    }

    /// `generateCompositeNodeItemCondition($node, $accessor, $denormalize)`.
    fn composite_node_item_condition(
        &self,
        node: &Node,
        accessor: &str,
        denormalize: bool,
    ) -> Result<String> {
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
            return Ok(if denormalize {
                collection_condition(&ty, accessor)
            } else if is_list {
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
            ty if identified_by(ty, TypeIdentifier::Object) => Ok(if denormalize {
                format!("{accessor} instanceof \\stdClass")
            } else {
                format!("\\is_array({accessor})")
            }),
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
