//! The stream writer of a write data model, run in Rust: the chunks the
//! PHP file of `StreamWriterGenerator` yields, made the way
//! `Write/PhpGenerator.php` writes that file (the same checks, the same
//! `json_encode()` calls and depths, the same chunk boundaries).
//!
//! Upstream: symfony/json-streamer StreamWriterInterface.php

use std::collections::{HashMap, HashSet};

use php_value::json::{
    EncodeFailure, JSON_FORCE_OBJECT, JSON_PRESERVE_ZERO_FRACTION, JSON_THROW_ON_ERROR,
    JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE,
};
use php_value::{Key, PhpArray, Value};
use symfony_type_info::{Type, TypeIdentifier};

use crate::data_model::write::Node;
use crate::exception::Previous;
use crate::transformers::{Transformer, Transformers, ValueObjectTransformerIds};
use crate::write::accessor::{Accessor, Scope, read_property};
use crate::write::php_generator::{
    MAX_DEPTH, can_be_encoded_with_json_encode, can_items_be_encoded_with_json_encode,
    collection_key_is, encoded_name, identified_by, is_nullable_composite, non_nullable_part,
    object_class, should_force_object, unwrapped,
};
use crate::{Error, Result};

const JSON_FLAGS: i64 = JSON_THROW_ON_ERROR
    | JSON_PRESERVE_ZERO_FRACTION
    | JSON_UNESCAPED_SLASHES
    | JSON_UNESCAPED_UNICODE;

/// The generator's `$context`, as it was where each part of the file was
/// written.
#[derive(Debug, Clone, Default)]
struct Context {
    depth: usize,
    mocks: Vec<String>,
    generated_generators: HashSet<String>,
    generating_generator: bool,
}

/// The local variables of the running closure (`$data`, `$valueN`,
/// `$keyN`, `$prefixN`, `$depth`).
#[derive(Debug, Default)]
struct Locals(HashMap<String, Value>);

impl Scope for Locals {
    fn var(&self, name: &str) -> Value {
        self.0.get(name).cloned().unwrap_or(Value::Null)
    }
}

impl Locals {
    fn set(&mut self, accessor: &str, value: Value) {
        self.0
            .insert(accessor.trim_start_matches('$').to_owned(), value);
    }

    fn text(&self, name: &str) -> String {
        match self.var(name) {
            Value::String(s) => s.to_string_lossy().into_owned(),
            Value::Int(i) => i.to_string(),
            _ => String::new(),
        }
    }
}

/// A `$generators[...]` closure: its node (accessor `$data`) and the
/// context it was written in.
#[derive(Debug, Clone)]
struct Generator {
    node: Node,
    context: Context,
}

/// Runs a write data model.
pub(crate) struct StreamWriter<'a> {
    transformers: &'a dyn Transformers,
    ids: &'a ValueObjectTransformerIds,
    options: &'a PhpArray,
    generators: HashMap<String, Generator>,
    chunks: Vec<String>,
    buffer: String,
}

/// Why the running stream writer stopped: a `\JsonException` (caught
/// by the generated file) or another exception.
enum Stop {
    /// The `\\JsonException`: `json_encode()`'s own error, or one that a
    /// `jsonSerialize()` threw.
    Json(Previous),
    Error(Error),
}

impl From<Error> for Stop {
    fn from(error: Error) -> Self {
        Self::Error(error)
    }
}

type Run<T> = std::result::Result<T, Stop>;

/// `\json_encode($value, flags, $depth)` with `JSON_THROW_ON_ERROR`.
fn json_encode(value: &Value, force_object: bool, depth: usize) -> Run<String> {
    let flags = if force_object {
        JSON_FLAGS | JSON_FORCE_OBJECT
    } else {
        JSON_FLAGS
    };
    match php_value::json::encode(value, flags, depth) {
        Ok(encoded) => Ok(encoded.json.unwrap_or_default()),
        Err(EncodeFailure::Json { error, .. }) => Err(Stop::Json(Previous::Json(error))),
        Err(EncodeFailure::Thrown(thrown)) if thrown.class == "JsonException" => {
            Err(Stop::Json(Previous::Thrown(thrown)))
        }
        Err(EncodeFailure::Thrown(thrown)) => Err(Stop::Error(Error::php(thrown))),
    }
}

