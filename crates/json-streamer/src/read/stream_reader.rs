//! The stream reader of a read data model, run in Rust: what the PHP file
//! of `StreamReaderGenerator` does with a string or a stream, step by
//! step as `Read/PhpGenerator.php` writes it (the same providers, guards,
//! messages and instantiators).
//!
//! A collection whose type is not `array` is a `\Generator` in PHP; here
//! its entries are read at once ([`Generator`]).
//!
//! Upstream: symfony/json-streamer StreamReaderInterface.php

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use php2rs_compatibility_tools::value::json::JsonError;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_php_call_stack::with_room;
use symfony_type_info::{Identifier, Type, TypeIdentifier};

use crate::data_model::read::{Node, Property};
use crate::exception::Previous;
use crate::mapping::ValueTransformerRef;
use crate::read::php_generator::{
    IS_OBJECT, PhpGenerator, SplitMethod, can_be_decoded_with_json_decode, collect_object_nodes,
    collection_is_list, enum_needs_try_from, has_list_and_other_collection, needs_float_cast,
};
use crate::read::splitter::{self, Boundaries, Nested};
use crate::read::{LazyInstantiator, decoder, lazy_instantiator, type_check};
use crate::stream::Stream;
use crate::transformers::{Transformer, Transformers, ValueObjectTransformerIds};
use crate::{Error, Result};

/// `$providers`, `$denormalizers`, `$readers` and `$validators`: the node of
/// each, by identifier, as `generateProviders()` declares them (the first
/// node of an identifier; a mock stands for the real one).
struct Providers(HashMap<String, Node>);

impl Providers {
    fn of(data_model: &Node) -> Self {
        let mut providers = Self(HashMap::new());
        providers.declare(data_model);
        providers
    }

    fn declare(&mut self, node: &Node) {
        if matches!(node, Node::Object { mock: true, .. }) {
            return;
        }
        let identifier = node.identifier();
        if self.0.contains_key(&identifier) {
            return;
        }
        self.0.insert(identifier, node.clone());
        match node {
            Node::Scalar(_) | Node::BackedEnum(_) => {}
            Node::Composite(nodes) => nodes.iter().for_each(|n| self.declare(n)),
            Node::Collection { item, .. } => self.declare(item),
            Node::Object { properties, .. } => {
                for (_, property) in properties {
                    self.declare(&property.value);
                }
            }
        }
    }

    /// The node whose provider `$providers[$node's identifier]` is.
    fn resolve<'a>(&'a self, node: &'a Node) -> &'a Node {
        self.0.get(&node.identifier()).unwrap_or(node)
    }
}

/// A collection read as a `\Generator`: its entries.
#[derive(Debug, Clone)]
pub struct Generator(Vec<(Value, Value)>);

impl PhpObject for Generator {
    fn class(&self) -> &'static str {
        "Generator"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        ["Generator", "Iterator", "Traversable"]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn traverse(&self) -> Option<std::result::Result<Vec<(Value, Value)>, Thrown>> {
        Some(Ok(self.0.clone()))
    }
}

fn identified_by(ty: &Type, identifier: TypeIdentifier) -> bool {
    ty.is_identified_by(&[Identifier::from(identifier)])
}

/// The class name of an object or backed enum node.
fn class_name(node: &Node) -> String {
    match node.get_type() {
        Type::Object(o) => o.get_class_name().to_owned(),
        Type::Enum(e) => e.get_class_name().to_owned(),
        Type::BackedEnum(e) => e.get_class_name().to_owned(),
        other => other.to_string(),
    }
}

/// `get_debug_type($value)`.
fn debug_type(value: &Value) -> String {
    value.debug_type()
}

/// `throw new UnexpectedValueException(sprintf('Unexpected "%s" value
/// for "%s".', get_debug_type($data), $identifier))`.
fn unexpected_value(data: &Value, node: &Node) -> Error {
    Error::unexpected_value(format!(
        "Unexpected \"{}\" value for \"{}\".",
        debug_type(data),
        node.identifier()
    ))
}

/// `generateUnexpectedNullThrow($subject)`.
fn unexpected_null(subject: &str) -> Error {
    Error::unexpected_value(format!("Unexpected \"null\" value for \"{subject}\"."))
}

/// `generateNullGuard($node, $accessor, $subject)`, run.
fn null_guard(node: &Node, value: Value, subject: Option<&str>) -> Result<Value> {
    if node.get_type().is_nullable() || !matches!(value, Value::Null) {
        return Ok(value);
    }
    Err(unexpected_null(
        &subject.map_or_else(|| node.identifier(), str::to_owned),
    ))
}

