//! Port of Symfony\Component\Validator\Constraints\Timezone.php and
//! TimezoneValidator.php: a zone ID that `DateTimeZone::listIdentifiers()`
//! or symfony/intl's `Timezones` lists, optionally one that ICU knows.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Timezone.php Constraints/TimezoneValidator.php

use php2rs_compatibility_tools::date::DateTimeZone;
use php2rs_compatibility_tools::intl::{IntlTimeZone, UNKNOWN_ZONE_ID};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use symfony_intl::timezones::Timezones;

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::intl_code::intl_error;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// The `DateTimeZone` constants, in the order
/// `ReflectionClass::getConstants()` gives them.
const ZONE_CONSTANTS: [(&str, i64); 14] = [
    ("AFRICA", DateTimeZone::AFRICA),
    ("AMERICA", DateTimeZone::AMERICA),
    ("ANTARCTICA", DateTimeZone::ANTARCTICA),
    ("ARCTIC", DateTimeZone::ARCTIC),
    ("ASIA", DateTimeZone::ASIA),
    ("ATLANTIC", DateTimeZone::ATLANTIC),
    ("AUSTRALIA", DateTimeZone::AUSTRALIA),
    ("EUROPE", DateTimeZone::EUROPE),
    ("INDIAN", DateTimeZone::INDIAN),
    ("PACIFIC", DateTimeZone::PACIFIC),
    ("UTC", DateTimeZone::UTC),
    ("ALL", DateTimeZone::ALL),
    ("ALL_WITH_BC", DateTimeZone::ALL_WITH_BC),
    ("PER_COUNTRY", DateTimeZone::PER_COUNTRY),
];

/// The named arguments of `new Timezone(...)`.
#[derive(Debug, Clone, Default)]
pub struct TimezoneOptions {
    pub zone: Option<i64>,
    pub message: Option<String>,
    pub country_code: Option<String>,
    pub intl_compatible: Option<bool>,
    pub common: Common,
}

/// `Timezone`.
#[derive(Debug, Clone, PartialEq)]
pub struct Timezone {
    pub base: ConstraintBase,
    pub zone: i64,
    pub country_code: Option<String>,
    pub intl_compatible: bool,
    pub message: String,
}

impl Timezone {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Timezone";

    pub const TIMEZONE_IDENTIFIER_ERROR: &'static str = "5ce113e6-5e64-4ea2-90fe-d2233956db13";
    pub const TIMEZONE_IDENTIFIER_IN_ZONE_ERROR: &'static str =
        "b57767b1-36c0-40ac-a3d7-629420c775b8";
    pub const TIMEZONE_IDENTIFIER_IN_COUNTRY_ERROR: &'static str =
        "c4a22222-dc92-4fc0-abb0-d95b268c7d0b";
    pub const TIMEZONE_IDENTIFIER_INTL_ERROR: &'static str = "45863c26-88dc-41ba-bf53-c73bd1f7e90d";

    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::TIMEZONE_IDENTIFIER_ERROR, "TIMEZONE_IDENTIFIER_ERROR"),
        (
            Self::TIMEZONE_IDENTIFIER_IN_ZONE_ERROR,
            "TIMEZONE_IDENTIFIER_IN_ZONE_ERROR",
        ),
        (
            Self::TIMEZONE_IDENTIFIER_IN_COUNTRY_ERROR,
            "TIMEZONE_IDENTIFIER_IN_COUNTRY_ERROR",
        ),
        (
            Self::TIMEZONE_IDENTIFIER_INTL_ERROR,
            "TIMEZONE_IDENTIFIER_INTL_ERROR",
        ),
    ];

    /// `new Timezone(...)`. ext-intl is always there in this port, so
    /// `intlCompatible` never throws.
    pub fn new(options: TimezoneOptions) -> Result<Self, Error> {
        let constraint = Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            zone: options.zone.unwrap_or(DateTimeZone::ALL),
            country_code: options.country_code,
            intl_compatible: options.intl_compatible.unwrap_or(false),
            message: options
                .message
                .unwrap_or_else(|| "This value is not a valid timezone.".to_owned()),
        };

        if constraint.country_code.is_none() {
            if constraint.zone <= 0 || constraint.zone > DateTimeZone::ALL_WITH_BC {
                return Err(Error::new(
                    Class::ConstraintDefinition,
                    "The option \"zone\" must be a valid range of \"\\DateTimeZone\" constants.",
                ));
            }
        } else if constraint.zone & DateTimeZone::PER_COUNTRY != DateTimeZone::PER_COUNTRY {
            return Err(Error::new(
                Class::ConstraintDefinition,
                "The option \"countryCode\" can only be used when the \"zone\" option is configured with \"\\DateTimeZone::PER_COUNTRY\".",
            ));
        }

        Ok(constraint)
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("zone", Value::Int(self.zone));
        properties.insert(
            "countryCode",
            self.country_code
                .as_deref()
                .map_or(Value::Null, Value::from),
        );
        properties.insert("intlCompatible", Value::Bool(self.intl_compatible));
        properties.insert("message", Value::from(self.message.as_str()));
        properties
    }
}

