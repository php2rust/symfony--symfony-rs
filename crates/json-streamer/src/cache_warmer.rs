//! Port of symfony/json-streamer CacheWarmer/StreamerCacheWarmer.php.
//!
//! Generates the stream writer and the string and stream readers of each
//! streamable class (and of its list), so that they exist before the
//! first use.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer CacheWarmer/StreamerCacheWarmer.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use psr_log::{ContextValue, LoggerInterface, context};
use symfony_type_info::Type;

use crate::mapping::PropertyMetadataLoaderInterface;
use crate::read::StreamReaderGenerator;
use crate::transformers::{TransformerMap, Transformers};
use crate::write::StreamWriterGenerator;
use crate::{Class, Result};

/// What a class is streamed as: `['object' => bool, 'list' => bool]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's `['object' => bool, 'list' => bool]` options"
)]
pub struct Streamable {
    /// The class itself.
    pub object: bool,
    /// A list of the class.
    pub list: bool,
}

/// `StreamerCacheWarmer`.
pub struct StreamerCacheWarmer {
    streamable: Vec<(String, Streamable)>,
    stream_writer_generator: StreamWriterGenerator,
    stream_reader_generator: StreamReaderGenerator,
    logger: Option<Arc<dyn LoggerInterface>>,
    default_options: PhpArray,
}

impl StreamerCacheWarmer {
    /// `new StreamerCacheWarmer($streamable,
    /// $streamWriterPropertyMetadataLoader,
    /// $streamReaderPropertyMetadataLoader, $streamWritersDir,
    /// $streamReadersDir, $logger, null, $transformers, $defaultOptions)`:
    /// without transformers, a container that has none.
    #[expect(
        clippy::too_many_arguments,
        reason = "the parameters of the upstream constructor"
    )]
    pub fn new(
        streamable: Vec<(String, Streamable)>,
        stream_writer_property_metadata_loader: Arc<dyn PropertyMetadataLoaderInterface>,
        stream_reader_property_metadata_loader: Arc<dyn PropertyMetadataLoaderInterface>,
        stream_writers_dir: impl Into<Vec<u8>>,
        stream_readers_dir: impl Into<Vec<u8>>,
        logger: Option<Arc<dyn LoggerInterface>>,
        transformers: Option<Arc<dyn Transformers>>,
        default_options: PhpArray,
    ) -> Self {
        let transformers = transformers
            .unwrap_or_else(|| Arc::new(TransformerMap::default()) as Arc<dyn Transformers>);
        Self {
            streamable,
            stream_writer_generator: StreamWriterGenerator::new(
                stream_writer_property_metadata_loader,
                Arc::clone(&transformers),
                stream_writers_dir,
            ),
            stream_reader_generator: StreamReaderGenerator::new(
                stream_reader_property_metadata_loader,
                transformers,
                stream_readers_dir,
            ),
            logger,
            default_options,
        }
    }

    /// The warmer with `$configCacheFactory`.
    #[cfg(feature = "config")]
    #[must_use]
    pub fn with_cache_factory(
        mut self,
        cache_factory: Option<crate::streamer_dumper::CacheFactory>,
    ) -> Self {
        self.stream_writer_generator = self
            .stream_writer_generator
            .with_cache_factory(cache_factory.clone());
        self.stream_reader_generator = self
            .stream_reader_generator
            .with_cache_factory(cache_factory);
        self
    }

    /// `warmUp($cacheDir, $buildDir)`: no file to preload.
    ///
    /// # Errors
    ///
    /// What is not one of this crate's exceptions (those are logged):
    /// PHP's own errors, what a transformer or a hook throws.
    pub fn warm_up(&self, _cache_dir: &str, _build_dir: Option<&str>) -> Result<Vec<String>> {
        for (class_name, streamable) in &self.streamable {
            if streamable.object {
                let ty = Type::object_of(class_name);
                self.warm_up_stream_writer(&ty)?;
                self.warm_up_stream_readers(&ty)?;
            }
            if streamable.list {
                let ty = Type::list(Some(Type::object_of(class_name)))?;
                self.warm_up_stream_writer(&ty)?;
                self.warm_up_stream_readers(&ty)?;
            }
        }
        Ok(Vec::new())
    }

    /// `isOptional()`.
    #[expect(
        clippy::unused_self,
        reason = "`CacheWarmerInterface::isOptional()` is an instance method"
    )]
    pub const fn is_optional(&self) -> bool {
        true
    }

    fn warm_up_stream_writer(&self, ty: &Type) -> Result<()> {
        let result = self
            .stream_writer_generator
            .generate(ty, &self.default_options);
        self.log_exception(
            result,
            "Cannot generate \"json\" stream writer for \"{type}\": {exception}",
            ty,
        )
    }

    fn warm_up_stream_readers(&self, ty: &Type) -> Result<()> {
        let result = self
            .stream_reader_generator
            .generate(ty, false, &self.default_options);
        self.log_exception(
            result,
            "Cannot generate \"json\" string stream reader for \"{type}\": {exception}",
            ty,
        )?;
        let result = self
            .stream_reader_generator
            .generate(ty, true, &self.default_options);
        self.log_exception(
            result,
            "Cannot generate \"json\" resource stream reader for \"{type}\": {exception}",
            ty,
        )
    }

    /// `catch (ExceptionInterface $e) { $this->logger->debug(...) }`.
    fn log_exception<T>(&self, result: Result<T>, message: &str, ty: &Type) -> Result<()> {
        match result {
            Ok(_) => Ok(()),
            Err(error) if error.class() == Class::Php => Err(error),
            Err(error) => {
                if let Some(logger) = &self.logger {
                    logger.debug(
                        message,
                        context([
                            ("type", ContextValue::from(ty.to_string().as_str())),
                            ("exception", ContextValue::Exception(Arc::new(error))),
                        ]),
                    );
                }
                Ok(())
            }
        }
    }
}
