//! Port of symfony/json-streamer Read/StreamReaderGenerator.php.
//!
//! `generate()` writes the stream reader PHP file as upstream does;
//! [`StreamReaderGenerator::data_model`] gives the data model the file is
//! generated from, which the Rust reader runs.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Read/StreamReaderGenerator.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::PhpArray;
use symfony_type_info::{Type, class_table};

use crate::data_model::read::{Node, Property};
use crate::indistinguishable_types::{self, Purpose};
use crate::mapping::{Context, PropertyMetadataLoaderInterface};
use crate::read::php_generator::PhpGenerator;
use crate::streamer_dumper::StreamerDumper;
use crate::transformers::{Transformers, ValueObjectTransformerIds};
use crate::write::stream_writer_generator::{
    cache_name, check_generic_depth, generated, set_generated, step_generic_depth, with_deep_stack,
};
use crate::{Error, Result};

/// Generates and writes stream reader PHP files.
pub struct StreamReaderGenerator {
    property_metadata_loader: Arc<dyn PropertyMetadataLoaderInterface>,
    transformers: Arc<dyn Transformers>,
    stream_readers_dir: Vec<u8>,
    dumper: StreamerDumper,
    /// The PHP generator's value object transformer ids, kept as long as
    /// the generator (`$this->phpGenerator ??= ...`).
    value_object_transformer_ids: Mutex<Option<Arc<ValueObjectTransformerIds>>>,
}

impl StreamReaderGenerator {
    /// `new StreamReaderGenerator($propertyMetadataLoader, $transformers,
    /// $streamReadersDir)`.
    pub fn new(
        property_metadata_loader: Arc<dyn PropertyMetadataLoaderInterface>,
        transformers: Arc<dyn Transformers>,
        stream_readers_dir: impl Into<Vec<u8>>,
    ) -> Self {
        let stream_readers_dir = stream_readers_dir.into();
        Self {
            dumper: StreamerDumper::new(
                Arc::clone(&property_metadata_loader),
                stream_readers_dir.clone(),
            ),
            property_metadata_loader,
            transformers,
            stream_readers_dir,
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

    /// `generate($type, $decodeFromStream, $options)`: generates and
    /// writes the stream reader PHP file of `ty` (unless it exists) and
    /// gives its path.
    ///
    /// # Errors
    ///
    /// The data model's, the PHP generator's and the dumper's errors.
    pub fn generate(
        &self,
        ty: &Type,
        decode_from_stream: bool,
        options: &PhpArray,
    ) -> Result<Vec<u8>> {
        let mut path = self.stream_readers_dir.clone();
        path.push(b'/');
        path.extend_from_slice(cache_name(ty, options)?.as_bytes());
        path.extend_from_slice(if decode_from_stream {
            b".stream.php"
        } else {
            b".php"
        });
        self.dumper.dump(ty, &path, || {
            let data_model = self.data_model(ty, options)?;
            let ids = self.ids();
            PhpGenerator::new(&*self.transformers, &ids).generate(&data_model, decode_from_stream)
        })?;
        Ok(path)
    }

    /// `createDataModel($type, $options)`: the data model the stream
    /// reader of `ty` is made from.
    ///
    /// # Errors
    ///
    /// `UnsupportedException` for a type the readers do not support, and
    /// the property metadata loader's errors.
    pub fn data_model(&self, ty: &Type, options: &PhpArray) -> Result<Node> {
        with_deep_stack(|| {
            let mut context = Context::new(ty.clone());
            self.create_data_model(ty, options, &mut context)
        })
    }

    /// `createDataModel($type, $options, $context)`.
    fn create_data_model(
        &self,
        ty: &Type,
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
                if let Some(ty) = indistinguishable_types::merge(types, Purpose::Read)? {
                    return self.create_data_model(&ty, options, context);
                }
                let mut nodes = Vec::new();
                for t in types {
                    nodes.push(self.create_data_model(t, options, context)?);
                }
                return Node::composite(nodes);
            }
            Type::Builtin(_) => return Ok(Node::Scalar(ty.clone())),
            Type::BackedEnum(_) => return Ok(Node::BackedEnum(ty.clone())),
            _ => {}
        }
        let (generic_type, ty) = match ty {
            Type::Generic(generic) => (Some(ty), generic.get_wrapped_type()),
            other => (None, other),
        };
        if let Type::Object(object) = ty {
            return self.create_object_data_model(
                generic_type.unwrap_or(ty),
                object.get_class_name(),
                generic_type.is_some(),
                options,
                context,
            );
        }
        let item_type = match ty {
            Type::Collection(collection) => Some(collection.get_collection_value_type()),
            Type::ArrayShape(shape) => Some(shape.as_collection().get_collection_value_type()),
            _ => None,
        };
        if let Some(item_type) = item_type {
            let item = self.create_data_model(&item_type, options, context)?;
            return Ok(Node::collection(ty.clone(), item));
        }
        Err(Error::unsupported(format!(
            "\"{ty}\" type is not supported."
        )))
    }

    /// The object branch of `createDataModel()`.
    fn create_object_data_model(
        &self,
        node_type: &Type,
        class_name: &str,
        generic: bool,
        options: &PhpArray,
        context: &mut Context,
    ) -> Result<Node> {
        let type_string = node_type.to_string();
        if generated(context, &type_string) {
            return Ok(Node::object_mock(node_type.clone()));
        }
        set_generated(context, &type_string);
        let loader_context = if generic {
            Context {
                original_type: node_type.clone(),
                ..context.clone()
            }
        } else {
            context.clone()
        };
        let properties_metadata =
            self.property_metadata_loader
                .load(class_name, options, &loader_context)?;
        if generic {
            check_generic_depth(context, class_name, &type_string)?;
        }
        let class = class_table::get(class_name);
        let mut properties_nodes: Vec<(php2rs_compatibility_tools::value::Key, Property)> =
            Vec::new();
        for (streamed_name, property_metadata) in properties_metadata.iter() {
            let Some(name) = property_metadata
                .name()
                .filter(|n| !n.is_empty() && *n != "0")
            else {
                continue;
            };
            if let Some(class) = &class
                && let Some(property) = class.info.get_property(name)
                && property.is_virtual()
                && !property.hooks.has_set()
            {
                continue;
            }
            let value = self.create_data_model(property_metadata.get_type(), options, context)?;
            let property = Property {
                name: name.to_owned(),
                value,
                value_transformers: property_metadata.value_transformers().to_vec(),
            };
            if let Some(entry) = properties_nodes
                .iter_mut()
                .find(|(k, _)| k == streamed_name)
            {
                entry.1 = property;
            } else {
                properties_nodes.push((streamed_name.clone(), property));
            }
        }
        if generic {
            step_generic_depth(context, class_name, -1);
        }
        Ok(Node::object(node_type.clone(), properties_nodes))
    }
}