impl ClassName for Timezone {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Timezone {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `TimezoneValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TimezoneValidator;

impl ConstraintValidatorInterface for TimezoneValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Timezone>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));
        // Zone IDs are ASCII: bytes that are not UTF-8 are in no list.
        let text = std::str::from_utf8(value.as_bytes()).ok();

        if constraint.intl_compatible && !intl_knows(text, &value)? {
            return add_violation(
                context,
                constraint,
                value,
                Timezone::TIMEZONE_IDENTIFIER_INTL_ERROR,
            );
        }

        if let Some(text) = text {
            let country = constraint.country_code.as_deref();
            if php_timezones(constraint.zone, country)?
                .iter()
                .any(|id| id == text)
                || intl_timezones(constraint.zone, country)?
                    .iter()
                    .any(|id| id == text)
            {
                return Ok(());
            }
        }

        let code = if constraint
            .country_code
            .as_deref()
            .is_some_and(|code| !code.is_empty() && code != "0")
        {
            Timezone::TIMEZONE_IDENTIFIER_IN_COUNTRY_ERROR
        } else if constraint.zone != DateTimeZone::ALL {
            Timezone::TIMEZONE_IDENTIFIER_IN_ZONE_ERROR
        } else {
            Timezone::TIMEZONE_IDENTIFIER_ERROR
        };
        add_violation(context, constraint, value, code)
    }
}

fn add_violation(
    context: &mut ExecutionContext,
    constraint: &Timezone,
    value: PhpString,
    code: &str,
) -> Result<(), Error> {
    context
        .build_violation(constraint.message.as_str())?
        .set_parameter(
            "{{ value }}",
            format_value(&Value::String(value), Format::NONE),
        )
        .set_code(code)
        .add_violation()
}

/// `'Etc/Unknown' !== \IntlTimeZone::createTimeZone($value)->getID()`.
fn intl_knows(text: Option<&str>, value: &PhpString) -> Result<bool, Error> {
    let unsupported = || {
        Error::php(Thrown::new(
            "Unsupported",
            format!(
                "IntlTimeZone::createTimeZone() of {}",
                format_value(&Value::String(value.clone()), Format::NONE)
            ),
            0,
        ))
    };
    let text = text.ok_or_else(unsupported)?;
    let zone = IntlTimeZone::create_time_zone(text).map_err(|_| unsupported())?;
    Ok(zone.get_id() != UNKNOWN_ZONE_ID)
}

/// `getPhpTimezones()`: with a country code, `[]` where PHP throws a
/// `ValueError` or returns `false`.
fn php_timezones(zone: i64, country_code: Option<&str>) -> Result<Vec<String>, Error> {
    match country_code {
        Some(code) => {
            Ok(DateTimeZone::list_identifiers(zone, Some(code.as_bytes())).unwrap_or_default())
        }
        None => DateTimeZone::list_identifiers(zone, None)
            .map_err(|error| Error::php(Thrown::new(error.class(), error.message(), 0))),
    }
}

/// `getIntlTimezones()`.
fn intl_timezones(zone: i64, country_code: Option<&str>) -> Result<Vec<String>, Error> {
    if let Some(code) = country_code {
        return match Timezones::for_country_code(code) {
            Ok(zones) => Ok(zones),
            Err(error) if error.is_missing_resource() => Ok(Vec::new()),
            Err(error) => Err(intl_error(&error)),
        };
    }

    let timezones = Timezones::get_ids().map_err(|error| intl_error(&error))?;

    if zone & DateTimeZone::ALL == DateTimeZone::ALL {
        return Ok(timezones);
    }

    let mut filtered = Vec::new();
    for (name, flag) in ZONE_CONSTANTS {
        if flag & zone != flag {
            continue;
        }
        let prefix = format!("{name}/");
        filtered.extend(
            timezones
                .iter()
                .filter(|id| {
                    id.get(..prefix.len())
                        .is_some_and(|start| start.eq_ignore_ascii_case(&prefix))
                })
                .cloned(),
        );
    }
    Ok(filtered)
}