/// `foreach ($value as $key => $item)`: an array's entries, a
/// `\Traversable`'s, or an object's public properties.
fn entries(value: &Value) -> Run<Vec<(Value, Value)>> {
    match value {
        Value::Array(array) => Ok(array
            .iter()
            .map(|(key, value)| (key_value(key), value.clone()))
            .collect()),
        Value::Object(object) => match object.traverse() {
            Some(entries) => entries.map_err(|t| Stop::Error(Error::php(t))),
            None => Ok(object
                .properties()
                .iter()
                .map(|(key, value)| (key_value(key), value.clone()))
                .collect()),
        },
        other => {
            php_value::error_handler::trigger(
                php_value::error_handler::ErrorLevel::Warning,
                format!(
                    "foreach() argument must be of type array|object, {} given",
                    other.debug_type()
                ),
            )
            .map_err(|t| Stop::Error(Error::php(t)))?;
            Ok(Vec::new())
        }
    }
}

fn key_value(key: &Key) -> Value {
    match key {
        Key::Int(i) => Value::Int(*i),
        Key::Str(s) => Value::String(s.clone()),
    }
}

/// `\is_<type>($value)` for a builtin type.
fn is_builtin(identifier: TypeIdentifier, value: &Value) -> bool {
    match identifier {
        TypeIdentifier::Int => matches!(value, Value::Int(_)),
        TypeIdentifier::Float => matches!(value, Value::Float(_)),
        TypeIdentifier::String => matches!(value, Value::String(_)),
        TypeIdentifier::Bool => matches!(value, Value::Bool(_)),
        TypeIdentifier::Array => matches!(value, Value::Array(_)),
        TypeIdentifier::Object => matches!(value, Value::Object(_)),
        TypeIdentifier::Iterable => match value {
            Value::Array(_) => true,
            Value::Object(object) => object.instance_of("Traversable"),
            _ => false,
        },
        TypeIdentifier::Callable => symfony_php_classes::is_callable(value),
        TypeIdentifier::Null | TypeIdentifier::Void | TypeIdentifier::Never => {
            matches!(value, Value::Null)
        }
        TypeIdentifier::True => matches!(value, Value::Bool(true)),
        TypeIdentifier::False => matches!(value, Value::Bool(false)),
        TypeIdentifier::Mixed => true,
        TypeIdentifier::Resource => false,
    }
}

/// `$value instanceof $class`.
fn instance_of(value: &Value, class: &str) -> bool {
    matches!(value, Value::Object(object) if object.instance_of(class))
}

impl<'a> StreamWriter<'a> {
    pub(crate) fn new(
        transformers: &'a dyn Transformers,
        ids: &'a ValueObjectTransformerIds,
        options: &'a PhpArray,
    ) -> Self {
        Self {
            transformers,
            ids,
            options,
            generators: HashMap::new(),
            chunks: Vec::new(),
            buffer: String::new(),
        }
    }

    fn value_object_transformer_id(&self, class: &str) -> Option<String> {
        self.ids.get(self.transformers, class)
    }

    /// Runs the stream writer of `data_model` on `data`: its chunks.
    ///
    /// # Errors
    ///
    /// `NotEncodableValueException` for what `json_encode()` refused (the
    /// generated file's `catch (\JsonException $e)`), and what the
    /// transformers, property hooks and checks throw.
    pub(crate) fn write(mut self, data_model: &Node, data: Value) -> Result<Vec<String>> {
        let mut context = Context::default();
        self.collect_generators(data_model, &mut context);
        let mocks = context.mocks.clone();
        self.generators.retain(|k, _| mocks.contains(k));
        context.generated_generators.retain(|k| mocks.contains(k));
        let mut locals = Locals::default();
        locals.set("$data", data);
        match self.yields(data_model, &context, &mut locals) {
            Ok(()) => {
                self.flush();
                Ok(self.chunks)
            }
            Err(Stop::Json(previous)) => {
                let message = match &previous {
                    Previous::Json(json) => json.message().to_owned(),
                    Previous::Thrown(thrown) => thrown.message.to_string_lossy().into_owned(),
                    Previous::Error(error) => error.message().to_owned(),
                };
                Err(Error::not_encodable_value(format!(
                    "Cannot encode \"{}\" to JSON: {message}",
                    data_model.get_type()
                ))
                .with_previous(previous))
            }
            Err(Stop::Error(error)) => Err(error),
        }
    }