/// `(object) $value`.
fn to_object(value: Value) -> Value {
    match value {
        Value::Object(_) => value,
        Value::Array(array) => php2rs_compatibility_tools::value::object::StdClass::object(array),
        Value::Null => php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new()),
        other => {
            let mut properties = PhpArray::new();
            properties.insert("scalar", other);
            php2rs_compatibility_tools::value::object::StdClass::object(properties)
        }
    }
}

/// `generateValueFormat($node, $accessor)`, run.
fn value_format(node: &Node, value: Value) -> Value {
    match node {
        Node::Scalar(ty) if identified_by(ty, TypeIdentifier::Null) => Value::Null,
        Node::Scalar(ty) if identified_by(ty, TypeIdentifier::Object) => to_object(value),
        _ => value,
    }
}

/// `generateFloatCast($node, $accessor)`, run.
#[expect(
    clippy::cast_precision_loss,
    reason = "PHP's (float) cast of an int rounds the same way"
)]
fn float_cast(node: &Node, value: Value) -> Value {
    match value {
        Value::Int(i) if needs_float_cast(node) => Value::Float(i as f64),
        other => other,
    }
}

/// What `$enum::tryFrom($data)` gives in strict mode.
enum TryFrom {
    Case(Value),
    NoCase,
    /// The value is not of the backing type: a `\TypeError`.
    WrongType,
}

/// `$enum::tryFrom($data)`.
fn try_from(node: &Node, value: &Value) -> TryFrom {
    let class = class_name(node);
    // The enum decides, not the backing type of the node, which can be
    // given apart.
    let backing = symfony_php_classes::enum_cases(&class).and_then(|cases| {
        cases
            .first()?
            .properties()
            .get(&Key::from("value"))
            .cloned()
    });
    let of_backing_type = match backing {
        Some(Value::Int(_)) => matches!(value, Value::Int(_)),
        Some(_) => matches!(value, Value::String(_)),
        None => false,
    };
    if !of_backing_type {
        return TryFrom::WrongType;
    }
    symfony_php_classes::enum_from(&class, value)
        .map_or(TryFrom::NoCase, |case| TryFrom::Case(Value::Object(case)))
}

/// The provider of a scalar or of a backed enum, run.
fn provide_value(node: &Node, data: Value) -> Result<Value> {
    let data = null_guard(node, data, None)?;
    if !matches!(node, Node::BackedEnum(_)) {
        return Ok(value_format(node, data));
    }
    let class = class_name(node);
    match try_from(node, &data) {
        TryFrom::WrongType => Err(Error::unexpected_value(format!(
            "Unexpected \"{}\" value for \"{class}\".",
            debug_type(&data)
        ))),
        TryFrom::Case(case) => Ok(case),
        TryFrom::NoCase => {
            let data = match &data {
                Value::String(s) => s.to_string_lossy().into_owned(),
                Value::Int(i) => i.to_string(),
                other => debug_type(other),
            };
            Err(Error::unexpected_value(format!(
                "\"{data}\" is not a valid backing value for \"{class}\"."
            )))
        }
    }
}

/// `\is_<type>($value)`.
fn is_builtin(identifier: TypeIdentifier, value: &Value) -> bool {
    match identifier {
        TypeIdentifier::Int => matches!(value, Value::Int(_)),
        TypeIdentifier::Float => matches!(value, Value::Float(_)),
        TypeIdentifier::String => matches!(value, Value::String(_)),
        TypeIdentifier::Bool => matches!(value, Value::Bool(_)),
        // a decoded JSON value is never a `\Traversable`
        TypeIdentifier::Array | TypeIdentifier::Iterable => matches!(value, Value::Array(_)),
        TypeIdentifier::Object => matches!(value, Value::Object(_)),
        TypeIdentifier::Callable => symfony_php_classes::is_callable(value),
        _ => false,
    }
}

/// The branch of a union's provider: its value, or the node that reads it.
enum Branch<'a> {
    Value(Value),
    Node(&'a Node),
}

