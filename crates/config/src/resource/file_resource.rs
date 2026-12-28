//! Port of Symfony\Component\Config\Resource\FileResource.php: a file,
//! fresh while its modification time is before the timestamp, or the same
//! with the content the file had when the resource was created.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Resource/FileResource.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_finder::fs;

use super::{
    ResourceInterface, SelfCheckingResourceInterface, hash_file, is_reproducible_build,
    optional_string_property, resolve, string_property, time,
};
use crate::{Class, Error};

pub const CLASS: &str = "Symfony\\Component\\Config\\Resource\\FileResource";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileResource {
    resource: Vec<u8>,
    hash: Option<Vec<u8>>,
}

impl FileResource {
    /// `new FileResource($resource)`: the real path, or the path as given
    /// when only a stream wrapper finds it.
    pub fn new(resource: &[u8]) -> Result<Self, Error> {
        let Some(resolved) = resolve(resource) else {
            let mut message = b"The file \"".to_vec();
            message.extend_from_slice(resource);
            message.extend_from_slice(b"\" does not exist.");
            return Err(Error::new(Class::InvalidArgument, message));
        };

        // mtimes have a one-second resolution: remember the content of recently modified files to tell if they change again in the same second
        // Reproducible builds skip this: whether a file is recent depends on when the build runs
        let recent =
            !is_reproducible_build() && time() - 1 <= fs::stat(&resolved).map_or(0, |s| s.mtime);
        let hash = if recent { hash_file(&resolved) } else { None };

        Ok(Self {
            resource: resolved,
            hash,
        })
    }

    /// The resource `unserialize()` restores from [`ResourceInterface::serialize`].
    pub fn from_serialized(data: &PhpArray) -> Result<Self, Error> {
        Ok(Self {
            resource: string_property(data, CLASS, "resource")?,
            hash: optional_string_property(data, CLASS, "hash")?,
        })
    }

    /// `getResource()`: the canonicalized, absolute path.
    pub fn get_resource(&self) -> &[u8] {
        &self.resource
    }
}

impl ResourceInterface for FileResource {
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn class(&self) -> &str {
        CLASS
    }

    fn to_string(&self) -> Vec<u8> {
        self.resource.clone()
    }

    fn serialize(&self) -> Result<PhpArray, Error> {
        let mut data = php_array!["resource" => Value::string(self.resource.clone())];

        if let Some(hash) = &self.hash {
            data.insert("hash", Value::string(hash.clone()));
        }

        Ok(data)
    }

    fn as_self_checking(&self) -> Option<&dyn SelfCheckingResourceInterface> {
        Some(self)
    }
}

impl SelfCheckingResourceInterface for FileResource {
    fn is_fresh(&self, timestamp: i64) -> Result<bool, Error> {
        let Some(stat) = fs::stat(&self.resource) else {
            return Ok(false);
        };

        if stat.mtime != timestamp {
            return Ok(stat.mtime < timestamp);
        }

        // mtimes have a one-second resolution: a file modified in the same second as $timestamp may have changed after being loaded
        Ok(self.hash.is_some() && self.hash == hash_file(&self.resource))
    }
}
