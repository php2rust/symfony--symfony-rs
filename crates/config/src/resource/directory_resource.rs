//! Port of Symfony\Component\Config\Resource\DirectoryResource.php: a
//! directory and its contents (optionally only the files whose basename
//! matches a pattern), fresh while nothing in it is newer than the
//! timestamp, and what has the same modification time is as it was when the
//! resource was created.
//!
//! `getMTimes()` walks the tree as `RecursiveDirectoryIterator` with
//! `SELF_FIRST` does: every entry, symbolic links to directories listed
//! but not entered, a broken link skipped. The `.` entries it also lists
//! carry the mtime of a directory already checked, so they are not
//! stated again. A directory that cannot be opened is SPL's
//! `UnexpectedValueException`. The pattern is a PHP regex run by
//! `php-pcre`; one it cannot compile matches nothing, as `preg_match()`
//! returning false does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Resource/DirectoryResource.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array, serialize};
use symfony_finder::fs;

use super::{
    ResourceInterface, SelfCheckingResourceInterface, hash_file, is_reproducible_build,
    optional_string_property, resolve, scandir, string_property, xxh128,
};
use crate::{Class, Error, php};

pub const CLASS: &str = "Symfony\\Component\\Config\\Resource\\DirectoryResource";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryResource {
    resource: Vec<u8>,
    pattern: Option<Vec<u8>>,
    hash: Option<Vec<u8>>,
}

/// What a pattern keeps of the files of the directory.
enum Filter {
    All,
    Matching(php2rs_compatibility_tools::regex::Pcre),
    /// A pattern PHP cannot compile.
    Invalid,
}

impl Filter {
    /// `preg_match($this->pattern, $file->getBasename())`.
    fn keeps(&self, name: &[u8]) -> bool {
        match self {
            Self::All => true,
            Self::Matching(regex) => regex.is_match(name).unwrap_or(false),
            Self::Invalid => false,
        }
    }
}

impl DirectoryResource {
    /// `new DirectoryResource($resource, $pattern)`.
    pub fn new(resource: &[u8], pattern: Option<&[u8]>) -> Result<Self, Error> {
        match resolve(resource) {
            Some(resolved) if fs::is_dir(&resolved) => {
                let mut resource = Self {
                    resource: resolved,
                    pattern: pattern.map(<[u8]>::to_vec),
                    hash: None,
                };
                resource.hash = resource.hash_most_recent();
                Ok(resource)
            }
            _ => {
                let mut message = b"The directory \"".to_vec();
                message.extend_from_slice(resource);
                message.extend_from_slice(b"\" does not exist.");
                Err(Error::new(Class::InvalidArgument, message))
            }
        }
    }

    /// The resource `unserialize()` restores from [`ResourceInterface::serialize`].
    pub fn from_serialized(data: &PhpArray) -> Result<Self, Error> {
        Ok(Self {
            resource: string_property(data, CLASS, "resource")?,
            pattern: optional_string_property(data, CLASS, "pattern")?,
            hash: optional_string_property(data, CLASS, "hash")?,
        })
    }

    /// `getResource()`: the canonicalized, absolute path.
    pub fn get_resource(&self) -> &[u8] {
        &self.resource
    }

    /// `getPattern()`.
    pub fn get_pattern(&self) -> Option<&[u8]> {
        self.pattern.as_deref()
    }

    fn pattern_value(&self) -> Value {
        self.pattern
            .as_ref()
            .map_or(Value::Null, |p| Value::string(p.clone()))
    }

    /// What the pattern keeps of the files: a pattern PHP finds falsy
    /// (`$this->pattern &&`) keeps them all.
    fn filter(&self) -> Filter {
        match &self.pattern {
            Some(p) if php::truthy(&Value::string(p.clone())) => {
                php2rs_compatibility_tools::regex::Pcre::new(p)
                    .map_or(Filter::Invalid, Filter::Matching)
            }
            _ => Filter::All,
        }
    }

    /// The hash `__construct()` keeps: mtimes have a one-second resolution,
    /// so the content of the most recently modified entries tells if they
    /// change again in the same second.
    fn hash_most_recent(&self) -> Option<Vec<u8>> {
        // Reproducible builds skip this: which entries are the most recent depends on the checkout
        if is_reproducible_build() || matches!(self.filter(), Filter::Invalid) {
            return None;
        }

        let mut mtimes: Vec<(Vec<u8>, i64)> = Vec::new();
        self.visit_mtimes(&mut |path, mtime| {
            mtimes.push((path.to_vec(), mtime));
            true
        })
        .ok()?;
        let most_recent = mtimes.iter().map(|(_, mtime)| *mtime).max()?;

        hash_entries(
            mtimes
                .into_iter()
                .filter(|(_, mtime)| *mtime == most_recent)
                .map(|(path, _)| path)
                .collect(),
        )
    }

