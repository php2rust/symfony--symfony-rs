//! Port of Symfony\Component\KeyManagement\Bridge\Flysystem\FlysystemKeyLoader.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/flysystem-key-management FlysystemKeyLoader.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown};
use symfony_key_management::exception::{
    Result, invalid_argument, key_not_found, runtime_from, text,
};
use symfony_key_management::key_loader::KeyLoaderInterface;
use symfony_key_management::key_material::not_serializable;
use symfony_service_contracts::ResetInterface;
use zeroize::Zeroizing;

use crate::{FilesystemReader, ReadError};

type Keys = Vec<(PhpString, Zeroizing<Vec<u8>>)>;

/// `final class FlysystemKeyLoader`: each key is the content, unchanged, of
/// `<directory>/<keyId><extension>` in the storage. A key is read once; no
/// dump of the loader prints it.
pub struct FlysystemKeyLoader {
    flysystem: Arc<dyn FilesystemReader>,
    directory: PhpString,
    extension: PhpString,
    keys: Mutex<Keys>,
}

impl fmt::Debug for FlysystemKeyLoader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FlysystemKeyLoader")
            .field("directory", &self.directory)
            .field("extension", &self.extension)
            .finish_non_exhaustive()
    }
}

/// `__clone()`: the clone reads its keys again.
impl Clone for FlysystemKeyLoader {
    fn clone(&self) -> Self {
        Self::new(
            Arc::clone(&self.flysystem),
            self.directory.clone(),
            self.extension.clone(),
        )
    }
}

impl FlysystemKeyLoader {
    /// `FlysystemKeyLoader::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\Flysystem\\FlysystemKeyLoader";

    /// `new FlysystemKeyLoader($flysystem, $directory, $extension)`.
    pub fn new(
        flysystem: Arc<dyn FilesystemReader>,
        directory: impl Into<PhpString>,
        extension: impl Into<PhpString>,
    ) -> Self {
        Self {
            flysystem,
            directory: directory.into(),
            extension: extension.into(),
            keys: Mutex::default(),
        }
    }

    fn keys(&self) -> MutexGuard<'_, Keys> {
        self.keys.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$keys[$keyId] ?? null`.
    fn known(&self, key_id: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
        self.keys()
            .iter()
            .find(|(id, _)| id.as_bytes() == key_id)
            .map(|(_, key)| key.clone())
    }
}

impl ResetInterface for FlysystemKeyLoader {
    fn reset(&self) {
        self.keys().clear();
    }
}

impl KeyLoaderInterface for FlysystemKeyLoader {
    fn load(&self, key_id: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        // Flysystem turns a backslash into a slash before it resolves the
        // parent segments, so a backslash is refused first.
        let is_invalid = |segment: &[u8]| {
            matches!(segment, b"" | b"." | b"..")
                || segment.iter().any(|byte| matches!(byte, 0 | b'\\'))
        };
        if key_id.split(|byte| *byte == b'/').any(is_invalid) {
            return Err(invalid_argument(text(&[
                b"Invalid key id \"",
                key_id,
                b"\".",
            ])));
        }

        if let Some(key) = self.known(key_id) {
            return Ok(key);
        }

        let path = [
            self.directory.as_bytes(),
            b"/",
            key_id,
            self.extension.as_bytes(),
        ]
        .concat();
        let start = path.iter().take_while(|byte| **byte == b'/').count();

        // no lock here: the storage can take long, or call this loader
        let key = self
            .flysystem
            .read(path.get(start..).unwrap_or_default())
            .map_err(|e| match e {
                ReadError::UnableToReadFile(e) => key_not_found(key_id, Some(e)),
                ReadError::Filesystem(e) => runtime_from(
                    text(&[b"Failed to read key material for \"", key_id, b"\"."]),
                    e,
                ),
                ReadError::Other(e) => e,
            })?;
        let key = Zeroizing::new(key);

        let mut keys = self.keys();
        keys.retain(|(id, _)| id.as_bytes() != key_id);
        keys.push((key_id.into(), key.clone()));
        drop(keys);
        Ok(key)
    }
}

impl PhpObject for FlysystemKeyLoader {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn serialize_exception(&self) -> Option<Thrown> {
        Some(not_serializable(Self::CLASS))
    }
}
