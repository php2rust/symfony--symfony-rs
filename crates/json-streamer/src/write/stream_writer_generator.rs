//! Port of symfony/json-streamer Write/StreamWriterGenerator.php.
//!
//! `generate()` writes the stream writer PHP file as upstream does;
//! [`StreamWriterGenerator::data_model`] gives the data model the file is
//! generated from, which the Rust writer runs.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Write/StreamWriterGenerator.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_type_info::ty::CollectionType;
use symfony_type_info::{Type, class_table};

use crate::data_model::write::Node;
use crate::indistinguishable_types::{self, Purpose};
use crate::mapping::{Context, PropertyMetadataLoaderInterface, ValueTransformerRef};
use crate::php::var_export_string;
use crate::streamer_dumper::StreamerDumper;
use crate::transformers::{Transformers, ValueObjectTransformerIds};
use crate::write::php_generator::PhpGenerator;
use crate::{Error, Result};

const MAX_GENERIC_DEPTH: i64 = 512;
const MAX_GENERIC_TYPE_LENGTH: usize = 65536;

/// Generates and writes stream writer PHP files.
pub struct StreamWriterGenerator {
    property_metadata_loader: Arc<dyn PropertyMetadataLoaderInterface>,
    transformers: Arc<dyn Transformers>,
    stream_writers_dir: Vec<u8>,
    dumper: StreamerDumper,
    /// The PHP generator's value object transformer ids, kept as long as
    /// the generator (`$this->phpGenerator ??= ...`).
    value_object_transformer_ids: Mutex<Option<Arc<ValueObjectTransformerIds>>>,
}

/// `hash('xxh128', $data)`.
pub(crate) fn xxh128(data: &[u8]) -> String {
    format!("{:032x}", twox_hash::XxHash3_128::oneshot(data))
}

/// `hash('xxh128', StreamerDumper::FORMAT_VERSION.$type)`, a dot and
/// `cacheVariant($options)`: the start of a generated file's name.
///
/// # Errors
///
/// `InvalidArgumentException` for a `cache_variant` option that is not a
/// part of a file name.
pub(crate) fn cache_name(ty: &Type, options: &PhpArray) -> Result<String> {
    let variant = match options.get(&"cache_variant".into()) {
        None | Some(Value::Null) => "json".to_owned(),
        // the value ends up in the cache file name, so it must not reach the
        // filesystem unchecked
        Some(option) => {
            let given = match option {
                Value::String(variant) => variant.to_string_lossy().into_owned(),
                other => other.debug_type(),
            };
            let valid = matches!(option, Value::String(_))
                && !given.is_empty()
                && given
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'));
            if !valid {
                return Err(Error::invalid_argument(format!(
                    "The \"cache_variant\" option must match \"[a-zA-Z0-9_-]+\", \"{given}\" given."
                )));
            }
            given
        }
    };
    let hash = xxh128(format!("{}{ty}", StreamerDumper::FORMAT_VERSION).as_bytes());
    Ok(format!("{hash}.{variant}"))
}

/// `$context['generated_classes'][$typeString] ??= false` and its read.
pub(crate) fn generated(context: &mut Context, type_string: &str) -> bool {
    if let Some((_, generated)) = context
        .generated_classes
        .iter()
        .find(|(t, _)| t == type_string)
    {
        return *generated;
    }
    context
        .generated_classes
        .push((type_string.to_owned(), false));
    false
}

pub(crate) fn set_generated(context: &mut Context, type_string: &str) {
    if let Some(entry) = context
        .generated_classes
        .iter_mut()
        .find(|(t, _)| t == type_string)
    {
        entry.1 = true;
    }
}

/// `++$context['generic_depths'][$className]` (or `--` with `step` -1).
pub(crate) fn step_generic_depth(context: &mut Context, class_name: &str, step: i64) -> i64 {
    if let Some(entry) = context
        .generic_depths
        .iter_mut()
        .find(|(c, _)| c == class_name)
    {
        entry.1 += step;
        return entry.1;
    }
    context.generic_depths.push((class_name.to_owned(), step));
    step
}

/// The checks of a generic object type: its depth and length.
pub(crate) fn check_generic_depth(
    context: &mut Context,
    class_name: &str,
    type_string: &str,
) -> Result<()> {
    if step_generic_depth(context, class_name, 1) > MAX_GENERIC_DEPTH
        || type_string.len() > MAX_GENERIC_TYPE_LENGTH
    {
        return Err(Error::unsupported(format!(
            "\"{class_name}\" contains itself with generic types that keep growing, which is not supported."
        )));
    }
    Ok(())
}

