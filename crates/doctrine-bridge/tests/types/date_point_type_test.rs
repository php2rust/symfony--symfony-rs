//! Port of Symfony\Bridge\Doctrine\Tests\Types\DatePointTypeTest.
//!
//! Upstream: symfony/doctrine-bridge Tests/Types/DatePointTypeTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::datetime::{
    DateTimeImmutable, Fields, date_default_timezone_get,
};
use php2rs_rustfony_doctrine_bridge::types::date_point_type::{DatePointDbalType, date_point_type};
use php2rust_doctrine_dbal::platforms::{PostgreSQLPlatform, SQLitePlatform};
use php2rust_doctrine_dbal::types::Type;
use rstest::{fixture, rstest};
use symfony_clock::DatePoint;

use super::date_points::{date_point_of, same};

#[fixture]
fn r#type() -> DatePointDbalType {
    date_point_type()
}

#[rstest]
fn testDatePointConvertsToDatabaseValue(r#type: DatePointDbalType) {
    let date_point = DatePoint::new("2025-03-03 12:13:14", None, None).unwrap();

    let expected = Value::from(date_point.format("Y-m-d H:i:s"));
    let actual = r#type
        .convert_to_database_value(&Value::new_object(date_point), &PostgreSQLPlatform::new())
        .unwrap();

    assert_eq!(expected, actual);
}

#[rstest]
fn testDatePointConvertsToPHPValue(r#type: DatePointDbalType) {
    let date_point = Value::new_object(DatePoint::new("now", None, None).unwrap());
    let actual = r#type
        .convert_to_php_value(&date_point, &SQLitePlatform::new())
        .unwrap();

    assert!(same(&date_point, &actual));
}

#[rstest]
fn testNullConvertsToPHPValue(r#type: DatePointDbalType) {
    let actual = r#type
        .convert_to_php_value(&Value::Null, &SQLitePlatform::new())
        .unwrap();

    assert_eq!(Value::Null, actual);
}

#[rstest]
fn testDateTimeImmutableConvertsToPHPValue(r#type: DatePointDbalType) {
    let format = "Y-m-d H:i:s";
    // `new \DateTimeImmutable('2025-03-03 12:13:14')`
    let date_time = DateTimeImmutable::from_fields(
        Fields {
            year: 2025,
            month: 3,
            day: 3,
            hour: 12,
            minute: 13,
            second: 14,
            microsecond: 0,
        },
        date_default_timezone_get(),
    );
    let actual = r#type
        .convert_to_php_value(&date_time.object(), &SQLitePlatform::new())
        .unwrap();
    let expected = DatePoint::new("2025-03-03 12:13:14", None, None).unwrap();

    assert_eq!(
        expected.format(format),
        date_point_of(&actual).format(format)
    );
}

#[rstest]
fn testDatabaseValueConvertsToPHPValue(r#type: DatePointDbalType) {
    let actual = r#type
        .convert_to_php_value(
            &Value::from("2025-03-03 12:13:14"),
            &PostgreSQLPlatform::new(),
        )
        .unwrap();

    assert_eq!(
        "2025-03-03 12:13:14",
        date_point_of(&actual).format("Y-m-d H:i:s")
    );
}

#[rstest]
fn testGetName(r#type: DatePointDbalType) {
    assert_eq!("date_point", r#type.get_name());
}
