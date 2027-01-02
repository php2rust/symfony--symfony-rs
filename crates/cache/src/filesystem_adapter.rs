//! Port of Symfony\Component\Cache\Adapter\FilesystemAdapter.php, with
//! `Traits/FilesystemTrait.php`: one file per item, which holds its
//! expiry, its key (`rawurlencode()`d) and the value the marshaller gave
//! (PHP's `serialize()` with the [`DefaultMarshaller`]), as upstream
//! writes them, so a pool can read files that PHP wrote and the other way
//! round (for the classes [`crate::marshaller`] can build).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/FilesystemAdapter.php Traits/FilesystemTrait.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_cache::Throwable;
use symfony_filesystem::php as fs;
use symfony_finder::fs as finder;

use crate::PruneableInterface;
use crate::abstract_adapter::{AbstractAdapter, Backend};
use crate::filesystem_common::FilesystemCommon;
use crate::marshaller::{self, DefaultMarshaller, MarshallerInterface, PhpException};
use crate::value_wrapper::Packed;

/// `FilesystemAdapter::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\FilesystemAdapter";

/// `FilesystemAdapter`: an [`AbstractAdapter`] over files.
pub type FilesystemAdapter = AbstractAdapter<Filesystem>;

/// The storage of a [`FilesystemAdapter`].
#[derive(Debug)]
pub struct Filesystem {
    /// `FilesystemCommonTrait`'s state.
    common: FilesystemCommon,
    /// `$this->marshaller`.
    marshaller: Arc<dyn MarshallerInterface>,
    /// The `doUnlink()` of a class that overrides it.
    unlink: Option<Unlink>,
}

/// `doUnlink($file)` of a class that overrides it: whether the file is
/// removed.
#[derive(Clone)]
pub struct Unlink(pub Arc<UnlinkFunction>);

/// `unlink($file)`.
pub type UnlinkFunction = dyn Fn(&[u8]) -> bool + Send + Sync;

impl std::fmt::Debug for Unlink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Unlink")
    }
}

impl AbstractAdapter<Filesystem> {
    /// `new FilesystemAdapter($namespace, $defaultLifetime, $directory,
    /// $marshaller)`. Errs when the namespace holds a character other than
    /// `[-+_.A-Za-z0-9]`.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for such a namespace.
    pub fn create(
        namespace: &[u8],
        default_lifetime: i64,
        directory: Option<&[u8]>,
        marshaller: Option<Arc<dyn MarshallerInterface>>,
    ) -> Result<Self, Throwable> {
        let marshaller = marshaller.unwrap_or_else(|| Arc::new(DefaultMarshaller::default()));
        Self::new(
            Filesystem::init(CLASS, namespace, directory, marshaller)?,
            b"",
            default_lifetime,
        )
    }
}

/// The lines of a file: the expiry (`(int) fgets($h)`), the key line
/// and the rest.
fn split_file(data: &[u8]) -> (i64, &[u8], &[u8]) {
    let (first, rest) = line(data);
    let (key, value) = line(rest);
    (
        php2rs_compatibility_tools::value::numeric::string_to_int(first),
        key,
        value,
    )
}

/// `fgets($h)`: a line with its `"\n"`, and what follows.
fn line(data: &[u8]) -> (&[u8], &[u8]) {
    data.iter()
        .position(|&c| c == b'\n')
        .map_or((data, &[][..]), |i| data.split_at(i + 1))
}

/// `rtrim($line)`.
fn rtrim(text: &[u8]) -> &[u8] {
    let end = text
        .iter()
        .rposition(|c| !b" \t\n\r\0\x0B".contains(c))
        .map_or(0, |i| i + 1);
    &text[..end]
}

impl Filesystem {
    /// The storage of a pool of class `class`: `init($namespace,
    /// $directory)` with the marshaller.
    pub(crate) fn init(
        class: &'static str,
        namespace: &[u8],
        directory: Option<&[u8]>,
        marshaller: Arc<dyn MarshallerInterface>,
    ) -> Result<Self, Throwable> {
        let common = FilesystemCommon::init(class, namespace, directory.unwrap_or_default())?;
        Ok(Self {
            common,
            marshaller,
            unlink: None,
        })
    }

    /// `FilesystemCommonTrait`'s state.
    pub(crate) const fn common(&self) -> &FilesystemCommon {
        &self.common
    }

    /// `$this->marshaller`.
    pub(crate) fn marshaller(&self) -> &dyn MarshallerInterface {
        &*self.marshaller
    }

    /// `doSave($values, $lifetime)` of `FilesystemTrait`: the ids that
    /// failed. Errs when one failed and the directory is not writable.
    pub(crate) fn do_save_values(
        &self,
        values: &[(Vec<u8>, Value)],
        lifetime: i64,
    ) -> Result<Vec<Vec<u8>>, Throwable> {
        let expires_at = if lifetime == 0 {
            0
        } else {
            php2rs_compatibility_tools::value::clock::time() + lifetime
        };
        let (values, mut failed) = self.marshaller.marshall(values)?;

        for (id, value) in values {
            let mut data = expires_at.to_string().into_bytes();
            data.push(b'\n');
            data.extend_from_slice(&php2rs_compatibility_tools::value::url::rawurlencode(&id));
            data.push(b'\n');
            data.extend_from_slice(&marshaller::php_bytes(value.as_bytes()));
            if !self
                .common
                .write(&self.common.get_file(&id, true), &data, Some(expires_at))?
            {
                failed.push(id);
            }
        }

        if !failed.is_empty()
            && let Some(e) = self.common.not_writable()
        {
            return Err(e);
        }
        Ok(failed)
    }