    /// `generateObjectGenerators($node, $options, $context)`: the
    /// generators and the context each was written in.
    fn collect_generators(&mut self, node: &Node, context: &mut Context) {
        if let Node::Object { mock: true, .. } = node {
            let identifier = node.identifier();
            if !context.mocks.contains(&identifier) {
                context.mocks.push(identifier);
            }
            return;
        }
        if context.generated_generators.contains(&node.identifier()) {
            return;
        }
        match node {
            Node::Collection { item, .. } => self.collect_generators(item, context),
            Node::Composite { nodes, .. } => {
                for n in nodes {
                    self.collect_generators(n, context);
                }
            }
            Node::Object { properties, .. } => {
                if self
                    .value_object_transformer_id(&object_class(node))
                    .is_some()
                {
                    return;
                }
                context.generating_generator = true;
                let identifier = node.identifier();
                self.generators.insert(
                    identifier.clone(),
                    Generator {
                        node: node.with_accessor("$data"),
                        context: context.clone(),
                    },
                );
                for (_, n) in properties {
                    self.collect_generators(n, context);
                }
                context.generating_generator = false;
                context.generated_generators.insert(identifier);
            }
            _ => {}
        }
    }

    fn evaluate(&self, accessor: &str, locals: &Locals) -> Run<Value> {
        Ok(Accessor::parse(accessor)?.evaluate(locals, self.transformers, self.options)?)
    }

    /// `yield $value;` (the buffer first).
    fn yield_(&mut self, value: String) {
        self.flush();
        self.chunks.push(value);
    }

    /// `flushYieldBuffer()`.
    fn flush(&mut self) {
        if !self.buffer.is_empty() {
            let buffer = std::mem::take(&mut self.buffer);
            self.chunks.push(buffer);
        }
    }

    /// `encode($value, $context, $forceObject)`, run.
    fn encode(value: &Value, context: &Context, force_object: bool) -> Run<String> {
        json_encode(value, force_object, MAX_DEPTH.saturating_sub(context.depth))
    }

    /// `generateYields($node, $options, $context)`, run.
    fn yields(&mut self, node: &Node, context: &Context, locals: &mut Locals) -> Run<()> {
        if can_be_encoded_with_json_encode(node, 0, true) {
            let value = self.evaluate(node.accessor(), locals)?;
            let encoded = Self::encode(&value, context, should_force_object(node))?;
            self.yield_(encoded);
            return Ok(());
        }
        if context.depth >= MAX_DEPTH {
            return Err(Stop::Error(Error::not_encodable_value(
                "Maximum stack depth exceeded",
            )));
        }
        match node {
            Node::Scalar { ty, accessor } => {
                if identified_by(ty, &[TypeIdentifier::Null]) {
                    self.buffer.push_str("null");
                    return Ok(());
                }
                let value = self.evaluate(accessor, locals)?;
                if identified_by(ty, &[TypeIdentifier::Bool]) {
                    let text = if value.is_truthy() { "true" } else { "false" };
                    self.yield_(text.to_owned());
                    return Ok(());
                }
                let encoded = Self::encode(&value, context, false)?;
                self.yield_(encoded);
                Ok(())
            }
            Node::BackedEnum { accessor, .. } => {
                let value = self.evaluate(accessor, locals)?;
                let value = read_property(&value, "value")?;
                let encoded = Self::encode(&value, context, false)?;
                self.yield_(encoded);
                Ok(())
            }
            Node::Composite { nodes, accessor } => {
                self.flush();
                for n in nodes {
                    if self.composite_node_item_condition(n, locals)? {
                        self.yields(n, context, locals)?;
                        self.flush();
                        return Ok(());
                    }
                }
                self.flush();
                let value = self.evaluate(accessor, locals)?;
                Err(Stop::Error(Error::unexpected_value(format!(
                    "Unexpected \"{}\" value.",
                    value.debug_type()
                ))))
            }
            Node::Collection { ty, accessor, .. } => {
                if identified_by(ty, &[TypeIdentifier::Iterable])
                    && can_items_be_encoded_with_json_encode(node, 0, true)
                {
                    self.flush();
                    let value = self.evaluate(accessor, locals)?;
                    if matches!(value, Value::Array(_)) {
                        let encoded = Self::encode(&value, context, should_force_object(node))?;
                        self.yield_(encoded);
                    } else {
                        self.collection_loop(node, context, locals)?;
                    }
                    self.flush();
                    return Ok(());
                }
                self.collection_loop(node, context, locals)
            }
            Node::Object {
                mock, properties, ..
            } => self.object_yields(node, *mock, properties, context, locals),
        }
    }

