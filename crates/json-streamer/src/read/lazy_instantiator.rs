//! Port of symfony/json-streamer Read/LazyInstantiator.php: lazy ghosts
//! of the declared classes (`symfony-php-classes`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Read/LazyInstantiator.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Object, Thrown};

use crate::exception::Previous;
use crate::{Error, Result};

/// `newInstanceWithoutConstructor()` of an internal class: `stdClass`, or
/// a date at the Unix epoch for `DateTimeImmutable` (PHP's object is not
/// initialized; its methods throw until a constructor runs).
fn internal_instance(class_name: &str) -> std::result::Result<Object, Thrown> {
    let name = class_name.trim_start_matches('\\');
    if name.eq_ignore_ascii_case("DateTimeImmutable") {
        return DateTimeImmutable::create_from_format("U", "0", None)
            .map(php2rs_compatibility_tools::value::value::new_object)
            .map_err(|_| Thrown::new("Error", "Invalid date", 0));
    }
    symfony_php_classes::new_instance_without_constructor(class_name)
}

/// `(new \ReflectionClass($class_name))->newInstanceWithoutConstructor()`.
pub(crate) fn instance_without_constructor(
    class_name: &str,
) -> std::result::Result<Object, Thrown> {
    if symfony_php_classes::class(class_name).is_none() {
        return internal_instance(class_name);
    }
    symfony_php_classes::new_instance_without_constructor(class_name)
}

/// Instantiates a new object whose properties are set when it is first
/// used (a PHP 8.4 lazy ghost).
#[derive(Debug, Clone, Copy, Default)]
pub struct LazyInstantiator;

impl LazyInstantiator {
    /// `instantiate($className, $initializer)`: a lazy ghost, or for an
    /// internal class (`stdClass`), an object made and initialized now.
    ///
    /// # Errors
    ///
    /// `RuntimeException` for a class that does not exist; for an
    /// internal class, what the initializer throws.
    pub fn instantiate(
        class_name: &str,
        initializer: impl FnOnce(&Object) -> std::result::Result<(), Thrown> + Send + 'static,
    ) -> Result<Object> {
        let reflection_error = |thrown: Thrown| {
            Error::runtime(thrown.message.to_string_lossy().into_owned())
                .with_code(thrown.code)
                .with_previous(Previous::Thrown(thrown))
        };
        if symfony_php_classes::class(class_name).is_none() {
            let object = internal_instance(class_name).map_err(reflection_error)?;
            initializer(&object).map_err(Error::php)?;
            return Ok(object);
        }
        symfony_php_classes::new_lazy_ghost(class_name, Box::new(initializer))
            .map_err(reflection_error)
    }
}
