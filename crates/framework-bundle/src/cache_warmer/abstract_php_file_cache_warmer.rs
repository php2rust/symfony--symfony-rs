//! Port of Symfony\Bundle\FrameworkBundle\CacheWarmer\AbstractPhpFileCacheWarmer.php:
//! `warmUp()` fills an `ArrayAdapter` (the subclass's `doWarmUp()`), then
//! writes its values to the `PhpArrayAdapter` file.
//!
//! PHP registers `ClassExistenceResource::throwOnRequiredClass()` as an
//! autoloader while `doWarmUp()` runs, so that a class that does not
//! exist throws; Rust has no autoloader: a class is declared in the
//! class table or does not exist. `ignoreAutoloadException()` is
//! [`ignore_autoload_exception`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle CacheWarmer/AbstractPhpFileCacheWarmer.php

use php_value::deep_clone::deep_clone;
use php_value::value::Thrown;
use php_value::{Key, PhpArray};
use symfony_cache::array_adapter::StoredValue;
use symfony_cache::null_adapter::NullAdapter;
use symfony_cache::php_array_adapter::PhpArrayAdapter;
use symfony_cache::{ArrayAdapter, Exception};
use symfony_type_info::class_table;

/// A cache error as the exception PHP throws.
pub(super) fn cache_thrown(error: &psr_cache::Throwable) -> Thrown {
    match Exception::of(error.as_ref()) {
        Some(exception) => Thrown::new(exception.class(), exception.message.clone(), 0),
        None => Thrown::new("Exception", error.to_string(), 0),
    }
}

/// `warmUp($cacheDir, $buildDir)`: `do_warm_up` is `doWarmUp()` over the
/// `ArrayAdapter` (false when there is nothing to warm up); the values
/// that are not `null` are written. Returns the
/// classes to preload (none: `PhpArrayAdapter::warmUp()` does not find
/// them).
///
/// # Errors
///
/// What `doWarmUp()` throws, and the adapter's errors (a file that cannot
/// be written, a value that cannot be exported).
pub(super) fn warm_up(
    php_array_file: &str,
    do_warm_up: impl FnOnce(&ArrayAdapter) -> Result<bool, Thrown>,
) -> Result<Vec<String>, Thrown> {
    let array_adapter = ArrayAdapter::new();

    if !do_warm_up(&array_adapter)? {
        return Ok(Vec::new());
    }

    // the ArrayAdapter stores deep clones of the values to avoid mutation of
    // the cached data afterwards
    let mut values = PhpArray::new();
    for (key, value) in array_adapter.get_values(true) {
        let value = match value {
            StoredValue::Miss => continue,
            StoredValue::Plain(value) => value,
            StoredValue::Cloner(value) => deep_clone(&value).map_err(|e| {
                Thrown::new(
                    "Error",
                    format!("Trying to clone an uncloneable object of class {e}"),
                    0,
                )
            })?,
        };
        if value.is_null() {
            continue;
        }
        values.insert(Key::from_bytes(&key), value);
    }

    PhpArrayAdapter::new(php_array_file.as_bytes().to_vec(), NullAdapter)
        .warm_up(&values)
        .map_err(|e| cache_thrown(&e))
}

/// `ignoreAutoloadException($class, $exception)`: the exception is thrown
/// again when the class exists; otherwise it is ignored (the
/// `ReflectionException` `throwOnRequiredClass()` throws is caught).
///
/// # Errors
///
/// `exception`, when the class exists.
pub(super) fn ignore_autoload_exception(class: &str, exception: Thrown) -> Result<(), Thrown> {
    if class_table::exists(class) {
        return Err(exception);
    }
    Ok(())
}