/// `try { $object->{$name} = $value; } catch (\TypeError $e) { throw new
/// UnexpectedValueException($e->getMessage(), 0, $e); }`, from a file with
/// `declare(strict_types=1)`: no scalar is converted.
fn write_property(
    object: &php2rs_compatibility_tools::value::Object,
    name: &str,
    value: Value,
) -> Result<()> {
    php2rs_compatibility_tools::value::reflection::engine::write_property_strict(
        object, name, value,
    )
    .map_err(|thrown| {
        if thrown.class == "TypeError" {
            Error::unexpected_value(thrown.message.to_string_lossy().into_owned())
                .with_previous(Previous::Thrown(thrown))
        } else {
            Error::php(thrown)
        }
    })
}

/// `generateCheckedScalarValue($node, $accessor)`, run.
fn checked_scalar_value(node: &Node, value: Value) -> Result<Value> {
    if matches!(value, Value::Array(_) | Value::Object(_)) {
        return Err(unexpected_value(&value, node));
    }
    Ok(value_format(node, value))
}

/// `generateCollectionCondition($type, $accessor)`, run.
fn collection_condition(ty: &Type, value: &Value) -> bool {
    match SplitMethod::of(ty) {
        SplitMethod::List => matches!(value, Value::Array(_)),
        SplitMethod::Dict => matches!(value, Value::Object(_)),
        SplitMethod::Collection => matches!(value, Value::Array(_) | Value::Object(_)),
    }
}

/// `[] === $value`.
fn is_empty(value: &Value) -> bool {
    matches!(value, Value::Array(array) if array.is_empty())
}

/// The entries of a decoded JSON list or object.
fn entries(value: &Value) -> Option<PhpArray> {
    match value {
        Value::Array(array) => Some(array.clone()),
        Value::Object(object) => Some(object.properties()),
        _ => None,
    }
}

/// `$data->{$k} ?? null`, or `$data[$k] ?? null`.
fn entry(value: &Value, key: &Value) -> Value {
    let key = match key {
        Value::Int(i) => Key::Int(*i),
        Value::String(s) => Key::from(s.clone()),
        _ => return Value::Null,
    };
    entries(value)
        .and_then(|entries| entries.get(&key).cloned())
        .unwrap_or(Value::Null)
}

/// A part of a stream, with what is known of it.
#[derive(Clone, Copy)]
struct Part<'a> {
    stream: &'a Stream,
    offset: usize,
    length: Option<usize>,
    /// `$nested`: what splitting the parent value returned about the value.
    nested: &'a Nested,
    /// `$decoded`: whether the value was decoded, thus validated, already.
    decoded: bool,
}

/// The running reader: what the generated closures `use`.
#[derive(Clone)]
pub(crate) struct StreamReader {
    providers: Arc<Providers>,
    cyclic_nodes: Arc<HashSet<String>>,
    /// The collections of a stream whose items are read at once.
    eager_collections: Arc<HashSet<String>>,
    transformers: Arc<dyn Transformers>,
    ids: Arc<ValueObjectTransformerIds>,
    options: Arc<PhpArray>,
}

impl StreamReader {
    pub(crate) fn new(
        data_model: &Node,
        decode_from_stream: bool,
        transformers: Arc<dyn Transformers>,
        ids: Arc<ValueObjectTransformerIds>,
        options: PhpArray,
    ) -> Self {
        let providers = Providers::of(data_model);
        let (cyclic_nodes, eager_collections) = if decode_from_stream {
            let generator = PhpGenerator::new(&*transformers, &ids);
            let object_nodes = collect_object_nodes(data_model);
            let cyclic_nodes = generator.collect_cyclic_nodes(data_model, &object_nodes);
            let eager_collections = providers
                .0
                .iter()
                .filter(|(_, node)| {
                    matches!(node, Node::Collection { item, .. }
                        if generator.is_structured(item)
                            && generator.can_be_read_at_once(item, &object_nodes))
                })
                .map(|(identifier, _)| identifier.clone())
                .collect();
            (cyclic_nodes, eager_collections)
        } else {
            (HashSet::new(), HashSet::new())
        };
        Self {
            providers: Arc::new(providers),
            cyclic_nodes: Arc::new(cyclic_nodes),
            eager_collections: Arc::new(eager_collections),
            transformers,
            ids,
            options: Arc::new(options),
        }
    }

