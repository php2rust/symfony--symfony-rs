//! Port of Symfony\Component\Cache\Adapter\FilesystemTagAwareAdapter.php:
//! a [`FilesystemAdapter`](crate::filesystem_adapter::FilesystemAdapter)
//! that stores the tags of an item in its file (with the
//! [`TagAwareMarshaller`]) and the items of a tag as symbolic links in a
//! folder of the tag, under `tags/`. Invalidating a tag deletes the files
//! its links point to.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/FilesystemTagAwareAdapter.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_cache::Throwable;
use symfony_filesystem::php as fs;
use symfony_finder::fs as finder;

use crate::abstract_adapter::{AbstractAdapter, Backend};
use crate::abstract_tag_aware_adapter::{DeletedTags, TagData, TagStorage};
use crate::exception::Exception;
use crate::filesystem_adapter::{Filesystem, Unlink};
use crate::filesystem_common::FilesystemCommon;
use crate::marshaller::{self, MarshallerInterface};
use crate::tag_aware_marshaller::TagAwareMarshaller;
use crate::value_wrapper::Packed;
use crate::{PruneableInterface, TagAwareAdapterInterface};

/// `FilesystemTagAwareAdapter::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\FilesystemTagAwareAdapter";

/// `self::TAG_FOLDER`.
const TAG_FOLDER: &[u8] = b"tags";

/// The characters of the hashed directory names.
const CHARS: &[u8; 38] = b"+-ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// `FilesystemTagAwareAdapter`: an `AbstractTagAwareAdapter` over files.
pub type FilesystemTagAwareAdapter = AbstractAdapter<FilesystemTagAware>;

/// The storage of a [`FilesystemTagAwareAdapter`].
#[derive(Debug)]
pub struct FilesystemTagAware {
    /// The files of the items (`FilesystemTrait`).
    fs: Filesystem,
}

impl AbstractAdapter<FilesystemTagAware> {
    /// `new FilesystemTagAwareAdapter($namespace, $defaultLifetime,
    /// $directory, $marshaller)`: the marshaller is wrapped in a
    /// [`TagAwareMarshaller`].
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for a namespace with a
    /// character other than `[-+_.A-Za-z0-9]`.
    pub fn create(
        namespace: &[u8],
        default_lifetime: i64,
        directory: Option<&[u8]>,
        marshaller: Option<Arc<dyn MarshallerInterface>>,
    ) -> Result<Self, Throwable> {
        Self::new(
            FilesystemTagAware::new(CLASS, namespace, directory, marshaller)?,
            b"",
            default_lifetime,
        )
    }
}

/// `$path.$byte`.
fn join(path: &[u8], more: &[u8]) -> Vec<u8> {
    [path, more].concat()
}

/// `substr_replace($path, $replacement, -$len)`.
fn replace_tail(path: &[u8], replacement: &[u8], len: usize) -> Vec<u8> {
    join(&path[..path.len().saturating_sub(len)], replacement)
}

/// `@symlink($target, $link)`.
fn symlink(target: &[u8], link: &[u8]) -> bool {
    let (Some(target), Some(link)) = (
        php2rs_compatibility_tools::value::path::to_path(target),
        php2rs_compatibility_tools::value::path::to_path(link),
    ) else {
        return false;
    };
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(target, link);
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_file(target, link);
    made.is_ok()
}

/// `scandir($dir)` without `.` and `..`.
fn scandir(dir: &[u8]) -> Vec<Vec<u8>> {
    let Some(path) = php2rs_compatibility_tools::value::path::to_path(dir) else {
        return Vec::new();
    };
    std::fs::read_dir(path).map_or_else(
        |_| Vec::new(),
        |entries| {
            entries
                .flatten()
                .map(|e| php2rs_compatibility_tools::value::path::from_os_string(e.file_name()))
                .collect()
        },
    )
}

/// `realpath($path)` is not `false`: the path, and the file a link
/// points to, exist.
fn resolves(path: &[u8]) -> bool {
    finder::realpath(path).is_some()
}

