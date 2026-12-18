//! The stream reader of a read data model, run in Rust: what the PHP file
//! of `StreamReaderGenerator` does with a string or a stream, step by
//! step as `Read/PhpGenerator.php` writes it (the same providers, guards,
//! messages and instantiators).
//!
//! A collection whose type is not `array` is a `\Generator` in PHP; here
//! its entries are read at once ([`Generator`]).
//!
//! Upstream: symfony/json-streamer StreamReaderInterface.php

use std::collections::HashMap;
use std::sync::Arc;

use php_value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_type_info::{Identifier, Type, TypeIdentifier};

use crate::data_model::read::{Node, Property};
use crate::mapping::ValueTransformerRef;
use crate::read::php_generator::can_be_decoded_with_json_decode;
use crate::read::splitter::{self, Boundaries};
use crate::read::{LazyInstantiator, decoder};
use crate::stream::Stream;
use crate::transformers::{Transformer, Transformers, ValueObjectTransformerIds};
use crate::{Error, Result};

/// `$providers`: the node of each provider, by identifier, as
/// `generateProviders()` declares them (the first node of an identifier;
/// mocks declare none and call the real one).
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
        Value::Array(array) => php_value::object::StdClass::object(array),
        Value::Null => php_value::object::StdClass::object(PhpArray::new()),
        other => {
            let mut properties = PhpArray::new();
            properties.insert("scalar", other);
            php_value::object::StdClass::object(properties)
        }
    }
}

