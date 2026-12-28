//! Port of the `DoctrineFooType` test fixture: the `foo` DBAL type, a
//! `Foo` stored as its `bar` text.
//!
//! Upstream: symfony/doctrine-bridge Tests/PropertyInfo/Fixtures/DoctrineFooType.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use php2rust_doctrine_dbal::Exception;
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::types::{ConversionError, Type};

/// `Foo::class`.
pub const FOO: &str = "Symfony\\Bridge\\Doctrine\\Tests\\PropertyInfo\\Fixtures\\Foo";

/// `DoctrineFooType::class`.
pub const DOCTRINE_FOO_TYPE: &str =
    "Symfony\\Bridge\\Doctrine\\Tests\\PropertyInfo\\Fixtures\\DoctrineFooType";

/// `class DoctrineFooType extends Type`.
#[derive(Debug)]
pub struct DoctrineFooType;

impl Type for DoctrineFooType {
    fn class(&self) -> &str {
        DOCTRINE_FOO_TYPE
    }

    fn get_sql_declaration(
        &self,
        _column: &PhpArray,
        platform: &dyn AbstractPlatform,
    ) -> Result<PhpString, Exception> {
        platform.get_clob_type_declaration_sql(&PhpArray::new())
    }

    fn convert_to_database_value(
        &self,
        value: &Value,
        _platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        match value {
            Value::Null => Ok(Value::Null),
            Value::Object(object) if object.instance_of(FOO) => Ok(object
                .properties()
                .get(&Key::from("bar"))
                .cloned()
                .unwrap_or(Value::Null)),
            other => Err(ConversionError::Thrown(Thrown::new(
                "Doctrine\\DBAL\\Types\\ConversionException",
                format!("Expected \"{FOO}\", got \"{}\"", other.debug_type()),
                0,
            ))),
        }
    }

    fn convert_to_php_value(
        &self,
        value: &Value,
        _platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        match value {
            Value::Null => Ok(Value::Null),
            // `ConversionException::conversionFailed()` is not in DBAL 4.
            Value::String(_) => Err(ConversionError::Unsupported(
                "new Foo() of the DoctrineFooType fixture".to_owned(),
            )),
            _ => Err(ConversionError::Thrown(Thrown::new(
                "Error",
                "Call to undefined method Doctrine\\DBAL\\Types\\ConversionException::conversionFailed()",
                0,
            ))),
        }
    }
}
