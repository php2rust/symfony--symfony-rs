//! Port of Symfony\Component\Cache\CacheWarmer\AbstractPhpFileCacheWarmer.php:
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
//! Upstream: symfony/cache CacheWarmer/AbstractPhpFileCacheWarmer.php

use php2rs_compatibility_tools::value::deep_clone::deep_clone;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_type_info::class_table;

use crate::array_adapter::StoredValue;
use crate::null_adapter::NullAdapter;
use crate::php_array_adapter::PhpArrayAdapter;
use crate::{ArrayAdapter, Exception};

/// `AbstractPhpFileCacheWarmer::class`.
pub const ABSTRACT_PHP_FILE_CACHE_WARMER: &str =
    "Symfony\\Component\\Cache\\CacheWarmer\\AbstractPhpFileCacheWarmer";

/// A cache error as the exception PHP throws.
pub fn cache_thrown(error: &psr_cache::Throwable) -> Thrown {
    match Exception::of(error.as_ref()) {
        Some(exception) => Thrown::new(exception.class(), exception.message.clone(), 0),
        None => Thrown::new("Exception", error.to_string(), 0),
    }
}

/// `warmUp($cacheDir, $buildDir)`: `do_warm_up` is `doWarmUp()` over the
/// `ArrayAdapter` (false when there is nothing to warm up); the values
/// that were looked up but not saved are left out. Returns the
/// classes to preload (none: `PhpArrayAdapter::warmUp()` does not find
/// them).
///
/// # Errors
///
/// What `doWarmUp()` throws, and the adapter's errors (a file that cannot
/// be written, a value that cannot be exported).
pub fn warm_up(
    php_array_file: &str,
    do_warm_up: impl FnOnce(&ArrayAdapter) -> Result<bool, Thrown>,
) -> Result<Vec<String>, Thrown> {
    warm_up_then(php_array_file, do_warm_up, |_| Ok(()))
}

/// [`warm_up`] of a warmer that overrides `warmUpPhpArrayAdapter()`:
/// `then` gets the values that the file has now.
///
/// # Errors
///
/// Those of [`warm_up`], and what `then` throws.
pub fn warm_up_then(
    php_array_file: &str,
    do_warm_up: impl FnOnce(&ArrayAdapter) -> Result<bool, Thrown>,
    then: impl FnOnce(&PhpArray) -> Result<(), Thrown>,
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
            StoredValue::Miss | StoredValue::Plain(Value::Null) => continue,
            StoredValue::Plain(value) => value,
            StoredValue::Cloner(value) => deep_clone(&value).map_err(|e| {
                Thrown::new(
                    "Error",
                    format!("Trying to clone an uncloneable object of class {e}"),
                    0,
                )
            })?,
        };
        values.insert(Key::from_bytes(&key), value);
    }

    let preload = PhpArrayAdapter::new(php_array_file.as_bytes().to_vec(), NullAdapter)
        .warm_up(&values)
        .map_err(|e| cache_thrown(&e))?;
    then(&values)?;
    Ok(preload)
}

/// The class names of `$classProviders`: `label` begins the message about
/// a provider that is not iterable.
///
/// # Errors
///
/// A `LogicException` for a provider that is not iterable, and what an
/// iterator throws.
pub fn provided_classes(
    class_providers: impl IntoIterator<Item = Value>,
    label: &str,
) -> Result<Vec<String>, Thrown> {
    let mut classes = Vec::new();
    for provider in class_providers {
        let Some(items) = items_of(&provider)? else {
            return Err(Thrown::new(
                "LogicException",
                format!(
                    "{label} warmup class providers must be iterable, \"{}\" given.",
                    provider.debug_type()
                ),
                0,
            ));
        };
        classes.extend(
            items
                .iter()
                .filter_map(Value::to_php_string)
                .map(|class| class.to_string_lossy().into_owned()),
        );
    }
    Ok(classes)
}

/// The items of an iterable; `None` when `is_iterable($value)` is false.
///
/// # Errors
///
/// What an iterator throws.
pub fn items_of(value: &Value) -> Result<Option<Vec<Value>>, Thrown> {
    match value {
        Value::Array(items) => Ok(Some(items.values().cloned().collect())),
        Value::Object(object) if object.instance_of("Traversable") => {
            let items = object.traverse().unwrap_or_else(|| Ok(Vec::new()))?;
            Ok(Some(items.into_iter().map(|(_, item)| item).collect()))
        }
        _ => Ok(None),
    }
}

/// `ignoreAutoloadException($class, $exception)`: the exception is thrown
/// again when the class exists; otherwise it is ignored (the
/// `ReflectionException` `throwOnRequiredClass()` throws is caught).
///
/// # Errors
///
/// `exception`, when the class exists.
pub fn ignore_autoload_exception(class: &str, exception: Thrown) -> Result<(), Thrown> {
    if class_table::exists(class) {
        return Err(exception);
    }
    Ok(())
}

/// `warmUp()` and `isOptional()` of a warmer as methods of a PHP object
/// (its [`php2rs_compatibility_tools::value::PhpObject::call_method`]).
pub fn call_method(
    name: &str,
    arguments: &[Value],
    warm_up: impl FnOnce(&str, Option<&str>) -> Result<Vec<String>, Thrown>,
) -> Option<Result<Value, Thrown>> {
    let string = |value: &Value| {
        value
            .to_php_string()
            .map(|s| s.to_string_lossy().into_owned())
    };
    match name.to_ascii_lowercase().as_str() {
        "warmup" => {
            let cache_dir = arguments.first().and_then(string).unwrap_or_default();
            let build_dir = arguments.get(1).filter(|v| !v.is_null()).and_then(string);
            Some(
                warm_up(&cache_dir, build_dir.as_deref()).map(|classes| {
                    Value::Array(PhpArray::list(classes.into_iter().map(Value::from)))
                }),
            )
        }
        "isoptional" => Some(Ok(Value::Bool(true))),
        _ => None,
    }
}