    /// `generateCompositeNodeItemCondition($node)`, run.
    fn composite_node_item_condition(&self, node: &Node, locals: &Locals) -> Run<bool> {
        let value = self.evaluate(node.accessor(), locals)?;
        let ty = node.get_type();
        if identified_by(
            &ty,
            &[
                TypeIdentifier::Null,
                TypeIdentifier::Never,
                TypeIdentifier::Void,
            ],
        ) {
            return Ok(matches!(value, Value::Null));
        }
        if identified_by(&ty, &[TypeIdentifier::True]) {
            return Ok(matches!(value, Value::Bool(true)));
        }
        if identified_by(&ty, &[TypeIdentifier::False]) {
            return Ok(matches!(value, Value::Bool(false)));
        }
        if identified_by(&ty, &[TypeIdentifier::Mixed]) {
            return Ok(true);
        }
        match unwrapped(&ty) {
            Type::Object(o) => Ok(instance_of(&value, o.get_class_name())),
            Type::Enum(e) => Ok(instance_of(&value, e.get_class_name())),
            Type::BackedEnum(e) => Ok(instance_of(&value, e.get_class_name())),
            Type::Builtin(b) => Ok(is_builtin(b.get_type_identifier(), &value)),
            other => Err(Stop::Error(Error::logic(format!(
                "Unexpected \"{}\" type.",
                crate::write::php_generator::type_class(other)
            )))),
        }
    }