impl StreamWriterGenerator {
    /// `new StreamWriterGenerator($propertyMetadataLoader, $transformers,
    /// $streamWritersDir)`.
    pub fn new(
        property_metadata_loader: Arc<dyn PropertyMetadataLoaderInterface>,
        transformers: Arc<dyn Transformers>,
        stream_writers_dir: impl Into<Vec<u8>>,
    ) -> Self {
        let stream_writers_dir = stream_writers_dir.into();
        Self {
            dumper: StreamerDumper::new(
                Arc::clone(&property_metadata_loader),
                stream_writers_dir.clone(),
            ),
            property_metadata_loader,
            transformers,
            stream_writers_dir,
            value_object_transformer_ids: Mutex::new(None),
        }
    }

    /// The generator with `$configCacheFactory`.
    #[cfg(feature = "config")]
    #[must_use]
    pub fn with_cache_factory(
        mut self,
        cache_factory: Option<crate::streamer_dumper::CacheFactory>,
    ) -> Self {
        self.dumper.set_cache_factory(cache_factory);
        self
    }

    pub(crate) fn ids(&self) -> Arc<ValueObjectTransformerIds> {
        Arc::clone(
            self.value_object_transformer_ids
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get_or_insert_with(Arc::default),
        )
    }

    /// `generate($type, $options)`: generates and writes the stream writer
    /// PHP file of `ty` (unless it exists) and gives its path.
    ///
    /// # Errors
    ///
    /// The data model's and the dumper's errors.
    pub fn generate(&self, ty: &Type, options: &PhpArray) -> Result<Vec<u8>> {
        let mut path = self.stream_writers_dir.clone();
        path.push(b'/');
        path.extend_from_slice(cache_name(ty, options)?.as_bytes());
        path.extend_from_slice(b".php");
        self.dumper.dump(ty, &path, || {
            let data_model = self.data_model(ty, options)?;
            let ids = self.ids();
            PhpGenerator::new(&*self.transformers, &ids).generate(&data_model)
        })?;
        Ok(path)
    }

    /// `createDataModel($type, '$data', $options)`: the data model the
    /// stream writer of `ty` is made from.
    ///
    /// # Errors
    ///
    /// `UnsupportedException` for a type the writers do not support, and
    /// the property metadata loader's errors.
    pub fn data_model(&self, ty: &Type, options: &PhpArray) -> Result<Node> {
        with_deep_stack(|| {
            let mut context = Context::new(ty.clone());
            context.depth = Some(0);
            self.create_data_model(ty, "$data", options, &mut context)
        })
    }