/// `generateValueFormat($node, $accessor)`, run.
fn value_format(node: &Node, value: Value) -> Result<Value> {
    match node {
        Node::BackedEnum(_) => symfony_php_classes::enum_from(&class_name(node), &value)
            .map(Value::Object)
            .map_err(Error::php),
        Node::Scalar(ty) if identified_by(ty, TypeIdentifier::Null) => Ok(Value::Null),
        Node::Scalar(ty) if identified_by(ty, TypeIdentifier::Object) => Ok(to_object(value)),
        _ => Ok(value),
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

/// The running reader: what the generated closures `use`.
#[derive(Clone)]
pub(crate) struct StreamReader {
    providers: Arc<Providers>,
    transformers: Arc<dyn Transformers>,
    ids: Arc<ValueObjectTransformerIds>,
    options: Arc<PhpArray>,
}

impl StreamReader {
    pub(crate) fn new(
        data_model: &Node,
        transformers: Arc<dyn Transformers>,
        ids: Arc<ValueObjectTransformerIds>,
        options: PhpArray,
    ) -> Self {
        Self {
            providers: Arc::new(Providers::of(data_model)),
            transformers,
            ids,
            options: Arc::new(options),
        }
    }

    fn value_object_transformer_id(&self, class: &str) -> Option<String> {
        self.ids.get(&*self.transformers, class)
    }

    /// The reader of a string: `$reader($string, ...)`.
    pub(crate) fn read_string(&self, data_model: &Node, string: &[u8]) -> Result<Value> {
        let data = decoder::decode_string(string)?;
        if can_be_decoded_with_json_decode(data_model, false) {
            return null_guard(data_model, data, None);
        }
        self.provide(data_model, data)
    }

    /// The reader of a stream: `$reader($stream, ...)`.
    pub(crate) fn read_stream(&self, data_model: &Node, stream: &Stream) -> Result<Value> {
        if can_be_decoded_with_json_decode(data_model, true) {
            let data = decoder::decode_stream(stream, 0, None)?;
            return null_guard(data_model, data, None);
        }
        self.provide_stream(data_model, stream, 0, None)
    }

    /// `$property['accessor']($value)`, run: the value transformers.
    fn transform(&self, property: &Property, mut value: Value) -> Result<Value> {
        for transformer in &property.value_transformers {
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

    /// `$providers[$identifier]($data)`, run.
    fn provide(&self, node: &Node, data: Value) -> Result<Value> {
        let node = self.providers.resolve(node);
        match node {
            Node::Scalar(_) | Node::BackedEnum(_) => {
                value_format(node, null_guard(node, data, None)?)
            }
            Node::Composite(nodes) => {
                for n in nodes {
                    if self.composite_node_item_condition(n, &data)? {
                        return if can_be_decoded_with_json_decode(n, false) {
                            value_format(n, data)
                        } else {
                            self.provide(n, data)
                        };
                    }
                }
                Err(unexpected_value(&data, node))
            }
            Node::Collection { item, .. } => {
                let Value::Array(array) = &data else {
                    return Err(unexpected_value(&data, node));
                };
                let mut entries = Vec::new();
                for (key, value) in array.iter() {
                    let value = if can_be_decoded_with_json_decode(item, false) {
                        value.clone()
                    } else {
                        self.provide(item, value.clone())?
                    };
                    entries.push((key_value(key), value));
                }
                Ok(collection(node, entries))
            }
            Node::Object { properties, .. } => {
                let class = class_name(node);
                if let Some(id) = self.value_object_transformer_id(&class) {
                    let data = null_guard(node, data, None)?;
                    return self.reverse_transform(&id, &data);
                }
                let Value::Array(array) = &data else {
                    return Err(unexpected_value(&data, node));
                };
                let object = symfony_php_classes::new_instance(&class, &[]).map_err(Error::php)?;
                for (streamed_name, property) in properties {
                    let Some(value) = array.get(streamed_name) else {
                        continue;
                    };
                    let value = self.property_value(&class, property, value.clone())?;
                    crate::read::instantiator::write_property_strict(
                        &object,
                        &property.name,
                        value,
                    )?;
                }
                Ok(Value::Object(object))
            }
        }
    }

    /// The value of a property read from a string.
    fn property_value(&self, class: &str, property: &Property, value: Value) -> Result<Value> {
        let subject = format!("{class}::${}", property.name);
        let mut value = null_guard(&property.value, value, Some(&subject))?;
        if !can_be_decoded_with_json_decode(&property.value, false) {
            value = self.provide(&property.value, value)?;
        }
        self.transform(property, value)
    }

    fn reverse_transform(&self, id: &str, data: &Value) -> Result<Value> {
        match self.transformers.get(id) {
            Some(Transformer::ValueObject(t)) => t.reverse_transform(data, &self.options),
            _ => Err(Error::php(Thrown::new(
                "Error",
                format!("Call to undefined method {id}::reverseTransform()"),
                0,
            ))),
        }
    }

    /// `$providers[$identifier]($stream, $offset, $length)`, run.
    fn provide_stream(
        &self,
        node: &Node,
        stream: &Stream,
        offset: usize,
        length: Option<usize>,
    ) -> Result<Value> {
        let node = self.providers.resolve(node);
        match node {
            Node::Scalar(_) | Node::BackedEnum(_) => {
                let data = decoder::decode_stream(stream, offset, length)?;
                value_format(node, null_guard(node, data, None)?)
            }
            Node::Composite(nodes) => {
                let data = decoder::decode_stream(stream, offset, length)?;
                for n in nodes {
                    if self.composite_node_item_condition(n, &data)? {
                        return if can_be_decoded_with_json_decode(n, true) {
                            value_format(n, data)
                        } else {
                            self.provide_stream(n, stream, offset, length)
                        };
                    }
                }
                Err(unexpected_value(&data, node))
            }
            Node::Collection { item, ty } => {
                let entries = Self::split_collection(node, ty, stream, offset, length)?;
                let mut out = Vec::new();
                for entry in entries {
                    let (key, item_offset, item_length) = entry?;
                    let value = if can_be_decoded_with_json_decode(item, true) {
                        value_format(
                            item,
                            decoder::decode_stream(stream, item_offset, Some(item_length))?,
                        )?
                    } else {
                        self.provide_stream(item, stream, item_offset, Some(item_length))?
                    };
                    out.push((key, value));
                }
                Ok(collection(node, out))
            }
            Node::Object { properties, .. } => {
                let class = class_name(node);
                if let Some(id) = self.value_object_transformer_id(&class) {
                    let data = decoder::decode_stream(stream, offset, length)?;
                    let data = null_guard(node, data, None)?;
                    return self.reverse_transform(&id, &data);
                }
                let Some(boundaries) = splitter::split_dict(stream, offset, length)? else {
                    return Err(unexpected_value(&Value::Null, node));
                };
                let reader = self.clone();
                let stream = stream.clone();
                let properties = properties.clone();
                let initializer_class = class.clone();
                let object = LazyInstantiator::instantiate(&class, move |object| {
                    reader
                        .initialize(&initializer_class, object, &properties, &stream, boundaries)
                        .map_err(|error| error.to_thrown())
                })?;
                Ok(Value::Object(object))
            }
        }
    }

    /// The splitter of a collection node and its entries.
    #[expect(
        clippy::type_complexity,
        reason = "the entries are (key, offset, length) results"
    )]
    fn split_collection(
        node: &Node,
        ty: &Type,
        stream: &Stream,
        offset: usize,
        length: Option<usize>,
    ) -> Result<Box<dyn Iterator<Item = Result<(Value, usize, usize)>>>> {
        let key_type = match ty {
            Type::Collection(c) => Some(c.get_collection_key_type()),
            Type::ArrayShape(s) => Some(s.as_collection().get_collection_key_type()),
            _ => None,
        };
        let key_is = |identifier| matches!(&key_type, Some(Type::Builtin(b)) if b.get_type_identifier() == identifier);
        let boundaries = if key_is(TypeIdentifier::Int) {
            splitter::split_list(stream, offset, length)?.map(Boundaries::List)
        } else if key_is(TypeIdentifier::String) {
            splitter::split_dict(stream, offset, length)?.map(Boundaries::Dict)
        } else {
            splitter::split_collection(stream, offset, length)?
        };
        let Some(boundaries) = boundaries else {
            return Err(unexpected_value(&Value::Null, node));
        };
        Ok(match boundaries {
            Boundaries::List(list) => Box::new(list.enumerate().map(|(i, entry)| {
                entry.map(|(o, l)| (Value::Int(i64::try_from(i).unwrap_or(i64::MAX)), o, l))
            })),
            Boundaries::Dict(dict) => Box::new(dict),
        })
    }

    /// The lazy ghost's initializer.
    fn initialize(
        &self,
        class: &str,
        object: &php_value::Object,
        properties: &[(Key, Property)],
        stream: &Stream,
        boundaries: splitter::DictBoundaries,
    ) -> Result<()> {
        let mut values: Vec<(String, Value)> = Vec::new();
        for entry in boundaries {
            let (key, offset, length) = entry?;
            let key = match &key {
                Value::String(s) => s.to_string_lossy().into_owned(),
                Value::Int(i) => i.to_string(),
                other => other.debug_type(),
            };
            let Some((_, property)) = properties
                .iter()
                .find(|(streamed_name, _)| key_string(streamed_name) == key)
            else {
                continue;
            };
            let subject = format!("{class}::${}", property.name);
            let value = if can_be_decoded_with_json_decode(&property.value, true) {
                let data = decoder::decode_stream(stream, offset, Some(length))?;
                value_format(
                    &property.value,
                    null_guard(&property.value, data, Some(&subject))?,
                )?
            } else if property.value.get_type().is_nullable() {
                self.provide_stream(&property.value, stream, offset, Some(length))?
            } else if decoder::is_null(stream, offset) {
                return Err(unexpected_null(&subject));
            } else {
                self.provide_stream(&property.value, stream, offset, Some(length))?
            };
            let value = self.transform(property, value)?;
            if let Some(entry) = values.iter_mut().find(|(n, _)| *n == property.name) {
                entry.1 = value;
            } else {
                values.push((property.name.clone(), value));
            }
        }
        for (name, value) in values {
            crate::read::instantiator::write_property_strict(object, &name, value)?;
        }
        Ok(())
    }

    /// `generateCompositeNodeItemCondition($node, '$data')`, run.
    fn composite_node_item_condition(&self, node: &Node, data: &Value) -> Result<bool> {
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
            Type::Object(_) => Ok(matches!(data, Value::Array(_))),
            Type::Builtin(b) => Ok(is_builtin(b.get_type_identifier(), data)),
            other => Err(Error::logic(format!(
                "Unexpected \"{}\" type.",
                crate::write::php_generator::type_class(other)
            ))),
        }
    }
}

fn key_value(key: &Key) -> Value {
    match key {
        Key::Int(i) => Value::Int(*i),
        Key::Str(s) => Value::String(s.clone()),
    }
}

/// `(string) $streamedName`.
fn key_string(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

/// `\iterator_to_array($iterable(...))` for an `array` type, the
/// generator otherwise.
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
