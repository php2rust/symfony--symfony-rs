//! Port of Symfony\Component\Config\Resource\ResourceInterface.php and
//! SelfCheckingResourceInterface.php, and the resources that watch the
//! filesystem: `FileResource`, `FileExistenceResource`, `DirectoryResource` and
//! `GlobResource`.
//!
//! A resource is a [`ResourceInterface`] trait object. `__toString()` is
//! [`ResourceInterface::to_string`]; `__serialize()` is
//! [`ResourceInterface::serialize`], the array PHP's `serialize()` stores
//! for the object (`ConfigCache`'s meta file writes it).
//! Each resource's `from_serialized()` is what `unserialize()` restores.
//!
//! Paths are bytes and the filesystem is symfony-finder's
//! (`symfony_finder::fs`), `/` being `DIRECTORY_SEPARATOR` as on Linux.
//! A stat that fails is PHP's `false` (its warnings are suppressed with
//! `@` upstream, or not observable).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Resource/ResourceInterface.php Resource/SelfCheckingResourceInterface.php

use std::cell::Cell;
use std::fmt;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::{Class, Error};

pub mod class_existence_resource;
pub mod class_index;
pub mod composer_resource;
pub mod directory_resource;
pub mod file_existence_resource;
pub mod file_resource;
pub mod glob_resource;
pub mod reflection_class_resource;
pub mod resource_object;
pub mod self_checking_resource_checker;
pub mod skipping_resource_checker;

pub use class_existence_resource::ClassExistenceResource;
pub use composer_resource::ComposerResource;
pub use directory_resource::DirectoryResource;
pub use file_existence_resource::FileExistenceResource;
pub use file_resource::FileResource;
pub use glob_resource::GlobResource;
pub use reflection_class_resource::{ReflectedClass, ReflectionClassResource};
pub use resource_object::ResourceObject;
pub use self_checking_resource_checker::SelfCheckingResourceChecker;
pub use skipping_resource_checker::SkippingResourceChecker;

/// `ResourceInterface`: a resource whose freshness a cache checks.
pub trait ResourceInterface: Send + Sync + fmt::Debug {
    /// The class name, as `$resource::class` gives it.
    fn class(&self) -> &str;

    /// `__toString()`: a string that uniquely identifies the resource.
    fn to_string(&self) -> Vec<u8>;

    /// `__serialize()`: the properties `serialize()` stores.
    fn serialize(&self) -> Result<PhpArray, Error>;

    /// `instanceof SelfCheckingResourceInterface`.
    fn as_self_checking(&self) -> Option<&dyn SelfCheckingResourceInterface> {
        None
    }

    /// The resource as `Any`, for a checker that reads the properties of
    /// its own resource class (`$resource->getParameters()`).
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        None
    }
}

/// The class name of [`SelfCheckingResourceInterface`].
pub const SELF_CHECKING_RESOURCE_INTERFACE: &str =
    "Symfony\\Component\\Config\\Resource\\SelfCheckingResourceInterface";

/// `SelfCheckingResourceInterface`: a resource that knows whether it is
/// fresh.
pub trait SelfCheckingResourceInterface: ResourceInterface {
    /// `isFresh($timestamp)`: whether the resource has not been updated
    /// since the given timestamp.
    fn is_fresh(&self, timestamp: i64) -> Result<bool, Error>;
}

/// `realpath($resource) ?: (file_exists($resource) ? $resource : false)`.
/// PHP's `realpath('')` is the working directory, and `realpath()` knows
/// no stream wrappers, `file://` included: such a path is kept as given.
pub(crate) fn resolve(path: &[u8]) -> Option<Vec<u8>> {
    use symfony_finder::fs;
    let real = if path.is_empty() {
        fs::realpath(b".")
    } else if fs::scheme(path).is_some() {
        None
    } else {
        fs::realpath(path)
    };
    real.or_else(|| fs::file_exists(path).then(|| path.to_vec()))
}

/// The property `name` of a serialized resource, which must be a string.
pub(crate) fn string_property(data: &PhpArray, class: &str, name: &str) -> Result<Vec<u8>, Error> {
    match data.get(&Key::from(name)) {
        Some(Value::String(s)) => Ok(s.as_bytes().to_vec()),
        Some(other) => Err(Error::new(
            Class::TypeError,
            format!(
                "Cannot assign {} to property {class}::${name} of type string",
                other.debug_type()
            ),
        )),
        None => Err(Error::new(
            Class::Error,
            format!("Typed property {class}::${name} must not be accessed before initialization"),
        )),
    }
}

thread_local! {
    static REPRODUCIBLE: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Sets whether `$_SERVER['SOURCE_DATE_EPOCH']` is set, for the resources
/// this thread creates; `None` is the process's environment again.
pub fn set_reproducible_build(reproducible: Option<bool>) {
    REPRODUCIBLE.with(|r| r.set(reproducible));
}

/// `isset($_SERVER['SOURCE_DATE_EPOCH'])`: a reproducible build leaves out
/// what differs from one checkout to another.
pub(crate) fn is_reproducible_build() -> bool {
    REPRODUCIBLE
        .with(Cell::get)
        .unwrap_or_else(|| std::env::var_os("SOURCE_DATE_EPOCH").is_some())
}

/// The property `name` of a serialized resource: a string or null, null
/// when it is left out (its default).
pub(crate) fn optional_string_property(
    data: &PhpArray,
    class: &str,
    name: &str,
) -> Result<Option<Vec<u8>>, Error> {
    match data.get(&Key::from(name)) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => string_property(data, class, name).map(Some),
    }
}

/// `@hash_file('xxh128', $path)`.
pub(crate) fn hash_file(path: &[u8]) -> Option<Vec<u8>> {
    symfony_finder::fs::read(path).ok().map(|c| xxh128(&c))
}

/// `@scandir($path)`: the names of the entries, "." and ".." included, in
/// PHP's order.
pub(crate) fn scandir(path: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut names = symfony_finder::fs::read_dir(path).ok()?;
    names.extend([b".".to_vec(), b"..".to_vec()]);
    names.sort_unstable();
    Some(names)
}

/// `time()`: a test can mock the clock, as phpunit-bridge's `ClockMock`
/// does.
pub(crate) use php2rs_compatibility_tools::value::clock::time;

/// `hash('xxh128', $data)`.
pub fn xxh128(data: &[u8]) -> Vec<u8> {
    format!("{:032x}", twox_hash::XxHash3_128::oneshot(data)).into_bytes()
}