    /// `createDataModel($type, $accessor, $options, $context)`.
    fn create_data_model(
        &self,
        ty: &Type,
        accessor: &str,
        options: &PhpArray,
        context: &mut Context,
    ) -> Result<Node> {
        match ty {
            Type::Intersection(_) => {
                return Err(Error::unsupported(format!(
                    "Intersection types are not supported (\"{ty}\")."
                )));
            }
            Type::Union(_) | Type::Nullable(_) => {
                let types = ty.get_types().unwrap_or_default();
                if let Some(ty) = indistinguishable_types::merge(types, Purpose::Write)? {
                    return self.create_data_model(&ty, accessor, options, context);
                }
                let mut nodes = Vec::new();
                for t in types {
                    nodes.push(self.create_data_model(t, accessor, options, context)?);
                }
                return Node::composite(accessor, nodes);
            }
            Type::Builtin(_) => return Ok(Node::scalar(accessor, ty.clone())),
            Type::BackedEnum(_) => return Ok(Node::backed_enum(accessor, ty.clone())),
            _ => {}
        }
        let (generic_type, ty) = match ty {
            Type::Generic(generic) => (Some(ty), generic.get_wrapped_type()),
            other => (None, other),
        };
        if let Type::Object(object) = ty {
            let node_type = generic_type.unwrap_or(ty).clone();
            let type_string = node_type.to_string();
            let class_name = object.get_class_name();
            if generated(context, &type_string) {
                return Ok(Node::object_mock(accessor, node_type));
            }
            set_generated(context, &type_string);
            let loader_context = match generic_type {
                Some(generic) => Context {
                    original_type: generic.clone(),
                    ..context.clone()
                },
                None => context.clone(),
            };
            let properties_metadata =
                self.property_metadata_loader
                    .load(class_name, options, &loader_context)?;
            if generic_type.is_some() {
                check_generic_depth(context, class_name, &type_string)?;
            }
            let Some(class) = class_table::get(class_name) else {
                return Err(crate::mapping::reflection_error(format!(
                    "Class \"{class_name}\" does not exist"
                )));
            };
            let mut properties_nodes = Vec::new();
            for (streamed_name, property_metadata) in properties_metadata.iter() {
                let name = property_metadata
                    .name()
                    .filter(|n| !n.is_empty() && *n != "0");
                if let Some(name) = name
                    && let Some(property) = class.info.get_property(name)
                    && property.is_virtual()
                    && !property.hooks.has_get()
                {
                    continue;
                }
                let mut property_accessor =
                    name.map_or_else(|| "null".to_owned(), |n| format!("{accessor}->{n}"));
                for value_transformer in property_metadata.value_transformers() {
                    property_accessor =
                        transformer_accessor(value_transformer, &property_accessor, accessor)?;
                }
                let node = self.create_data_model(
                    property_metadata.get_type(),
                    &property_accessor,
                    options,
                    context,
                )?;
                set_node(&mut properties_nodes, streamed_name.clone(), node);
            }
            if generic_type.is_some() {
                step_generic_depth(context, class_name, -1);
            }
            return Ok(Node::object(accessor, node_type, properties_nodes));
        }
        let collection = match ty {
            Type::Collection(collection) => Some(collection),
            Type::ArrayShape(shape) => Some(shape.as_collection()),
            _ => None,
        };
        if let Some(collection) = collection {
            return self.create_collection_data_model(ty, collection, accessor, options, context);
        }
        Err(Error::unsupported(format!(
            "\"{ty}\" type is not supported."
        )))
    }

    /// The collection branch of `createDataModel()`.
    fn create_collection_data_model(
        &self,
        ty: &Type,
        collection: &CollectionType,
        accessor: &str,
        options: &PhpArray,
        context: &mut Context,
    ) -> Result<Node> {
        let depth = context.depth.unwrap_or(0) + 1;
        context.depth = Some(depth);
        let item = self.create_data_model(
            &collection.get_collection_value_type(),
            &format!("$value{depth}"),
            options,
            context,
        );
        let key = item.and_then(|item| {
            self.create_data_model(
                &collection.get_collection_key_type(),
                &format!("$key{depth}"),
                options,
                context,
            )
            .map(|key| (item, key))
        });
        context.depth = Some(depth - 1);
        let (item, key) = key?;
        Ok(Node::collection(accessor, ty.clone(), item, key))
    }
}

/// The stack the data model is made on: a class that contains itself
/// with growing generic types goes 512 levels deep before upstream's
/// check stops it, and PHP's stack is not the thread's.
const DEEP_STACK: usize = 256 * 1024 * 1024;

/// Runs `f` on a thread with a stack for 512 levels of nested types.
pub(crate) fn with_deep_stack<T: Send>(f: impl FnOnce() -> Result<T> + Send) -> Result<T> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(DEEP_STACK)
            .spawn_scoped(scope, f)
            .map_err(|e| Error::runtime(format!("Cannot start the data model thread: {e}")))?
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

/// `$propertiesNodes[$streamedName] = $node`.
fn set_node(
    nodes: &mut Vec<(php2rs_compatibility_tools::value::Key, Node)>,
    key: php2rs_compatibility_tools::value::Key,
    node: Node,
) {
    match nodes.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 = node,
        None => nodes.push((key, node)),
    }
}

/// The accessor that applies one value transformer to `property_accessor`.
fn transformer_accessor(
    value_transformer: &ValueTransformerRef,
    property_accessor: &str,
    accessor: &str,
) -> Result<String> {
    Ok(match value_transformer {
        ValueTransformerRef::Service(id) => format!(
            "$transformers->get({})->transform({property_accessor}, ['_current_object' => {accessor}] + $options)",
            var_export_string(id)
        ),
        ValueTransformerRef::Closure(closure) => {
            if closure.is_anonymous() {
                return Err(Error::runtime(format!(
                    "Cannot generate accessor for anonymous function \"{}\".",
                    closure.name()
                )));
            }
            if closure.is_user_defined() {
                format!(
                    "{}({property_accessor}, ['_current_object' => {accessor}] + $options)",
                    closure.function_name()
                )
            } else {
                format!("{}({property_accessor})", closure.function_name())
            }
        }
    })
}
