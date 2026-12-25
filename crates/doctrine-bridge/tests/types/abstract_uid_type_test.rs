//! Port of Symfony\Bridge\Doctrine\Tests\Types\AbstractUidTypeTest.
//!
//! Upstream: symfony/doctrine-bridge Tests/Types/AbstractUidTypeTest.php

use php_value::object::StdClass;
use php_value::{PhpArray, Value};
use php2rust_doctrine_dbal::platforms::PostgreSQLPlatform;
use php2rust_doctrine_dbal::types::{ConversionError, Type};
use rstest::{fixture, rstest};
use symfony_doctrine_bridge::types::abstract_uid_type::UidClass;
use symfony_doctrine_bridge::types::{AbstractUidType, UidDbalType};

/// An anonymous `extends AbstractUidType` without `getName()`.
#[fixture]
fn r#type() -> UidDbalType {
    UidDbalType::new(AbstractUidType::new(
        "Symfony\\Bridge\\Doctrine\\Types\\AbstractUidType@anonymous",
        UidClass::Uuid,
    ))
}

#[rstest]
fn testInvalidTypeConversionWithoutGetName(r#type: UidDbalType) {
    let error = r#type
        .convert_to_database_value(
            &StdClass::object(PhpArray::new()),
            &PostgreSQLPlatform::new(),
        )
        .unwrap_err();
    assert!(matches!(error, ConversionError::Conversion(_)), "{error:?}");
}

#[rstest]
fn testInvalidValueConversionWithoutGetName(r#type: UidDbalType) {
    let error = r#type
        .convert_to_php_value(&Value::from("abcdefg"), &PostgreSQLPlatform::new())
        .unwrap_err();
    assert!(matches!(error, ConversionError::Conversion(_)), "{error:?}");
}
