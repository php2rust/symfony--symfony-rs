//! Port of Symfony\Bridge\Doctrine\Types\DatePointType, `DayPointType` and
//! `TimePointType`: the `date_point`, `day_point` and `time_point` types,
//! which read `DatePoint` objects.
//!
//! Each type extends a DBAL immutable date type (`DateTimeImmutableType`,
//! `DateImmutableType`, `TimeImmutableType`). symfony/clock's `DatePoint`
//! holds a date of the date extension port (php2rust-date), and the DBAL
//! types take dates of php-value: a `DatePoint` is given to the parent type
//! as the same instant in the same time zone.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Types/DatePointType.php Types/DayPointType.php Types/TimePointType.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, Fields, TimeZone};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::types::{
    ConversionError, DateImmutableType, DateTimeImmutableType, PhpMappingType, TimeImmutableType,
    Type, TypeClass, TypeConstructor,
};
use php2rust_doctrine_dbal::{Exception, ParameterType};
use symfony_clock::DatePoint;
use symfony_clock::php::DateTimeZone;

/// `DatePointType::class`.
pub const DATE_POINT_TYPE_CLASS: &str = "Symfony\\Bridge\\Doctrine\\Types\\DatePointType";

/// `DayPointType::class`.
pub const DAY_POINT_TYPE_CLASS: &str = "Symfony\\Bridge\\Doctrine\\Types\\DayPointType";

/// `TimePointType::class`.
pub const TIME_POINT_TYPE_CLASS: &str = "Symfony\\Bridge\\Doctrine\\Types\\TimePointType";

/// `DatePointType::NAME`.
pub const DATE_POINT: &str = "date_point";

/// `DayPointType::NAME`.
pub const DAY_POINT: &str = "day_point";

/// `TimePointType::NAME`.
pub const TIME_POINT: &str = "time_point";

/// A type of `DatePoint` objects over a DBAL immutable date type.
#[derive(Debug)]
pub struct DatePointDbalType {
    class: &'static str,
    name: &'static str,
    parent: Arc<dyn Type>,
}

/// `new DatePointType()`.
#[must_use]
pub fn date_point_type() -> DatePointDbalType {
    DatePointDbalType {
        class: DATE_POINT_TYPE_CLASS,
        name: DATE_POINT,
        parent: Arc::new(DateTimeImmutableType),
    }
}

/// `new DayPointType()`.
#[must_use]
pub fn day_point_type() -> DatePointDbalType {
    DatePointDbalType {
        class: DAY_POINT_TYPE_CLASS,
        name: DAY_POINT,
        parent: Arc::new(DateImmutableType),
    }
}

/// `new TimePointType()`.
#[must_use]
pub fn time_point_type() -> DatePointDbalType {
    DatePointDbalType {
        class: TIME_POINT_TYPE_CLASS,
        name: TIME_POINT,
        parent: Arc::new(TimeImmutableType),
    }
}

/// `DatePointType::class` as `Type::addType()` takes it.
pub const DATE_POINT_TYPE: TypeClass = TypeClass {
    name: DATE_POINT_TYPE_CLASS,
    constructor: TypeConstructor::New(|| Ok(Arc::new(date_point_type()))),
};

/// `DayPointType::class` as `Type::addType()` takes it.
pub const DAY_POINT_TYPE: TypeClass = TypeClass {
    name: DAY_POINT_TYPE_CLASS,
    constructor: TypeConstructor::New(|| Ok(Arc::new(day_point_type()))),
};

/// `TimePointType::class` as `Type::addType()` takes it.
pub const TIME_POINT_TYPE: TypeClass = TypeClass {
    name: TIME_POINT_TYPE_CLASS,
    constructor: TypeConstructor::New(|| Ok(Arc::new(time_point_type()))),
};

impl DatePointDbalType {
    /// `NAME` (`getName()`).
    #[must_use]
    pub const fn get_name(&self) -> &'static str {
        self.name
    }
}

/// The `DatePoint` of a value, if it holds one.
fn date_point(value: &Value) -> Option<&DatePoint> {
    value
        .as_object()
        .and_then(|o| o.downcast_ref::<DatePoint>())
}

/// A field of a formatted date.
fn field(date: &DatePoint, format: &str) -> i64 {
    date.format(format).parse().unwrap_or(0)
}

/// A `DatePoint` as a php-value date: the same local time and time zone.
fn to_value_date(date: &DatePoint) -> DateTimeImmutable {
    let fields = Fields {
        year: field(date, "Y"),
        month: field(date, "n"),
        day: field(date, "j"),
        hour: field(date, "G"),
        minute: field(date, "i"),
        second: field(date, "s"),
        microsecond: u32::try_from(field(date, "u")).unwrap_or(0),
    };
    let zone = TimeZone::identifier(&date.get_timezone().get_name())
        .unwrap_or_else(|| TimeZone::Offset(date.get_offset()));
    DateTimeImmutable::from_fields(fields, zone)
}

/// `DatePoint::createFromInterface($value)` for a php-value date.
fn from_value_date(date: &DateTimeImmutable) -> Result<DatePoint, Thrown> {
    let thrown = |e: &dyn std::fmt::Display| Thrown::new("Exception", e.to_string(), 0);
    let zone = DateTimeZone::new(&date.timezone().name()).map_err(|e| thrown(&e))?;
    let date =
        symfony_clock::php::DateTimeImmutable::new(&date.format("Y-m-d H:i:s.u"), Some(&zone))
            .map_err(|e| thrown(&e))?;
    Ok(DatePoint::create_from_interface(&date))
}

impl Type for DatePointDbalType {
    fn class(&self) -> &str {
        self.class
    }

    fn convert_to_database_value(
        &self,
        value: &Value,
        platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        match date_point(value) {
            Some(date) => self
                .parent
                .convert_to_database_value(&to_value_date(date).object(), platform),
            None => self.parent.convert_to_database_value(value, platform),
        }
    }

    /// `convertToPHPValue()`: `null` and a `DatePoint` as they are, else
    /// the parent's date as a `DatePoint`.
    fn convert_to_php_value(
        &self,
        value: &Value,
        platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        if value.is_null() || date_point(value).is_some() {
            return Ok(value.clone());
        }

        let value = self.parent.convert_to_php_value(value, platform)?;
        if let Some(date) = date_point(&value) {
            return Ok(Value::new_object(date.clone()));
        }
        let date = value
            .as_object()
            .and_then(|o| o.downcast_ref::<DateTimeImmutable>())
            .cloned()
            .ok_or_else(|| {
                Thrown::new(
                    "TypeError",
                    format!(
                        "DatePoint::createFromInterface(): Argument #1 ($object) must be of type DateTimeInterface, {} given",
                        value.value_name()
                    ),
                    0,
                )
            })?;
        Ok(Value::new_object(from_value_date(&date)?))
    }

    fn get_sql_declaration(
        &self,
        column: &PhpArray,
        platform: &dyn AbstractPlatform,
    ) -> Result<PhpString, Exception> {
        self.parent.get_sql_declaration(column, platform)
    }

    fn get_binding_type(&self) -> ParameterType {
        self.parent.get_binding_type()
    }

    fn get_mapped_database_types(&self, platform: &dyn AbstractPlatform) -> Vec<PhpString> {
        self.parent.get_mapped_database_types(platform)
    }

    fn php_mapping_type(&self) -> Option<PhpMappingType> {
        self.parent.php_mapping_type()
    }
}
