//! Port of Symfony\Component\Asset\VersionStrategy\StaticVersionStrategy.php:
//! one version for every asset, written with a `sprintf()` format.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset VersionStrategy/StaticVersionStrategy.php

use php2rs_compatibility_tools::value::{PhpString, Value};

use super::VersionStrategyInterface;
use crate::exception::{Class, Error, Result};

/// `class StaticVersionStrategy`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticVersionStrategy {
    version: Vec<u8>,
    format: Vec<u8>,
}

impl StaticVersionStrategy {
    /// `new StaticVersionStrategy($version, $format)`: an empty or missing
    /// format is `%s?%s` (the path, then the version).
    pub fn new(version: impl Into<Vec<u8>>, format: Option<&[u8]>) -> Self {
        let format = match format {
            Some(format) if !format.is_empty() && format != b"0" => format.to_vec(),
            _ => b"%s?%s".to_vec(),
        };
        Self {
            version: version.into(),
            format,
        }
    }
}

impl VersionStrategyInterface for StaticVersionStrategy {
    fn get_version(&self, _path: &[u8]) -> Result<Vec<u8>> {
        Ok(self.version.clone())
    }

    fn apply_version(&self, path: &[u8]) -> Result<Vec<u8>> {
        let (path, fragment) =
            path.split_at(path.iter().position(|&b| b == b'#').unwrap_or(path.len()));
        let format = if path.contains(&b'?') {
            let format = crate::php::str_replace(b"%s?", b"%s&", &self.format);
            crate::php::str_replace(b"%1$s?", b"%1$s&", &format)
        } else {
            self.format.clone()
        };
        let trimmed = crate::php::ltrim(path, b'/');
        let mut versionized = symfony_config::php::sprintf(
            &format,
            &[
                Value::from(PhpString::from(trimmed.to_vec())),
                Value::from(PhpString::from(self.get_version(path)?)),
            ],
        )
        .map_err(|e| Error::new(Class::PhpError, e.get_message().to_vec()))?;
        versionized.extend_from_slice(fragment);
        if path.first() == Some(&b'/') {
            return Ok([b"/".as_slice(), &versionized].concat());
        }

        Ok(versionized)
    }
}
