//! Port of symfony/json-streamer JsonStreamReader.php.
//!
//! `read()` generates and writes the stream reader PHP file as upstream
//! does, then runs the file's data model in Rust
//! ([`crate::read::stream_reader`]) instead of `require`-ing the file.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer JsonStreamReader.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php_value::{PhpArray, Value};
use symfony_type_info::Type;
use symfony_type_info::type_context_factory::TypeContextFactory;
use symfony_type_info::type_resolver::{StringTypeResolver, TypeResolver};

use crate::Result;
use crate::data_model::read::Node;
use crate::json_stream_writer::default_transformers;
use crate::mapping::read::AttributePropertyMetadataLoader;
use crate::mapping::{
    GenericTypePropertyMetadataLoader, PropertyMetadataLoader, PropertyMetadataLoaderInterface,
};
use crate::read::StreamReaderGenerator;
use crate::read::stream_reader::StreamReader;
use crate::stream::Stream;
use crate::transformers::{Transformer, Transformers};
use crate::write::stream_writer_generator::with_deep_stack;

/// What `read()` reads: `string|\Stringable` or a stream resource.
#[derive(Clone, Copy)]
pub enum Input<'a> {
    /// A JSON string.
    String(&'a [u8]),
    /// A stream (`\is_resource($input)`): objects are lazy ghosts.
    Stream(&'a Stream),
}

/// `JsonStreamReader`.
pub struct JsonStreamReader {
    transformers: Arc<dyn Transformers>,
    stream_reader_generator: StreamReaderGenerator,
    default_options: PhpArray,
    /// `$this->streamReaders`: the data model of each generated file.
    stream_readers: Mutex<HashMap<Vec<u8>, Arc<Node>>>,
}

impl JsonStreamReader {
    /// `new JsonStreamReader($transformers, $propertyMetadataLoader,
    /// $streamReadersDir, null, $defaultOptions)`.
    pub fn new(
        transformers: Arc<dyn Transformers>,
        property_metadata_loader: Arc<dyn PropertyMetadataLoaderInterface>,
        stream_readers_dir: impl Into<Vec<u8>>,
        default_options: PhpArray,
    ) -> Self {
        Self {
            stream_reader_generator: StreamReaderGenerator::new(
                property_metadata_loader,
                Arc::clone(&transformers),
                stream_readers_dir,
            ),
            transformers,
            default_options,
            stream_readers: Mutex::new(HashMap::new()),
        }
    }

    /// The reader with `$configCacheFactory`.
    #[cfg(feature = "config")]
    #[must_use]
    pub fn with_cache_factory(
        mut self,
        cache_factory: Option<crate::streamer_dumper::CacheFactory>,
    ) -> Self {
        self.stream_reader_generator = self
            .stream_reader_generator
            .with_cache_factory(cache_factory);
        self
    }

    /// `JsonStreamReader::create($transformers, $streamReadersDir)`.
    pub fn create(
        transformers: Vec<(String, Transformer)>,
        stream_readers_dir: Option<&[u8]>,
    ) -> Self {
        let stream_readers_dir = stream_readers_dir.map_or_else(
            || {
                let mut dir = php_value::path::from_path(&std::env::temp_dir());
                dir.extend_from_slice(b"/json_streamer/read");
                dir
            },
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
            stream_readers_dir,
            PhpArray::new(),
        )
    }

    /// `read($input, $type, $options)`.
    ///
    /// # Errors
    ///
    /// The generator's errors (`UnsupportedException` for a type the
    /// reader does not support), `InvalidStreamException` for JSON that is
    /// not valid, `UnexpectedValueException` for a value of another type,
    /// and what the transformers throw. An object read from a stream is a
    /// lazy ghost: its errors come when it is first used.
    pub fn read(&self, input: Input<'_>, ty: &Type, options: &PhpArray) -> Result<Value> {
        let mut options = options.clone();
        for (key, value) in self.default_options.iter() {
            if !options.contains_key(key) {
                options.insert(key.clone(), value.clone());
            }
        }
        let is_stream = matches!(input, Input::Stream(_));
        let path = self
            .stream_reader_generator
            .generate(ty, is_stream, &options)?;
        let cached = self
            .stream_readers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&path)
            .cloned();
        let data_model = if let Some(data_model) = cached {
            data_model
        } else {
            let data_model = Arc::new(self.stream_reader_generator.data_model(ty, &options)?);
            self.stream_readers
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(path, Arc::clone(&data_model));
            data_model
        };
        let reader = StreamReader::new(
            &data_model,
            Arc::clone(&self.transformers),
            self.stream_reader_generator.ids(),
            options,
        );
        with_deep_stack(|| match input {
            Input::String(string) => reader.read_string(&data_model, string),
            Input::Stream(stream) => reader.read_stream(&data_model, stream),
        })
    }
}

/// A JSON string as the input.
impl<'a> From<&'a [u8]> for Input<'a> {
    fn from(string: &'a [u8]) -> Self {
        Self::String(string)
    }
}

impl<'a> From<&'a str> for Input<'a> {
    fn from(string: &'a str) -> Self {
        Self::String(string.as_bytes())
    }
}

impl<'a> From<&'a Stream> for Input<'a> {
    fn from(stream: &'a Stream) -> Self {
        Self::Stream(stream)
    }
}