    fn generator(&self) -> PhpGenerator<'_> {
        PhpGenerator::new(&*self.transformers, &self.ids)
    }

    fn value_object_transformer_id(&self, class: &str) -> Option<String> {
        self.ids.get(&*self.transformers, class)
    }

    /// The reader of a string: `$reader($string, ...)`.
    pub(crate) fn read_string(&self, data_model: &Node, string: &[u8]) -> Result<Value> {
        let data = decoder::decode_string(string)?;
        if can_be_decoded_with_json_decode(data_model, true) {
            return null_guard(data_model, data, None).map(|data| float_cast(data_model, data));
        }
        self.provide(data_model, data, false)
    }

    /// The reader of a stream: `$reader($stream, ...)`.
    pub(crate) fn read_stream(&self, data_model: &Node, stream: &Stream) -> Result<Value> {
        if can_be_decoded_with_json_decode(data_model, false) {
            let data = decoder::decode_stream(stream, 0, None)?;
            return null_guard(data_model, data, None).map(|data| float_cast(data_model, data));
        }
        self.provide_stream(
            data_model,
            Part {
                stream,
                offset: 0,
                length: None,
                nested: &Nested::default(),
                decoded: false,
            },
        )
    }

    /// `$property['accessor']($value)`, run: the value transformers.
    fn transform(&self, class: &str, property: &Property, mut value: Value) -> Result<Value> {
        for (i, transformer) in property.value_transformers.iter().enumerate() {
            value = match transformer {
                ValueTransformerRef::Service(id) => match self.transformers.get(id) {
                    Some(Transformer::Property(t)) => t.transform(&value, &self.options)?,
                    Some(Transformer::ValueObject(t)) => t.transform(&value, &self.options)?,
                    _ => {
                        return Err(Error::php(Thrown::new(
                            "Error",
                            format!("Call to a member function transform() on {id}"),
                            0,
                        )));
                    }
                },
                ValueTransformerRef::Closure(closure) => {
                    // only the first value transformer gets the decoded JSON
                    // value, which is not checked yet
                    if i == 0
                        && let Some(ty) = closure.first_parameter_type()
                        && type_check::accepts(ty, &value) == Some(false)
                    {
                        return Err(Error::unexpected_value(format!(
                            "Unexpected \"{}\" value for \"{class}::${}\".",
                            debug_type(&value),
                            property.name
                        )));
                    }
                    let mut arguments = vec![value];
                    if closure.is_user_defined() {
                        arguments.push(Value::Array((*self.options).clone()));
                    }
                    closure.call(&arguments).map_err(Error::php)?
                }
            };
        }
        Ok(value)
    }

    /// `$providers[$identifier]($data)`, or `$denormalizers[$identifier]
    /// ($data)` for data that is decoded with objects, run.
    fn provide(&self, node: &Node, data: Value, denormalize: bool) -> Result<Value> {
        with_room(|| self.provide_level(node, data, denormalize))
    }

    /// One level of the nested data.
    fn provide_level(&self, node: &Node, data: Value, denormalize: bool) -> Result<Value> {
        let node = self.providers.resolve(node);
        match node {
            Node::Scalar(_) | Node::BackedEnum(_) => provide_value(node, data),
            Node::Composite(nodes) => {
                match self.composite_branch(node, nodes, &data, denormalize, None)? {
                    Branch::Value(value) => Ok(value),
                    Branch::Node(n) if can_be_decoded_with_json_decode(n, !denormalize) => {
                        Ok(value_format(n, data))
                    }
                    Branch::Node(n) => self.provide(n, data, denormalize),
                }
            }
            Node::Collection { item, ty } => {
                let accepted = if denormalize {
                    collection_condition(ty, &data)
                        || (matches!(SplitMethod::of(ty), SplitMethod::Dict) && is_empty(&data))
                } else {
                    matches!(data, Value::Array(_))
                };
                let (true, Some(array)) = (accepted, entries(&data)) else {
                    return Err(unexpected_value(&data, node));
                };
                let mut entries = Vec::new();
                for (key, value) in array.iter() {
                    let value = value.clone();
                    let value = if !can_be_decoded_with_json_decode(item, !denormalize) {
                        self.provide(item, value, denormalize)?
                    } else if denormalize {
                        float_cast(item, checked_scalar_value(item, value)?)
                    } else {
                        float_cast(item, value_format(item, value))
                    };
                    entries.push((key_value(key), value));
                }
                Ok(collection(node, entries))
            }
            Node::Object { properties, .. } => {
                let class = class_name(node);
                if let Some(id) = self.value_object_transformer_id(&class) {
                    return self.reverse_transform(node, &id, data);
                }
                let array = match &data {
                    Value::Array(array) if !denormalize => array.clone(),
                    Value::Object(object) if denormalize => object.properties(),
                    Value::Array(array) if array.is_empty() => PhpArray::new(),
                    _ => return Err(unexpected_value(&data, node)),
                };
                let object = if denormalize {
                    lazy_instantiator::instance_without_constructor(&class)
                } else {
                    symfony_php_classes::new_instance(&class, &[])
                }
                .map_err(Error::php)?;
                for (streamed_name, property) in properties {
                    let Some(value) = array.get(streamed_name) else {
                        continue;
                    };
                    let value =
                        self.property_value(&class, property, value.clone(), denormalize)?;
                    write_property(&object, &property.name, value)?;
                }
                Ok(Value::Object(object))
            }
        }
    }

    /// The value of a property read from decoded data.
    fn property_value(
        &self,
        class: &str,
        property: &Property,
        value: Value,
        denormalize: bool,
    ) -> Result<Value> {
        let subject = format!("{class}::${}", property.name);
        let mut value = null_guard(&property.value, value, Some(&subject))?;
        if !can_be_decoded_with_json_decode(&property.value, !denormalize) {
            value = self.provide(&property.value, value, denormalize)?;
        } else if denormalize {
            value = checked_scalar_value(&property.value, value)?;
        }
        self.transform(class, property, value)
    }

    /// The provider of a value object, run: its transformer only gets
    /// scalars.
    fn reverse_transform(&self, node: &Node, id: &str, data: Value) -> Result<Value> {
        let data = null_guard(node, data, None)?;
        let data = checked_scalar_value(node, data)?;
        match self.transformers.get(id) {
            Some(Transformer::ValueObject(t)) => t.reverse_transform(&data, &self.options),
            _ => Err(Error::php(Thrown::new(
                "Error",
                format!("Call to undefined method {id}::reverseTransform()"),
                0,
            ))),
        }
    }

    /// The branch of a union's provider that takes `data`; `json_list` tells
    /// whether the JSON value is a list, when a stream is read.
    fn composite_branch<'a>(
        &self,
        node: &Node,
        nodes: &'a [Node],
        data: &Value,
        denormalize: bool,
        json_list: Option<&dyn Fn() -> Result<bool>>,
    ) -> Result<Branch<'a>> {
        let needs_float_cast = needs_float_cast(node);
        let conditions = if nodes.iter().any(|n| matches!(n, Node::BackedEnum(_))) {
            self.generator().composite_conditions(nodes, denormalize)?
        } else {
            Vec::new()
        };
        for (i, n) in nodes.iter().enumerate() {
            // JSON integers are decoded as int
            if let (Node::Scalar(ty), Value::Int(_)) = (n, data)
                && needs_float_cast
                && identified_by(ty, TypeIdentifier::Float)
            {
                return Ok(Branch::Value(float_cast(n, data.clone())));
            }
            if !self.composite_node_item_condition(n, data, denormalize)? {
                continue;
            }
            if matches!(n, Node::BackedEnum(_))
                && enum_needs_try_from(&conditions[i], &conditions, needs_float_cast)
            {
                match try_from(n, data) {
                    TryFrom::Case(case) => return Ok(Branch::Value(case)),
                    TryFrom::NoCase | TryFrom::WrongType => continue,
                }
            }
            if let Some(json_list) = json_list
                && collection_is_list(n) == Some(true)
                && has_list_and_other_collection(nodes)
                && !json_list()?
            {
                continue;
            }
            return Ok(Branch::Node(n));
        }
        if denormalize && is_empty(data) {
            // "json_encode()" writes an empty object as "[]"
            let conditions = self.generator().composite_conditions(nodes, denormalize)?;
            if let Some(i) = conditions.iter().position(|c| c == IS_OBJECT) {
                return Ok(Branch::Node(&nodes[i]));
            }
        }
        Err(unexpected_value(data, node))
    }

    /// `isCyclic($node)`.
    fn is_cyclic(&self, node: &Node) -> bool {
        self.cyclic_nodes.contains(&node.identifier())
    }

    /// `generateDescribedCollectionBranches()`, run: the node of the union
    /// that takes a JSON collection that was described by a split and decoded
    /// already.
    fn described_collection_branch<'a>(
        &self,
        node: &Node,
        nodes: &'a [Node],
        part: Part<'_>,
    ) -> Result<&'a Node> {
        let mut data = PhpArray::new();
        if nodes.iter().any(|n| collection_is_list(n) == Some(true))
            && part
                .stream
                .get_contents(Some(1), Some(part.offset))
                .is_none_or(|c| c != b"[")
            && (has_list_and_other_collection(nodes)
                || !splitter::has_list_keys(part.stream, part.offset, part.length, part.nested)?)
        {
            data.insert(1, Value::Int(1));
        }
        let data = Value::Array(data);
        for n in nodes {
            if self.composite_node_item_condition(n, &data, false)? {
                return Ok(n);
            }
        }
        Err(unexpected_value(&data, node))
    }

    /// `$providers[$identifier]($stream, $offset, $length, $nested,
    /// $decoded)`, run; the last two are for a cyclic node only.
    fn provide_stream(&self, node: &Node, part: Part<'_>) -> Result<Value> {
        with_room(|| self.provide_stream_level(node, part))
    }

    /// One level of the nested data.
    fn provide_stream_level(&self, node: &Node, part: Part<'_>) -> Result<Value> {
        let node = self.providers.resolve(node);
        let Part {
            stream,
            offset,
            length,
            nested,
            decoded,
        } = part;
        let nested = self.is_cyclic(node).then_some(nested);
        match node {
            Node::Scalar(_) | Node::BackedEnum(_) => {
                provide_value(node, decoder::decode_stream(stream, offset, length)?)
            }
            Node::Composite(nodes) => {
                if nested.is_some_and(Nested::is_described) && decoded {
                    let n = self.described_collection_branch(node, nodes, part)?;
                    return if can_be_decoded_with_json_decode(n, false) {
                        decoder::decode_stream(stream, offset, length)
                            .map(|data| value_format(n, data))
                    } else {
                        self.provide_stream(n, part)
                    };
                }
                let data = decoder::decode_stream(stream, offset, length)?;
                let json_list = || splitter::is_list(stream, offset, length);
                let nothing = Nested::default();
                match self.composite_branch(node, nodes, &data, false, Some(&json_list))? {
                    Branch::Value(value) => Ok(value),
                    Branch::Node(n) if can_be_decoded_with_json_decode(n, false) => {
                        Ok(value_format(n, data))
                    }
                    Branch::Node(n) => self.provide_stream(
                        n,
                        Part {
                            nested: nested.unwrap_or(&nothing),
                            decoded: true,
                            ..part
                        },
                    ),
                }
            }
            Node::Collection { item, ty } => {
                let Some(boundaries) = split_collection(ty, part, nested)? else {
                    return Err(unexpected_value(&Value::Null, node));
                };
                let read_at_once = self.eager_collections.contains(&node.identifier());
                let mut out = Vec::new();
                for boundary in boundaries {
                    let (key, boundary) = boundary?;
                    let part = Part {
                        stream,
                        offset: boundary.offset,
                        length: Some(boundary.length),
                        nested: &boundary.nested.unwrap_or_default(),
                        decoded: nested.is_some() && decoded,
                    };
                    let value = if can_be_decoded_with_json_decode(item, false) {
                        let data = decoder::decode_stream(stream, part.offset, part.length)?;
                        float_cast(item, value_format(item, data))
                    } else if read_at_once {
                        self.read_at_once(item, part, boundary.length)?
                    } else {
                        self.provide_stream(item, part)?
                    };
                    out.push((key, value));
                }
                Ok(collection(node, out))
            }
            Node::Object { properties, .. } => {
                let class = class_name(node);
                if let Some(id) = self.value_object_transformer_id(&class) {
                    let data = decoder::decode_stream(stream, offset, length)?;
                    return self.reverse_transform(node, &id, data);
                }
                let Some(boundaries) = splitter::split_dict(stream, offset, length, nested)? else {
                    return Err(unexpected_value(&Value::Null, node));
                };
                let reader = self.clone();
                let stream = stream.clone();
                let properties = properties.clone();
                let initializer_class = class.clone();
                let decoded = nested.is_some() && decoded;
                let object = LazyInstantiator::instantiate(&class, move |object| {
                    reader
                        .initialize(
                            (&initializer_class, object),
                            &properties,
                            &stream,
                            boundaries,
                            decoded,
                        )
                        .map_err(|error| error.to_thrown())
                })?;
                Ok(Value::Object(object))
            }
        }
    }

    /// `$readers[$identifier]($stream, $offset, $length, $nested, $decoded)`,
    /// run: an item of a collection that is decoded at once.
    fn read_at_once(&self, node: &Node, part: Part<'_>, length: usize) -> Result<Value> {
        let data = match decoder::decode_stream_objects(part.stream, part.offset, part.length) {
            Ok(data) => data,
            Err(error)
                if matches!(
                    error.previous(),
                    Some(Previous::Json(JsonError::InvalidPropertyName))
                ) =>
            {
                return self.provide_stream(node, part);
            }
            Err(error) => return Err(error),
        };
        // duplicated keys are tolerated inside the values of unmapped keys,
        // so the validators decide
        if decoder::has_duplicate_keys(part.stream, part.offset, length, &data)? {
            let nested = &Nested::default();
            self.validate(node, Part { nested, ..part }, &data)?;
        }
        self.provide(node, data, true)
    }

    /// `$validators[$identifier]($stream, $offset, $length, $data,
    /// $nested)`, run.
    fn validate(&self, node: &Node, part: Part<'_>, data: &Value) -> Result<()> {
        with_room(|| self.validate_level(node, part, data))
    }

    /// One level of the nested data.
    fn validate_level(&self, node: &Node, part: Part<'_>, data: &Value) -> Result<()> {
        let node = self.providers.resolve(node);
        // for a duplicated key, $data is the last value while the splits
        // read the first value, which can be null: the split then returns
        // null, and the split of the parent value rejects the key just after
        match node {
            Node::Composite(nodes) => {
                // unstructured nodes hold no keys, and as structured nodes
                // conditions may overlap, the first match wins
                for child in nodes {
                    if self.generator().is_structured(child)
                        && self.composite_node_item_condition(child, data, true)?
                    {
                        return self.validate(child, part, data);
                    }
                }
            }
            Node::Collection { item, ty } => {
                if !collection_condition(ty, data) {
                    return Ok(());
                }
                let structured = self.generator().is_structured(item);
                for boundary in split_collection(ty, part, Some(part.nested))?
                    .into_iter()
                    .flatten()
                {
                    let (key, boundary) = boundary?;
                    if structured {
                        self.validate(item, part.of(&boundary), &entry(data, &key))?;
                    }
                }
            }
            Node::Object { properties, .. } => {
                if !matches!(data, Value::Object(_)) || !self.generator().is_structured(node) {
                    return Ok(());
                }
                for boundary in
                    splitter::split_dict(part.stream, part.offset, part.length, Some(part.nested))?
                        .into_iter()
                        .flatten()
                {
                    let (key, boundary) = boundary?;
                    if let Some(property) = find_property(properties, &key)
                        && self.generator().is_structured(&property.value)
                    {
                        self.validate(&property.value, part.of(&boundary), &entry(data, &key))?;
                    }
                }
            }
            Node::Scalar(_) | Node::BackedEnum(_) => {}
        }
        Ok(())
    }

    /// The lazy ghost's initializer.
    fn initialize(
        &self,
        (class, object): (&str, &php2rs_compatibility_tools::value::Object),
        properties: &[(Key, Property)],
        stream: &Stream,
        boundaries: Boundaries,
        decoded: bool,
    ) -> Result<()> {
        let mut values: Vec<(String, Value)> = Vec::new();
        for boundary in boundaries {
            let (key, boundary) = boundary?;
            let (offset, length) = (boundary.offset, boundary.length);
            let Some(property) = find_property(properties, &key) else {
                decoder::validate_stream(stream, offset, length)?;
                continue;
            };
            let subject = format!("{class}::${}", property.name);
            let value = if can_be_decoded_with_json_decode(&property.value, false) {
                let data = decoder::decode_stream(stream, offset, Some(length))?;
                value_format(
                    &property.value,
                    null_guard(&property.value, data, Some(&subject))?,
                )
            } else if !property.value.get_type().is_nullable() && decoder::is_null(stream, offset) {
                return Err(unexpected_null(&subject));
            } else {
                self.provide_stream(
                    &property.value,
                    Part {
                        stream,
                        offset,
                        length: Some(length),
                        nested: &boundary.nested.unwrap_or_default(),
                        decoded,
                    },
                )?
            };
            let value = self.transform(class, property, value)?;
            if let Some(entry) = values.iter_mut().find(|(n, _)| *n == property.name) {
                entry.1 = value;
            } else {
                values.push((property.name.clone(), value));
            }
        }
        for (name, value) in values {
            write_property(object, &name, value)?;
        }
        Ok(())
    }

    /// `generateCompositeNodeItemCondition($node, '$data', $denormalize)`,
    /// run.
    fn composite_node_item_condition(
        &self,
        node: &Node,
        data: &Value,
        denormalize: bool,
    ) -> Result<bool> {
        let ty = node.get_type();
        if identified_by(&ty, TypeIdentifier::Null) {
            return Ok(matches!(data, Value::Null));
        }
        if identified_by(&ty, TypeIdentifier::True) {
            return Ok(matches!(data, Value::Bool(true)));
        }
        if identified_by(&ty, TypeIdentifier::False) {
            return Ok(matches!(data, Value::Bool(false)));
        }
        if identified_by(&ty, TypeIdentifier::Mixed) {
            return Ok(true);
        }
        let is_list = match &ty {
            Type::Collection(c) => Some(c.is_list()),
            Type::ArrayShape(s) => Some(s.as_collection().is_list()),
            _ => None,
        };
        if let Some(is_list) = is_list {
            return Ok(match data {
                _ if denormalize => collection_condition(&ty, data),
                Value::Array(array) => !is_list || array.is_list(),
                _ => false,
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
            return Ok(is_builtin(e.get_backing_type().get_type_identifier(), data));
        }
        if matches!(node, Node::Object { .. })
            && let Some(id) = self.value_object_transformer_id(&class_name(node))
        {
            let Some(Transformer::ValueObject(transformer)) = self.transformers.get(&id) else {
                return Ok(false);
            };
            let identifier = match transformer.stream_value_type() {
                Type::Builtin(b) => b.get_type_identifier(),
                _ => TypeIdentifier::Mixed,
            };
            return match identifier {
                TypeIdentifier::Int
                | TypeIdentifier::Float
                | TypeIdentifier::Bool
                | TypeIdentifier::String => Ok(is_builtin(identifier, data)),
                TypeIdentifier::True => Ok(matches!(data, Value::Bool(true))),
                TypeIdentifier::False => Ok(matches!(data, Value::Bool(false))),
                TypeIdentifier::Null => Ok(matches!(data, Value::Null)),
                other => Err(Error::logic(format!(
                    "Expected \"{}\" stream value type to be one of \"int\", \"float\", \"bool\", \"true\", \"false\", \"string\", \"null\", but got \"{}\".",
                    transformer.class(),
                    other.value()
                ))),
            };
        }
        match ty {
            ty if identified_by(ty, TypeIdentifier::Object) => Ok(if denormalize {
                matches!(data, Value::Object(_))
            } else {
                matches!(data, Value::Array(_))
            }),
            Type::Builtin(b) => Ok(is_builtin(b.get_type_identifier(), data)),
            other => Err(Error::logic(format!(
                "Unexpected \"{}\" type.",
                crate::write::php_generator::type_class(other)
            ))),
        }
    }
}

impl<'a> Part<'a> {
    /// The part of an item of the split part.
    fn of(self, boundary: &'a splitter::Boundary) -> Self {
        const UNKNOWN: &Nested = &Nested::unknown();
        Self {
            offset: boundary.offset,
            length: Some(boundary.length),
            nested: boundary.nested.as_ref().unwrap_or(UNKNOWN),
            ..self
        }
    }
}

/// The split of a collection of type `ty`.
fn split_collection(
    ty: &Type,
    part: Part<'_>,
    nested: Option<&Nested>,
) -> Result<Option<Boundaries>> {
    let split = match SplitMethod::of(ty) {
        SplitMethod::List => splitter::split_list,
        SplitMethod::Dict => splitter::split_dict,
        SplitMethod::Collection => splitter::split_collection,
    };
    split(part.stream, part.offset, part.length, nested)
}

/// The property that `match ($k)` takes.
fn find_property<'a>(properties: &'a [(Key, Property)], key: &Value) -> Option<&'a Property> {
    let Value::String(key) = key else {
        return None;
    };
    properties
        .iter()
        .find(|(streamed_name, _)| match streamed_name {
            Key::Int(i) => i.to_string().as_bytes() == key.as_bytes(),
            Key::Str(s) => s.as_bytes() == key.as_bytes(),
        })
        .map(|(_, property)| property)
}

fn key_value(key: &Key) -> Value {
    match key {
        Key::Int(i) => Value::Int(*i),
        Key::Str(s) => Value::String(s.clone()),
    }
}

/// `$collection` for an `array` type, the generator otherwise.
fn collection(node: &Node, entries: Vec<(Value, Value)>) -> Value {
    if identified_by(&node.get_type(), TypeIdentifier::Array) {
        let mut array = PhpArray::new();
        for (key, value) in entries {
            let key = match key {
                Value::Int(i) => Key::Int(i),
                Value::String(s) => Key::from(s),
                other => Key::from(other.debug_type().as_str()),
            };
            array.insert(key, value);
        }
        return Value::Array(array);
    }
    Value::new_object(Generator(entries))
}
