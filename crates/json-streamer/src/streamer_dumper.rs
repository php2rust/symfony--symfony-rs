//! Port of symfony/json-streamer StreamerDumper.php.
//!
//! The generated stream writers and readers are PHP files, written as
//! upstream writes them. The Rust streams do not run them: they read the
//! same data model (see the crate README). Without a config cache
//! factory, a file is written once, when it does not exist. With one
//! (feature `config`), the file is written when the cache is not fresh,
//! with its `.meta` files; symfony-config has no
//! `ReflectionClassResource`, so the classes of the type add no
//! resource (the classes are compiled in and cannot change while the
//! program runs).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer StreamerDumper.php

use std::sync::Arc;

use php_value::Thrown;
use symfony_type_info::Type;

use crate::mapping::PropertyMetadataLoaderInterface;
use crate::{Error, Result};

/// A config cache factory the dumper writes through.
#[cfg(feature = "config")]
pub type CacheFactory = Arc<dyn symfony_config::ConfigCacheFactoryInterface + Send + Sync>;

/// Dumps generated code to a path.
pub struct StreamerDumper {
    #[expect(
        dead_code,
        reason = "upstream reads it for the config cache's ReflectionClassResources, which symfony-config does not have"
    )]
    property_metadata_loader: Arc<dyn PropertyMetadataLoaderInterface>,
    cache_dir: Vec<u8>,
    #[cfg(feature = "config")]
    cache_factory: Option<CacheFactory>,
}

/// A config error as the PHP exception it is.
#[cfg(feature = "config")]
fn config_error(error: &symfony_config::Error) -> Error {
    Error::php(Thrown::new(
        error.class().name(),
        String::from_utf8_lossy(error.get_message()).into_owned(),
        error.get_code(),
    ))
}

fn io_error(path: &[u8], error: &std::io::Error) -> Error {
    Error::php(Thrown::new(
        "Symfony\\Component\\Filesystem\\Exception\\IOException",
        format!(
            "Failed to write file \"{}\": {error}",
            String::from_utf8_lossy(path)
        ),
        0,
    ))
}

impl StreamerDumper {
    /// `new StreamerDumper($propertyMetadataLoader, $cacheDir)`.
    pub fn new(
        property_metadata_loader: Arc<dyn PropertyMetadataLoaderInterface>,
        cache_dir: impl Into<Vec<u8>>,
    ) -> Self {
        Self {
            property_metadata_loader,
            cache_dir: cache_dir.into(),
            #[cfg(feature = "config")]
            cache_factory: None,
        }
    }

    /// `new StreamerDumper($propertyMetadataLoader, $cacheDir,
    /// $cacheFactory)`.
    #[cfg(feature = "config")]
    #[must_use]
    pub fn with_cache_factory(mut self, cache_factory: Option<CacheFactory>) -> Self {
        self.set_cache_factory(cache_factory);
        self
    }

    #[cfg(feature = "config")]
    pub(crate) fn set_cache_factory(&mut self, cache_factory: Option<CacheFactory>) {
        self.cache_factory = cache_factory;
    }

    /// `dump($type, $path, $generateContent)`: writes what
    /// `generate_content` gives to `path`, unless the file exists.
    ///
    /// # Errors
    ///
    /// What `generate_content` fails with; Filesystem's `IOException`
    /// when the directory or the file cannot be written.
    pub fn dump(
        &self,
        _type: &Type,
        path: &[u8],
        generate_content: impl FnOnce() -> Result<String>,
    ) -> Result<()> {
        #[cfg(feature = "config")]
        if let Some(cache_factory) = &self.cache_factory {
            let mut generate_content = Some(generate_content);
            let mut failure = None;
            let result = cache_factory.cache(path, &mut |cache| {
                let Some(generate_content) = generate_content.take() else {
                    return Ok(());
                };
                match generate_content() {
                    Ok(content) => cache.write(content.as_bytes(), Some(&[])),
                    Err(error) => {
                        failure = Some(error);
                        Ok(())
                    }
                }
            });
            if let Some(error) = failure {
                return Err(error);
            }
            return result.map(drop).map_err(|e| config_error(&e));
        }
        let dir = php_value::path::to_path(&self.cache_dir)
            .ok_or_else(|| io_error(&self.cache_dir, &std::io::Error::other("invalid path")))?;
        if !dir.exists() {
            std::fs::create_dir_all(&dir).map_err(|e| io_error(&self.cache_dir, &e))?;
        }
        let file = php_value::path::to_path(path)
            .ok_or_else(|| io_error(path, &std::io::Error::other("invalid path")))?;
        if !file.exists() {
            let content = generate_content()?;
            std::fs::write(&file, content).map_err(|e| io_error(path, &e))?;
        }
        Ok(())
    }
}
