//! Port of Symfony\Component\KeyManagement\KeyLoader\*.php: where the
//! local backends read their raw keys from.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management KeyLoader/KeyLoaderInterface.php KeyLoader/InMemoryKeyLoader.php KeyLoader/FilesystemKeyLoader.php

use std::fmt;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown};
use symfony_filesystem::{Filesystem, Path};
use zeroize::Zeroizing;

use crate::exception::{Result, invalid_argument, key_not_found, runtime_from, text};
use crate::key_material::not_serializable;

/// `interface KeyLoaderInterface`.
pub trait KeyLoaderInterface: fmt::Debug + Send + Sync {
    /// `load($keyId)`: the raw key.
    ///
    /// # Errors
    ///
    /// `KeyNotFoundException` for an unknown id, `RuntimeException` for a
    /// failure of the backend.
    fn load(&self, key_id: &[u8]) -> Result<Zeroizing<Vec<u8>>>;
}

/// `final class InMemoryKeyLoader`: keys given at construction. No dump of
/// it prints them.
pub struct InMemoryKeyLoader(Mutex<Vec<(PhpString, Zeroizing<Vec<u8>>)>>);

impl fmt::Debug for InMemoryKeyLoader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InMemoryKeyLoader").finish_non_exhaustive()
    }
}

impl InMemoryKeyLoader {
    /// `InMemoryKeyLoader::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\KeyLoader\\InMemoryKeyLoader";

    /// `new InMemoryKeyLoader($keys)`: a later key replaces an earlier one
    /// with the same id.
    pub fn new<K: Into<PhpString>, V: Into<Vec<u8>>>(
        keys: impl IntoIterator<Item = (K, V)>,
    ) -> Self {
        let mut map: Vec<(PhpString, Zeroizing<Vec<u8>>)> = Vec::new();
        for (id, key) in keys {
            let (id, key) = (id.into(), Zeroizing::new(key.into()));
            match map.iter_mut().find(|(known, _)| *known == id) {
                Some((_, slot)) => *slot = key,
                None => map.push((id, key)),
            }
        }
        Self(Mutex::new(map))
    }
}

impl KeyLoaderInterface for InMemoryKeyLoader {
    fn load(&self, key_id: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .find(|(id, _)| id.as_bytes() == key_id)
            .map(|(_, key)| key.clone())
            .ok_or_else(|| key_not_found(key_id, None))
    }
}

impl PhpObject for InMemoryKeyLoader {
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

/// `final class FilesystemKeyLoader`: each key is the content, unchanged,
/// of the file `<directory>/<keyId><extension>`. An id can name a
/// subdirectory, but it cannot leave the directory.
#[derive(Debug, Clone)]
pub struct FilesystemKeyLoader {
    directory: Vec<u8>,
    extension: PhpString,
    filesystem: Filesystem,
}

/// The exception of the Filesystem component as PHP's.
fn thrown(error: &symfony_filesystem::Error) -> Thrown {
    Thrown::new(error.class().name(), PhpString::from(error.message()), 0)
}

impl FilesystemKeyLoader {
    /// `FilesystemKeyLoader::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\KeyLoader\\FilesystemKeyLoader";

    /// `new FilesystemKeyLoader($directory, $extension)`.
    ///
    /// # Errors
    ///
    /// The Filesystem component's exception for a path from the home
    /// directory when none is known.
    pub fn new(directory: &[u8], extension: impl Into<PhpString>) -> Result<Self> {
        Ok(Self {
            directory: Path::canonicalize(directory).map_err(|e| thrown(&e))?,
            extension: extension.into(),
            filesystem: Filesystem::new(),
        })
    }
}

impl KeyLoaderInterface for FilesystemKeyLoader {
    fn load(&self, key_id: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let invalid = || invalid_argument(text(&[b"Invalid key id \"", key_id, b"\"."]));
        if key_id.contains(&0) {
            return Err(invalid());
        }
        let path = [
            &self.directory,
            &b"/"[..],
            key_id,
            self.extension.as_bytes(),
        ]
        .concat();
        let resolved = Path::canonicalize(&path).map_err(|e| thrown(&e))?;
        if !Path::is_base_path(&self.directory, &resolved).map_err(|e| thrown(&e))? {
            return Err(invalid());
        }
        if !self
            .filesystem
            .exists(&[&resolved])
            .map_err(|e| thrown(&e))?
        {
            return Err(key_not_found(key_id, None));
        }

        self.filesystem
            .read_file(&resolved)
            .map(Zeroizing::new)
            .map_err(|e| {
                let previous = thrown(&e);
                if e.is_io() {
                    runtime_from(
                        text(&[b"Failed to read key material for \"", key_id, b"\"."]),
                        previous,
                    )
                } else {
                    previous
                }
            })
    }
}