impl FilesystemTagAware {
    /// The storage of a pool of class `class` (`static::class`, which the
    /// file names hash): `init($namespace, $directory)` with the
    /// marshaller wrapped in a [`TagAwareMarshaller`].
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for a namespace with a
    /// character other than `[-+_.A-Za-z0-9]`.
    pub fn new(
        class: &'static str,
        namespace: &[u8],
        directory: Option<&[u8]>,
        marshaller: Option<Arc<dyn MarshallerInterface>>,
    ) -> Result<Self, Throwable> {
        let marshaller: Arc<dyn MarshallerInterface> =
            Arc::new(TagAwareMarshaller::new(marshaller));
        Ok(Self {
            fs: Filesystem::init(class, namespace, directory, marshaller)?,
        })
    }

    /// The storage of a class that overrides `doUnlink($file)`.
    #[must_use]
    pub fn with_unlink(mut self, unlink: Unlink) -> Self {
        self.fs.set_unlink(unlink);
        self
    }

    /// `getFile($id)`: the file of an item.
    pub fn get_file(&self, id: &[u8]) -> Vec<u8> {
        self.common().get_file(id, false)
    }

    fn common(&self) -> &FilesystemCommon {
        self.fs.common()
    }

    /// `$this->directory.self::TAG_FOLDER.\DIRECTORY_SEPARATOR`.
    fn tags_directory(&self) -> Vec<u8> {
        let mut dir = join(self.common().directory(), TAG_FOLDER);
        dir.push(b'/');
        dir
    }

    /// `getTagFolder($tagId)`, with a trailing `/`.
    fn get_tag_folder(&self, tag_id: &[u8]) -> Vec<u8> {
        let mut folder = self
            .common()
            .get_file_in(tag_id, false, Some(&self.tags_directory()));
        folder.push(b'/');
        folder
    }

    /// The `$chars[$i]/$chars[$j]` directories of a hashed directory
    /// (which ends with a `/`), with the `$chars[$i]` one.
    fn hash_dirs(dir: &[u8]) -> impl Iterator<Item = (Vec<u8>, Vec<Vec<u8>>)> + '_ {
        CHARS.iter().map(move |&i| {
            let first = join(dir, &[i]);
            let second = CHARS.iter().map(|&j| join(&first, &[b'/', j])).collect();
            (first, second)
        })
    }
}

impl Backend for FilesystemTagAware {
    const CLASS: &'static str = CLASS;

    fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        self.fs.do_fetch(ids)
    }

    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        self.fs.do_have(id)
    }

    /// `doClear($namespace)`: the files, then for the root namespace the
    /// tag folders (renamed first, so links added meanwhile are kept).
    fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable> {
        let ok = self.fs.do_clear(namespace)?;
        if !ok || !namespace.is_empty() {
            return Ok(ok);
        }
        let suffix = self.common().tmp_suffix()?;
        for dir in FilesystemCommon::scan_hash_dir_in(&self.tags_directory()) {
            let renamed = replace_tail(&dir, &join(&suffix, b"_"), 9);
            let (dir, renamed) = if fs::rename(&dir, &renamed).value {
                (join(&renamed, b"/"), Some(renamed))
            } else {
                (join(&dir, b"/"), None)
            };
            for (first, second) in Self::hash_dirs(&dir) {
                if !finder::is_dir(&first) {
                    continue;
                }
                for d in second {
                    if !finder::is_dir(&d) {
                        continue;
                    }
                    for link in scandir(&d) {
                        let link = join(&d, &join(b"/", &link));
                        if renamed.is_some() || !resolves(&link) {
                            fs::unlink(&link);
                        }
                    }
                    if renamed.is_some() {
                        let _ = fs::rmdir(&d);
                    }
                }
                if renamed.is_some() {
                    let _ = fs::rmdir(&first);
                }
            }
            if let Some(renamed) = renamed {
                let _ = fs::rmdir(&renamed);
            }
        }
        Ok(ok)
    }

    fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        self.fs.do_delete(ids)
    }

    fn do_save(&self, values: &[(Vec<u8>, Packed)], lifetime: i64) -> Result<bool, Throwable> {
        let values: Vec<(Vec<u8>, Value)> = values
            .iter()
            .map(|(id, packed)| (id.clone(), marshaller::pack(packed)))
            .collect();
        Ok(self
            .do_save_tagged(&values, lifetime, &TagData::new(), &TagData::new())?
            .is_empty())
    }

    fn tag_storage(&self) -> Option<&dyn TagStorage> {
        Some(self)
    }

    fn prune_storage(&self) -> Option<bool> {
        Some(PruneableInterface::prune(self))
    }

    fn duplicate(&self) -> Self {
        Self {
            fs: self.fs.duplicate(),
        }
    }
}