    /// The object branch of `generateYields()`, run.
    fn object_yields(
        &mut self,
        node: &Node,
        mock: bool,
        properties: &[(Key, Node)],
        context: &Context,
        locals: &mut Locals,
    ) -> Run<()> {
        if let Some(id) = self.value_object_transformer_id(&object_class(node)) {
            let value = self.evaluate(node.accessor(), locals)?;
            let transformed = match self.transformers.get(&id) {
                Some(Transformer::ValueObject(t)) => t.transform(&value, self.options)?,
                Some(Transformer::Property(t)) => t.transform(&value, self.options)?,
                _ => {
                    return Err(Stop::Error(Error::logic(format!(
                        "\"{id}\" is not a value object transformer."
                    ))));
                }
            };
            let encoded = Self::encode(&transformed, context, false)?;
            self.yield_(encoded);
            return Ok(());
        }
        if context.generated_generators.contains(&node.identifier()) || mock {
            let depth = if context.generating_generator {
                php_value::ops::to_int(&locals.var("depth")) + 1
            } else {
                i64::try_from(context.depth).unwrap_or(i64::MAX)
            };
            self.flush();
            let value = self.evaluate(node.accessor(), locals)?;
            return self.run_generator(&node.identifier(), value, depth);
        }
        let mut context = context.clone();
        context.depth += 1;
        let prefix = format!("prefix{}", context.depth);
        locals.set(&prefix, Value::string(""));
        self.buffer.push('{');
        let mut prefix_is_comma_for_sure = false;
        let last = properties.len().saturating_sub(1);
        for (index, (name, property)) in properties.iter().enumerate() {
            let encoded = encoded_name(name)?;
            let is_last = index == last;
            if is_nullable_composite(property) {
                let property = non_nullable_part(property)?;
                self.flush();
                let value = self.evaluate(property.accessor(), locals)?;
                let include_null = self
                    .options
                    .get(&Key::from("include_null_properties"))
                    .is_some_and(Value::is_truthy);
                if matches!(value, Value::Null) && include_null {
                    self.buffer.push_str(&locals.text(&prefix));
                    self.buffer.extend(["\"", &encoded, "\":"]);
                    self.buffer.push_str("null");
                    self.flush();
                    if !prefix_is_comma_for_sure && !is_last {
                        locals.set(&prefix, Value::string(","));
                    }
                }
                self.flush();
                let value = self.evaluate(property.accessor(), locals)?;
                if !matches!(value, Value::Null) {
                    self.buffer.push_str(&locals.text(&prefix));
                    self.buffer.extend(["\"", &encoded, "\":"]);
                    self.flush();
                    self.yields(&property, &context, locals)?;
                    self.flush();
                    if !prefix_is_comma_for_sure && !is_last {
                        locals.set(&prefix, Value::string(","));
                    }
                }
            } else {
                self.buffer.push_str(&locals.text(&prefix));
                self.buffer.extend(["\"", &encoded, "\":"]);
                self.flush();
                self.yields(property, &context, locals)?;
                if !prefix_is_comma_for_sure && !is_last {
                    locals.set(&prefix, Value::string(","));
                }
                prefix_is_comma_for_sure = true;
            }
        }
        self.buffer.push('}');
        Ok(())
    }

    /// `yield from $generators[$id]($data, $depth)`.
    fn run_generator(&mut self, identifier: &str, data: Value, depth: i64) -> Run<()> {
        let Some(generator) = self.generators.get(identifier).cloned() else {
            return Err(Stop::Error(Error::php(php_value::Thrown::new(
                "Error",
                "Value of type null is not callable",
                0,
            ))));
        };
        if depth >= i64::try_from(MAX_DEPTH).unwrap_or(i64::MAX) {
            return Err(Stop::Error(Error::not_encodable_value(
                "Maximum stack depth exceeded",
            )));
        }
        let mut locals = Locals::default();
        locals.set("$data", data);
        locals.set("$depth", Value::Int(depth));
        self.yields(&generator.node, &generator.context, &mut locals)?;
        self.flush();
        Ok(())
    }

    /// `generateCollectionLoop($node, $options, $context)`, run.
    fn collection_loop(&mut self, node: &Node, context: &Context, locals: &mut Locals) -> Run<()> {
        let Node::Collection {
            item,
            key,
            accessor,
            ..
        } = node
        else {
            return Ok(());
        };
        let mut context = context.clone();
        context.depth += 1;
        let prefix = format!("prefix{}", context.depth);
        let list = collection_key_is(node, TypeIdentifier::Int);
        self.buffer.push(if list { '[' } else { '{' });
        self.flush();
        locals.set(&prefix, Value::string(""));
        let collection = self.evaluate(accessor, locals)?;
        for (k, v) in entries(&collection)? {
            locals.set(item.accessor(), v);
            if list {
                self.buffer.push_str(&locals.text(&prefix));
            } else {
                let escaped = match k {
                    Value::Int(i) => Value::Int(i),
                    other => {
                        let encoded = json_encode(&other, false, MAX_DEPTH)?;
                        Value::string(&encoded[1..encoded.len().saturating_sub(1).max(1)])
                    }
                };
                locals.set(key.accessor(), escaped);
                self.buffer.push_str(&locals.text(&prefix));
                self.buffer.push('"');
                self.buffer
                    .push_str(&locals.text(key.accessor().trim_start_matches('$')));
                self.buffer.push_str("\":");
            }
            self.yields(item, &context, locals)?;
            self.flush();
            locals.set(&prefix, Value::string(","));
        }
        self.buffer.push(if list { ']' } else { '}' });
        Ok(())
    }
}