    /// The directory the files are in (with a trailing `/`).
    pub fn directory(&self) -> &[u8] {
        self.common.directory()
    }

    /// `getFile($id, $mkdir)`.
    pub fn get_file(&self, id: &[u8], mkdir: bool) -> Vec<u8> {
        self.common.get_file(id, mkdir)
    }

    /// `getFileKey($file)`: the key the second line of the file names.
    fn get_file_key(file: &[u8]) -> Vec<u8> {
        let Ok(data) = fs::file_get_contents(file) else {
            return Vec::new();
        };
        let (_, key, _) = split_file(&data);
        php2rs_compatibility_tools::value::url::rawurldecode(rtrim(key))
    }

    /// `doUnlink($file)`.
    pub(crate) fn do_unlink(&self, file: &[u8]) -> bool {
        self.unlink
            .as_ref()
            .map_or_else(|| fs::unlink(file), |unlink| (unlink.0)(file))
    }

    /// The `doUnlink()` of a class that overrides it.
    pub(crate) fn set_unlink(&mut self, unlink: Unlink) {
        self.unlink = Some(unlink);
    }
}

impl Backend for Filesystem {
    const CLASS: &'static str = CLASS;

    fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        let mut values = Vec::new();
        let now = php2rs_compatibility_tools::value::clock::time();
        for id in ids {
            let file = self.common.get_file(id, false);
            if !finder::is_file(&file) {
                continue;
            }
            let Ok(data) = fs::file_get_contents(&file) else {
                continue;
            };
            let (expires_at, key, value) = split_file(&data);
            if expires_at != 0 && now >= expires_at {
                let _ = fs::unlink(&file);
                continue;
            }
            let i = php2rs_compatibility_tools::value::url::rawurldecode(rtrim(key));
            if i == *id {
                let value = self
                    .marshaller
                    .unmarshall(&marshaller::from_php_bytes(value))?;
                let packed = marshaller::unpack(value).ok_or_else(|| {
                    Arc::new(PhpException {
                        class: "DomainException",
                        message: "Failed to unserialize values.".to_owned(),
                    }) as Throwable
                })?;
                values.push((id.clone(), packed));
            }
        }
        Ok(values)
    }

    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        let file = self.common.get_file(id, false);
        Ok(finder::is_file(&file)
            && (fs::filemtime(&file)
                .is_some_and(|mtime| mtime > php2rs_compatibility_tools::value::clock::time())
                || !self.do_fetch(&[id.to_vec()])?.is_empty()))
    }

    fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable> {
        Ok(self
            .common
            .do_clear(namespace, Self::get_file_key, |file| self.do_unlink(file)))
    }

    fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        Ok(self.common.do_delete(ids, |file| self.do_unlink(file)))
    }

    fn do_save(&self, values: &[(Vec<u8>, Packed)], lifetime: i64) -> Result<bool, Throwable> {
        let values: Vec<(Vec<u8>, Value)> = values
            .iter()
            .map(|(id, packed)| (id.clone(), marshaller::pack(packed)))
            .collect();
        Ok(self.do_save_values(&values, lifetime)?.is_empty())
    }

    fn prune_storage(&self) -> Option<bool> {
        Some(PruneableInterface::prune(self))
    }

    fn duplicate(&self) -> Self {
        Self {
            common: self.common.duplicate(),
            marshaller: Arc::clone(&self.marshaller),
            unlink: self.unlink.clone(),
        }
    }
}

impl PruneableInterface for Filesystem {
    /// `prune()`: deletes the files that expired.
    fn prune(&self) -> bool {
        let time = php2rs_compatibility_tools::value::clock::time();
        let mut pruned = true;
        for file in self.common.scan_hash_dir() {
            let Ok(data) = fs::file_get_contents(&file) else {
                continue;
            };
            let (expires_at, _, _) = split_file(&data);
            if expires_at != 0 && time >= expires_at {
                pruned = (fs::unlink(&file) || !finder::file_exists(&file)) && pruned;
            }
        }
        pruned
    }
}

/// The interfaces and parent classes of `FilesystemAdapter`.
pub const FILESYSTEM_ADAPTER_TYPES: &[&str] = &[
    CLASS,
    crate::abstract_adapter::CLASS,
    "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
    "Psr\\Cache\\CacheItemPoolInterface",
    "Symfony\\Contracts\\Cache\\CacheInterface",
    "Symfony\\Contracts\\Cache\\NamespacedPoolInterface",
    "Psr\\Log\\LoggerAwareInterface",
    "Symfony\\Component\\Cache\\ResettableInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
    "Symfony\\Component\\Cache\\PruneableInterface",
];

/// A `FilesystemAdapter` as a PHP object (a container service): the
/// methods of [`crate::abstract_adapter::call_object_method`] can be
/// called by name.
#[derive(Debug, Clone)]
pub struct FilesystemAdapterObject(pub Arc<FilesystemAdapter>);

impl php2rs_compatibility_tools::value::PhpObject for FilesystemAdapterObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
        php2rs_compatibility_tools::value::PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        FILESYSTEM_ADAPTER_TYPES
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        crate::abstract_adapter::object_methods()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        crate::abstract_adapter::call_object_method(&self.0, name, arguments)
    }
}