impl TagStorage for FilesystemTagAware {
    /// `doSave()`: the files, then a link to each in the folders of its
    /// added tags; the links of its removed tags are deleted.
    fn do_save_tagged(
        &self,
        values: &[(Vec<u8>, Value)],
        lifetime: i64,
        add_tag_data: &TagData,
        remove_tag_data: &TagData,
    ) -> Result<Vec<Vec<u8>>, Throwable> {
        let mut failed = self.fs.do_save_values(values, lifetime)?;

        // Add Tags as symlinks
        for (tag_id, ids) in add_tag_data {
            let tag_folder = self.get_tag_folder(tag_id);
            for id in ids {
                if failed.contains(id) {
                    continue;
                }
                let file = self.common().get_file(id, false);
                let tag_link = self.common().get_file_in(id, true, Some(&tag_folder));
                if !symlink(&file, &tag_link) && !finder::is_link(&tag_link) {
                    fs::unlink(&file);
                    failed.push(id.clone());
                }
            }
        }

        // Unlink removed Tags
        for (tag_id, ids) in remove_tag_data {
            let tag_folder = self.get_tag_folder(tag_id);
            for id in ids {
                if failed.contains(id) {
                    continue;
                }
                fs::unlink(&self.common().get_file_in(id, false, Some(&tag_folder)));
            }
        }

        Ok(failed)
    }

    /// `doDeleteYieldTags()`: deletes the files, and reads the tags from
    /// the compact format of the [`TagAwareMarshaller`].
    fn do_delete_yield_tags(
        &self,
        ids: &[Vec<u8>],
        tags: &mut DeletedTags,
    ) -> Result<(), Throwable> {
        let mut failed = false;
        for id in ids {
            let file = self.common().get_file(id, false);
            if !finder::is_file(&file) {
                continue;
            }
            let Ok(data) = fs::file_get_contents(&file) else {
                failed = true;
                continue;
            };
            if !fs::unlink(&file) {
                failed = true;
                continue;
            }

            let mut lines = data.splitn(3, |&c| c == b'\n');
            let meta = lines.nth(2).unwrap_or_default();

            // detect the compact format used in marshall() using magic
            // numbers in the form 9D-..-..-..-..-00-..-..-..-5F
            if meta.len() > 13 && meta[0] == 0x9d && meta[5] == 0 && meta[9] == 0x5f {
                let tag_len = u32::from_be_bytes([0, meta[10], meta[11], meta[12]]) as usize;
                let list = &meta[13..meta.len().min(13 + tag_len)];
                let list = if list.is_empty() {
                    Vec::new()
                } else {
                    match self.fs.marshaller().unmarshall(list) {
                        Ok(Value::Array(list)) => list.iter().map(|(_, t)| t.clone()).collect(),
                        _ => Vec::new(),
                    }
                };
                tags.push((id.clone(), list));
            }
        }
        if failed {
            // Make deleteItems() retry deleting the items one by one
            return Err(Exception::cache("Failed to delete some keys."));
        }
        Ok(())
    }

    /// `doDeleteTagRelations()`: deletes the links.
    fn do_delete_tag_relations(&self, tag_data: &TagData) -> Result<bool, Throwable> {
        for (tag_id, ids) in tag_data {
            let tag_folder = self.get_tag_folder(tag_id);
            for id in ids {
                fs::unlink(&self.common().get_file_in(id, false, Some(&tag_folder)));
            }
        }
        Ok(true)
    }

