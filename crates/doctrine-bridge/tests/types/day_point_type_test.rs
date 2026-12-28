//! Port of Symfony\Bridge\Doctrine\Tests\Types\DayPointTypeTest.
//!
//! Upstream: symfony/doctrine-bridge Tests/Types/DayPointTypeTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::datetime::{
    DateTimeImmutable, Fields, date_default_timezone_get,
};
use php2rs_rustfony_doctrine_bridge::types::date_point_type::{DatePointDbalType, day_point_type};
use php2rust_doctrine_dbal::platforms::{PostgreSQLPlatform, SQLitePlatform};
use php2rust_doctrine_dbal::types::Type;
use rstest::{fixture, rstest};
use symfony_clock::DatePoint;

use super::date_points::{date_point_of, same};

#[fixture]
fn r#type() -> DatePointDbalType {
    day_point_type()
}

/// `DatePoint::createFromFormat('!Y-m-d', '2025-03-03')`.
fn day() -> DatePoint {
    DatePoint::create_from_format("!Y-m-d", "2025-03-03", None).unwrap()
}

#[rstest]
fn testDatePointConvertsToDatabaseValue(r#type: DatePointDbalType) {
    let date_point = day();

    let expected = Value::from(date_point.format("Y-m-d"));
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
    let format = "Y-m-d H:i:s.u";
    // `\DateTimeImmutable::createFromFormat('!Y-m-d', '2025-03-03')`
    let date_time = DateTimeImmutable::from_fields(
        Fields {
            year: 2025,
            month: 3,
            day: 3,
            hour: 0,
            minute: 0,
            second: 0,
            microsecond: 0,
        },
        date_default_timezone_get(),
    );
    let actual = r#type
        .convert_to_php_value(&date_time.object(), &SQLitePlatform::new())
        .unwrap();

    assert_eq!(day().format(format), date_point_of(&actual).format(format));
}

#[rstest]
fn testDatabaseValueConvertsToPHPValue(r#type: DatePointDbalType) {
    let format = "Y-m-d H:i:s.u";
    let actual = r#type
        .convert_to_php_value(&Value::from("2025-03-03"), &PostgreSQLPlatform::new())
        .unwrap();

    assert_eq!(day().format(format), date_point_of(&actual).format(format));
}

#[rstest]
fn testGetName(r#type: DatePointDbalType) {
    assert_eq!("day_point", r#type.get_name());
}
