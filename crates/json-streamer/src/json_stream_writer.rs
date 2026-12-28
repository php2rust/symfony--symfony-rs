//! Port of symfony/json-streamer JsonStreamWriter.php.
//!
//! `write()` generates and writes the stream writer PHP file as upstream
//! does, then runs the file's data model in Rust
//! ([`crate::write::stream_writer`]) instead of `require`-ing the file.
//! The chunks are made at once: what PHP throws while the chunks are read,
//! `write()` returns.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer JsonStreamWriter.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_type_info::Type;
use symfony_type_info::type_context_factory::TypeContextFactory;
use symfony_type_info::type_resolver::{StringTypeResolver, TypeResolver};

use crate::Result;
use crate::data_model::write::Node;
use crate::mapping::write::AttributePropertyMetadataLoader;
use crate::mapping::{
    GenericTypePropertyMetadataLoader, PropertyMetadataLoader, PropertyMetadataLoaderInterface,
};
use crate::transformer::{
    BcMathNumberValueObjectTransformer, DateIntervalValueObjectTransformer,
    DateTimeValueObjectTransformer, DateTimeZoneValueObjectTransformer,
    GmpNumberValueObjectTransformer, UlidValueObjectTransformer, UuidValueObjectTransformer,
    ValueObjectTransformerInterface, uid,
};
use crate::transformers::{Transformer, TransformerMap, Transformers};
use crate::write::StreamWriterGenerator;
use crate::write::stream_writer::StreamWriter;
use crate::write::stream_writer_generator::with_deep_stack;

/// What `write()` gives: `\Traversable&\Stringable`, the chunks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written(Vec<String>);

impl Written {
    /// `iterator_to_array($written)`.
    pub fn chunks(&self) -> &[String] {
        &self.0
    }
}

impl fmt::Display for Written {
    /// `(string) $written`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for chunk in &self.0 {
            f.write_str(chunk)?;
        }
        Ok(())
    }
}

impl IntoIterator for Written {
    type Item = String;
    type IntoIter = std::vec::IntoIter<String>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

/// `JsonStreamWriter`.
pub struct JsonStreamWriter {
    transformers: Arc<dyn Transformers>,
    stream_writer_generator: StreamWriterGenerator,
    default_options: PhpArray,
    /// `$this->streamWriters`: the data model of each generated file.
    stream_writers: Mutex<HashMap<Vec<u8>, Arc<Node>>>,
}

impl JsonStreamWriter {
    /// `new JsonStreamWriter($transformers, $propertyMetadataLoader,
    /// $streamWritersDir, null, $defaultOptions)`.
    pub fn new(
        transformers: Arc<dyn Transformers>,
        property_metadata_loader: Arc<dyn PropertyMetadataLoaderInterface>,
        stream_writers_dir: impl Into<Vec<u8>>,
        default_options: PhpArray,
    ) -> Self {
        Self {
            stream_writer_generator: StreamWriterGenerator::new(
                property_metadata_loader,
                Arc::clone(&transformers),
                stream_writers_dir,
            ),
            transformers,
            default_options,
            stream_writers: Mutex::new(HashMap::new()),
        }
    }

    /// The writer with `$configCacheFactory`.
    #[cfg(feature = "config")]
    #[must_use]
    pub fn with_cache_factory(
        mut self,
        cache_factory: Option<crate::streamer_dumper::CacheFactory>,
    ) -> Self {
        self.stream_writer_generator = self
            .stream_writer_generator
            .with_cache_factory(cache_factory);
        self
    }

    /// `JsonStreamWriter::create($transformers, $streamWritersDir)`.
    pub fn create(
        transformers: Vec<(String, Transformer)>,
        stream_writers_dir: Option<&[u8]>,
    ) -> Self {
        let stream_writers_dir = stream_writers_dir.map_or_else(
            || crate::streamer_dumper::default_dir("write"),
            <[u8]>::to_vec,
        );
        let transformers: Arc<dyn Transformers> = Arc::new(default_transformers(transformers));
        let type_context_factory = Arc::new(TypeContextFactory::with_string_type_resolver(
            Arc::new(StringTypeResolver::default()),
            Vec::new(),
        ));
        let property_metadata_loader = Arc::new(GenericTypePropertyMetadataLoader::new(
            Arc::new(AttributePropertyMetadataLoader::new(
                Arc::new(PropertyMetadataLoader::new(Arc::new(TypeResolver::create(
                    None,
                )))),
                Arc::clone(&transformers),
                Arc::new(TypeResolver::create(None)),
            )),
            type_context_factory,
        ));
        Self::new(
            transformers,
            property_metadata_loader,
            stream_writers_dir,
            PhpArray::new(),
        )
    }

    /// `write($data, $type, $options)`.
    ///
    /// # Errors
    ///
    /// The generator's errors (`UnsupportedException` for a type the
    /// writer does not support), `NotEncodableValueException` for a value
    /// `json_encode()` refuses, and what the transformers throw.
    pub fn write(&self, data: Value, ty: &Type, options: &PhpArray) -> Result<Written> {
        let mut options = options.clone();
        for (key, value) in self.default_options.iter() {
            if !options.contains_key(key) {
                options.insert(key.clone(), value.clone());
            }
        }
        let path = self.stream_writer_generator.generate(ty, &options)?;
        let cached = self
            .stream_writers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&path)
            .cloned();
        let data_model = if let Some(data_model) = cached {
            data_model
        } else {
            let data_model = Arc::new(self.stream_writer_generator.data_model(ty, &options)?);
            self.stream_writers
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(path, Arc::clone(&data_model));
            data_model
        };
        let ids = self.stream_writer_generator.ids();
        let transformers = &*self.transformers;
        let chunks = with_deep_stack(|| {
            StreamWriter::new(transformers, &ids, &options).write(&data_model, data)
        })?;
        Ok(Written(chunks))
    }
}

/// `$transformers += [the default transformers]` and its container.
pub(crate) fn default_transformers(transformers: Vec<(String, Transformer)>) -> TransformerMap {
    uid::declare_classes();
    let mut map = TransformerMap::new(transformers);
    for transformer in default_value_object_transformers() {
        map.add_default(
            transformer.value_object_class_name(),
            Transformer::ValueObject(transformer),
        );
    }
    map
}

/// The value object transformers of `create()`, in its order.
pub(crate) fn default_value_object_transformers() -> [Arc<dyn ValueObjectTransformerInterface>; 7] {
    [
        Arc::new(DateTimeValueObjectTransformer),
        Arc::new(DateIntervalValueObjectTransformer),
        Arc::new(DateTimeZoneValueObjectTransformer),
        Arc::new(BcMathNumberValueObjectTransformer),
        Arc::new(GmpNumberValueObjectTransformer),
        Arc::new(UuidValueObjectTransformer),
        Arc::new(UlidValueObjectTransformer),
    ]
}
