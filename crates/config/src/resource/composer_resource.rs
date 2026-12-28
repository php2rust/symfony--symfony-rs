//! Port of Symfony\Component\Config\Resource\ComposerResource.php: tracks
//! the PHP version and Composer dependencies.
//!
//! PHP finds the Composer autoloaders by reflecting the declared
//! `ComposerAutoloaderInit*` classes; here the program registers their
//! vendor directories ([`crate::composer::set_autoloader_vendors`]). A
//! vendor directory counts when its `composer/installed.json` is a file,
//! with that file's modification time (`false` when it cannot be read).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Resource/ComposerResource.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_finder::fs;

use super::{ResourceInterface, SelfCheckingResourceInterface};
use crate::{Class, Error};

pub const CLASS: &str = "Symfony\\Component\\Config\\Resource\\ComposerResource";

/// The vendor directories and their `installed.json` modification times
/// (`private array $vendors`): an `int`, or `false`.
type Vendors = Vec<(Vec<u8>, Value)>;

/// `ComposerResource` (`@final`).
#[derive(Debug, Clone, PartialEq)]
pub struct ComposerResource {
    vendors: Vendors,
}

/// `self::refresh()`: the runtime vendors.
fn runtime_vendors() -> Vendors {
    let mut vendors: Vendors = Vec::new();
    for vendor in crate::composer::autoloader_vendors() {
        let mut installed = vendor.clone();
        installed.extend_from_slice(b"/composer/installed.json");
        if fs::is_file(&installed) {
            let mtime = fs::stat(&installed).map_or(Value::Bool(false), |s| Value::Int(s.mtime));
            // self::$runtimeVendors[$v] = ...: a later autoloader of the
            // same directory replaces the value in place.
            match vendors.iter_mut().find(|(v, _)| *v == vendor) {
                Some(entry) => entry.1 = mtime,
                None => vendors.push((vendor, mtime)),
            }
        }
    }
    vendors
}

impl Default for ComposerResource {
    fn default() -> Self {
        Self::new()
    }
}

impl ComposerResource {
    /// `new ComposerResource()`.
    pub fn new() -> Self {
        Self {
            vendors: runtime_vendors(),
        }
    }

    /// The resource `unserialize()` restores from
    /// [`ResourceInterface::serialize`].
    pub fn from_serialized(data: &PhpArray) -> Result<Self, Error> {
        match data.get(&Key::from("vendors")) {
            Some(Value::Array(vendors)) => Ok(Self {
                vendors: vendors
                    .iter()
                    .map(|(key, value)| (key.bytes().into_owned(), value.clone()))
                    .collect(),
            }),
            Some(other) => Err(Error::new(
                Class::TypeError,
                format!(
                    "Cannot assign {} to property {CLASS}::$vendors of type array",
                    other.debug_type()
                ),
            )),
            None => Err(Error::new(
                Class::Error,
                format!(
                    "Typed property {CLASS}::$vendors must not be accessed before initialization"
                ),
            )),
        }
    }

    /// `getVendors()`.
    pub fn get_vendors(&self) -> Vec<Vec<u8>> {
        self.vendors.iter().map(|(v, _)| v.clone()).collect()
    }
}

impl ResourceInterface for ComposerResource {
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn class(&self) -> &str {
        CLASS
    }

    fn to_string(&self) -> Vec<u8> {
        CLASS.as_bytes().to_vec()
    }

    fn serialize(&self) -> Result<PhpArray, Error> {
        let mut vendors = PhpArray::new();
        for (vendor, mtime) in &self.vendors {
            vendors.insert(Key::from_bytes(vendor), mtime.clone());
        }
        Ok(php_array!["vendors" => Value::Array(vendors)])
    }

    fn as_self_checking(&self) -> Option<&dyn SelfCheckingResourceInterface> {
        Some(self)
    }
}

impl SelfCheckingResourceInterface for ComposerResource {
    /// `array_values(self::$runtimeVendors) === array_values($this->vendors)`.
    fn is_fresh(&self, _timestamp: i64) -> Result<bool, Error> {
        let runtime = runtime_vendors();
        Ok(runtime.len() == self.vendors.len()
            && runtime
                .iter()
                .zip(&self.vendors)
                .all(|((_, a), (_, b))| a.identical(b)))
    }
}
