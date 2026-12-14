//! Port of symfony/json-streamer StreamerDumper.php.
//!
//! The generated stream writers and readers are PHP files, written as
//! upstream writes them. The Rust streams do not run them: they read the
//! same data model (see the crate README). Without a config cache
//! factory, a file is written once, when it does not exist.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer StreamerDumper.php

use std::sync::Arc;

use php_value::Thrown;
use symfony_type_info::Type;

use crate::mapping::PropertyMetadataLoaderInterface;
use crate::{Error, Result};

/// Dumps generated code to a path.
pub struct StreamerDumper {
    #[expect(
        dead_code,
        reason = "upstream reads it for the config cache resources, which the port does not take yet"
    )]
    property_metadata_loader: Arc<dyn PropertyMetadataLoaderInterface>,
    cache_dir: Vec<u8>,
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
        }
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