    /// `doInvalidate()`: renames the folder of each tag, deletes the files
    /// its links point to and the links, then the folder.
    fn do_invalidate(&self, tag_ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        let mut ok = true;
        for tag_id in tag_ids {
            let mut tag_folder = self.get_tag_folder(tag_id);
            if !finder::is_dir(&tag_folder) {
                continue;
            }
            let suffix = self.common().tmp_suffix()?;
            let renamed = replace_tail(&tag_folder, &join(&suffix, b"_"), 10);
            let renamed = if fs::rename(&tag_folder, &renamed).value {
                tag_folder = join(&renamed, b"/");
                Some(renamed)
            } else {
                None
            };

            for item_link in FilesystemCommon::scan_hash_dir_in(&tag_folder) {
                if let Some(file) = finder::realpath(&item_link)
                    && !self.fs.do_unlink(&file)
                    && finder::file_exists(&file)
                {
                    ok = false;
                    if renamed.is_some() {
                        let link =
                            join(&self.get_tag_folder(tag_id), &item_link[tag_folder.len()..]);
                        let _ = fs::mkdir_recursive(
                            &php2rs_compatibility_tools::value::path::dirname(&link),
                            0o777,
                        );
                        fs::rename(&item_link, &link);
                    }

                    continue;
                }
                fs::unlink(&item_link);
            }

            let Some(renamed) = renamed else {
                continue;
            };
            for (first, second) in Self::hash_dirs(&tag_folder) {
                for d in second {
                    let _ = fs::rmdir(&d);
                }
                let _ = fs::rmdir(&first);
            }
            let _ = fs::rmdir(&renamed);
        }
        Ok(ok)
    }
}

impl PruneableInterface for FilesystemTagAware {
    /// `prune()`: the expired files, then the links that point nowhere
    /// and the empty tag folders.
    fn prune(&self) -> bool {
        let ok = PruneableInterface::prune(&self.fs);
        for dir in FilesystemCommon::scan_hash_dir_in(&self.tags_directory()) {
            let renamed = dir.last() == Some(&b'_');
            let dir = join(&dir, b"/");
            let mut keep_dir = false;
            for (first, second) in Self::hash_dirs(&dir) {
                if !finder::is_dir(&first) {
                    continue;
                }
                for d in second {
                    if !finder::is_dir(&d) {
                        continue;
                    }
                    for link in scandir(&d) {
                        let link = join(&d, &join(b"/", &link));
                        if !renamed && resolves(&link) {
                            keep_dir = true;
                        } else {
                            fs::unlink(&link);
                        }
                    }
                    if !keep_dir {
                        let _ = fs::rmdir(&d);
                    }
                }
                if !keep_dir {
                    let _ = fs::rmdir(&first);
                }
            }
            if !keep_dir {
                let _ = fs::rmdir(&dir);
            }
        }
        ok
    }
}

impl TagAwareAdapterInterface for FilesystemTagAwareAdapter {
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable> {
        self.invalidate_tags_of(tags)
    }
}

impl symfony_cache_contracts::TagAwareCacheInterface for FilesystemTagAwareAdapter {
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable> {
        self.invalidate_tags_of(tags)
    }
}

/// The classes and interfaces a `FilesystemTagAwareAdapter` is an
/// instance of.
const FILESYSTEM_TAG_AWARE_ADAPTER_TYPES: &[&str] = &[
    CLASS,
    "Symfony\\Component\\Cache\\Adapter\\AbstractTagAwareAdapter",
    "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapterInterface",
    "Symfony\\Contracts\\Cache\\TagAwareCacheInterface",
    "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
    "Symfony\\Contracts\\Cache\\NamespacedPoolInterface",
    "Psr\\Log\\LoggerAwareInterface",
    "Symfony\\Component\\Cache\\ResettableInterface",
    "Psr\\Cache\\CacheItemPoolInterface",
    "Symfony\\Contracts\\Cache\\CacheInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
    "Symfony\\Component\\Cache\\PruneableInterface",
];

/// A `FilesystemTagAwareAdapter` as a PHP object (a container service);
/// Rust code reads its pool with
/// [`pool_of()`](crate::dependency_injection::pool_of).
#[derive(Debug, Clone)]
pub struct FilesystemTagAwareAdapterObject(pub Arc<FilesystemTagAwareAdapter>);

impl php2rs_compatibility_tools::value::PhpObject for FilesystemTagAwareAdapterObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
        php2rs_compatibility_tools::value::PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        FILESYSTEM_TAG_AWARE_ADAPTER_TYPES
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = crate::abstract_adapter::object_methods();
        methods.push("invalidateTags".to_owned());
        methods
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        if name.eq_ignore_ascii_case("invalidateTags") {
            return Some(crate::object_methods::call_invalidate_tags(
                &*self.0,
                arguments.first(),
            ));
        }
        crate::abstract_adapter::call_object_method(&self.0, name, arguments)
    }
}