    /// `getMTimes()`: gives `visit` the path and the modification time of
    /// the directory and of each entry in it, until it answers false.
    fn visit_mtimes(&self, visit: &mut dyn FnMut(&[u8], i64) -> bool) -> Result<bool, Error> {
        let own = fs::stat(&self.resource).map_or(0, |s| s.mtime);
        Ok(
            visit(&self.resource, own)
                && self.visit_under(&self.resource, &self.filter(), visit)?,
        )
    }

    fn visit_under(
        &self,
        dir: &[u8],
        filter: &Filter,
        visit: &mut dyn FnMut(&[u8], i64) -> bool,
    ) -> Result<bool, Error> {
        let names = match fs::read_dir(dir) {
            Ok(names) => names,
            // CATCH_GET_CHILD: an unreadable subdirectory is skipped
            Err(_) if dir != self.resource => return Ok(true),
            Err(reason) => {
                return Err(Error::new(
                    Class::UnexpectedValue,
                    format!(
                        "RecursiveDirectoryIterator::__construct({}): Failed to open directory: {reason}",
                        String::from_utf8_lossy(dir)
                    ),
                ));
            }
        };
        for name in names {
            let mut path = dir.to_vec();
            if !path.ends_with(b"/") {
                path.push(b'/');
            }
            path.extend_from_slice(&name);

            let stat = fs::stat(&path);
            let is_file = stat.is_some_and(|s| s.is_file());
            // if regex filtering is enabled only check matching files
            if is_file && !filter.keeps(&name) {
                continue;
            }

            // for broken links
            let Some(stat) = stat else {
                continue;
            };

            if !visit(&path, stat.mtime) {
                return Ok(false);
            }

            // RecursiveDirectoryIterator enters directories, not links to
            // them.
            if stat.is_dir() && !fs::is_link(&path) && !self.visit_under(&path, filter, visit)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// `hashEntries()`: the names of the entries of directories and the content
/// of files; `None` when one of them cannot be read.
fn hash_entries(mut paths: Vec<Vec<u8>>) -> Option<Vec<u8>> {
    paths.sort_unstable();
    let mut hashed = Vec::new();

    for path in paths {
        let content = if fs::is_dir(&path) {
            scandir(&path)?.join(&0)
        } else {
            hash_file(&path)?
        };

        hashed.extend_from_slice(&path);
        hashed.push(0);
        hashed.extend_from_slice(&content);
        hashed.push(0);
    }

    Some(xxh128(&hashed))
}

impl ResourceInterface for DirectoryResource {
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn class(&self) -> &str {
        CLASS
    }

    /// `hash('xxh128', serialize([$this->resource, $this->pattern]))`.
    fn to_string(&self) -> Vec<u8> {
        let data = Value::Array(PhpArray::list([
            Value::string(self.resource.clone()),
            self.pattern_value(),
        ]));
        xxh128(serialize::serialize(&data).as_bytes())
    }

    fn serialize(&self) -> Result<PhpArray, Error> {
        let mut data = php_array![
            "resource" => Value::string(self.resource.clone()),
            "pattern" => self.pattern_value(),
        ];

        if let Some(hash) = &self.hash {
            data.insert("hash", Value::string(hash.clone()));
        }

        Ok(data)
    }

    fn as_self_checking(&self) -> Option<&dyn SelfCheckingResourceInterface> {
        Some(self)
    }
}

impl SelfCheckingResourceInterface for DirectoryResource {
    fn is_fresh(&self, timestamp: i64) -> Result<bool, Error> {
        if !fs::is_dir(&self.resource) {
            return Ok(false);
        }

        let mut paths = Vec::new();
        // early return if an entry was modified after the passed timestamp
        let none_newer = self.visit_mtimes(&mut |path, mtime| {
            if timestamp == mtime {
                paths.push(path.to_vec());
            }
            mtime <= timestamp
        })?;

        // mtimes have a one-second resolution: entries modified in the same second as $timestamp may have changed after being loaded
        Ok(none_newer
            && (paths.is_empty() || (self.hash.is_some() && self.hash == hash_entries(paths))))
    }
}
