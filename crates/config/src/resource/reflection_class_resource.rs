//! Port of Symfony\Component\Config\Resource\ReflectionClassResource.php:
//! fresh while the files of a class are there and its reflected signature
//! is unchanged.
//!
//! A [`ReflectedClass`] stands for the `\ReflectionClass`: the class's
//! name, the files that declare it, its parents, interfaces and traits
//! (`loadFiles()`), and the hash of its signature (`computeHash()`), as
//! the converter computes them from the PHP source at build time (PLAN.md
//! decision 17). When a file is newer than the timestamp, the signature
//! hash of the running application's [`class_index`](super::class_index)
//! is compared with the one recorded; an index that knows the class but
//! not its hash has it fixed at build time, so the class is unchanged.
//! Methods declared in excluded vendors leave the signature at build
//! time, as upstream skips them.
//!
//! Symfony source copyright (c) Nicolas Grekas; distributed under MIT.
//!
//! Upstream: symfony/config Resource/ReflectionClassResource.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_finder::fs;

use super::class_index::{ClassState, class_state, signature_hash};
use super::{ResourceInterface, SelfCheckingResourceInterface, string_property};
use crate::{Class, Error};

pub const CLASS: &str = "Symfony\\Component\\Config\\Resource\\ReflectionClassResource";

/// What a `\ReflectionClass` gives the resource.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReflectedClass {
    /// `$classReflector->name`.
    pub name: String,
    /// The files of the class, its interfaces, its parent classes and the
    /// traits of each, in `loadFiles()`'s order.
    pub files: Vec<Vec<u8>>,
    /// `computeHash()`'s xxh128 hash of the signature.
    pub hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReflectionClassResource {
    files: Vec<Vec<u8>>,
    class_name: String,
    excluded_vendors: Vec<Vec<u8>>,
    hash: String,
}

/// Whether `file` is under `vendor` (the next byte a `/`).
fn in_vendor(file: &[u8], vendor: &[u8]) -> bool {
    file.starts_with(vendor) && file.get(vendor.len()) == Some(&b'/')
}

impl ReflectionClassResource {
    /// `new ReflectionClassResource($classReflector, $excludedVendors)`,
    /// with the files `loadFiles()` keeps: the existing ones outside the
    /// excluded vendors.
    pub fn new(class: &ReflectedClass, excluded_vendors: &[Vec<u8>]) -> Self {
        let mut files: Vec<Vec<u8>> = Vec::new();
        for file in &class.files {
            if fs::is_file(file)
                && !excluded_vendors.iter().any(|v| in_vendor(file, v))
                && !files.contains(file)
            {
                files.push(file.clone());
            }
        }
        Self {
            files,
            class_name: class.name.clone(),
            excluded_vendors: excluded_vendors.to_vec(),
            hash: class.hash.clone(),
        }
    }

    /// The resource `unserialize()` restores from
    /// [`ResourceInterface::serialize`].
    pub fn from_serialized(data: &PhpArray) -> Result<Self, Error> {
        let strings = |name: &str, keys: bool| -> Result<Vec<Vec<u8>>, Error> {
            match data.get(&Key::from(name)) {
                Some(Value::Array(items)) => Ok(items
                    .iter()
                    .filter_map(|(k, v)| {
                        if keys {
                            Some(k.bytes().to_vec())
                        } else {
                            v.to_php_string().map(|s| s.as_bytes().to_vec())
                        }
                    })
                    .collect()),
                other => Err(Error::new(
                    Class::TypeError,
                    format!(
                        "Cannot assign {} to property {CLASS}::${name} of type array",
                        other.map_or_else(|| "null".to_owned(), Value::debug_type)
                    ),
                )),
            }
        };
        Ok(Self {
            files: strings("files", true)?,
            class_name: String::from_utf8_lossy(&string_property(data, CLASS, "className")?)
                .into_owned(),
            excluded_vendors: strings("excludedVendors", false)?,
            hash: String::from_utf8_lossy(&string_property(data, CLASS, "hash")?).into_owned(),
        })
    }

    /// `computeHash() === $this->hash`: the class is still there and its
    /// signature is the recorded one.
    fn unchanged(&self) -> bool {
        if class_state(&self.class_name) != ClassState::Exists {
            return false;
        }
        signature_hash(&self.class_name).is_none_or(|hash| hash == self.hash)
    }
}

impl ResourceInterface for ReflectionClassResource {
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn class(&self) -> &str {
        CLASS
    }

    fn to_string(&self) -> Vec<u8> {
        format!("reflection.{}", self.class_name).into_bytes()
    }

    fn serialize(&self) -> Result<PhpArray, Error> {
        let mut files = PhpArray::new();
        for file in &self.files {
            files.insert(
                Key::from(php2rs_compatibility_tools::value::PhpString::from(
                    file.clone(),
                )),
                Value::Null,
            );
        }
        Ok(php_array![
            "files" => Value::Array(files),
            "className" => self.class_name.as_str(),
            "excludedVendors" => Value::Array(PhpArray::list(
                self.excluded_vendors
                    .iter()
                    .map(|v| Value::from(php2rs_compatibility_tools::value::PhpString::from(v.clone()))),
            )),
            "hash" => self.hash.as_str(),
        ])
    }

    fn as_self_checking(&self) -> Option<&dyn SelfCheckingResourceInterface> {
        Some(self)
    }
}

impl SelfCheckingResourceInterface for ReflectionClassResource {
    fn is_fresh(&self, timestamp: i64) -> Result<bool, Error> {
        for file in &self.files {
            let Some(stat) = fs::stat(file) else {
                return Ok(false);
            };
            if stat.mtime >= timestamp {
                return Ok(self.unchanged());
            }
        }
        Ok(true)
    }
}
