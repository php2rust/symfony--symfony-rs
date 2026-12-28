//! Port of Symfony\Component\PropertyInfo\Exception\*.php: the exceptions of
//! the component, as [`Thrown`] values with PHP's class names.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info Exception/ExceptionInterface.php Exception/LogicException.php Exception/MappingException.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};

/// `ExceptionInterface::class`, which both exceptions implement.
pub const EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\PropertyInfo\\Exception\\ExceptionInterface";
/// `LogicException::class`.
pub const LOGIC_EXCEPTION: &str = "Symfony\\Component\\PropertyInfo\\Exception\\LogicException";
/// `MappingException::class`.
pub const MAPPING_EXCEPTION: &str = "Symfony\\Component\\PropertyInfo\\Exception\\MappingException";

/// `new LogicException($message)`.
pub fn logic_exception(message: impl Into<PhpString>) -> Thrown {
    Thrown::new(LOGIC_EXCEPTION, message, 0)
}

/// `new MappingException($message, $forClass, $invalidMethods)`: the class
/// and the methods are the properties `forClass` and `invalidMethods`.
pub fn mapping_exception(
    message: impl Into<PhpString>,
    for_class: &str,
    invalid_methods: &[String],
) -> Thrown {
    Thrown::new(MAPPING_EXCEPTION, message, 0)
        .with_property("forClass", Value::from(for_class))
        .with_property(
            "invalidMethods",
            Value::Array(PhpArray::list(
                invalid_methods.iter().map(|m| Value::from(m.as_str())),
            )),
        )
}
