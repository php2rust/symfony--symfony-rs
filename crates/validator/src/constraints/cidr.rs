//! Port of Symfony\Component\Validator\Constraints\Cidr.php and
//! CidrValidator.php: an IP address with a netmask in CIDR notation.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Cidr.php Constraints/CidrValidator.php

use php_value::filter::FILTER_FLAG_IPV4;
use php_value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::ip::{Ip, IpValidator};
use crate::constraints::{ClassName, Common, Normalizer, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};
use crate::php::filter_ip::validate_ip;

/// The named arguments of `new Cidr(...)`.
#[derive(Debug, Clone, Default)]
pub struct CidrOptions {
    pub version: Option<String>,
    pub netmask_min: Option<i64>,
    pub netmask_max: Option<i64>,
    pub message: Option<String>,
    pub normalizer: Option<Normalizer>,
    pub common: Common,
}

/// `Cidr`.
#[derive(Debug, Clone, PartialEq)]
pub struct Cidr {
    pub base: ConstraintBase,
    pub version: String,
    pub message: String,
    pub netmask_range_violation_message: String,
    pub netmask_min: i64,
    pub netmask_max: i64,
    pub normalizer: Option<Normalizer>,
}

impl Cidr {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Cidr";

    pub const INVALID_CIDR_ERROR: &'static str = "5649e53a-5afb-47c5-a360-ffbab3be8567";
    pub const OUT_OF_RANGE_ERROR: &'static str = "b9f14a51-acbd-401a-a078-8c6b204ab32f";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::INVALID_CIDR_ERROR, "INVALID_CIDR_ERROR"),
        (Self::OUT_OF_RANGE_ERROR, "OUT_OF_RANGE_VIOLATION"),
    ];

    /// `NET_MAXES`: the largest netmask for each version, in upstream's
    /// order (the same order as [`Ip::VERSIONS`]).
    const NET_MAXES: [(&'static str, i64); 21] = [
        (Ip::V4, 32),
        (Ip::V6, 128),
        (Ip::ALL, 128),
        (Ip::V4_NO_PUBLIC, 32),
        (Ip::V6_NO_PUBLIC, 128),
        (Ip::ALL_NO_PUBLIC, 128),
        (Ip::V4_NO_PRIVATE, 32),
        (Ip::V6_NO_PRIVATE, 128),
        (Ip::ALL_NO_PRIVATE, 128),
        (Ip::V4_NO_RESERVED, 32),
        (Ip::V6_NO_RESERVED, 128),
        (Ip::ALL_NO_RESERVED, 128),
        (Ip::V4_ONLY_PUBLIC, 32),
        (Ip::V6_ONLY_PUBLIC, 128),
        (Ip::ALL_ONLY_PUBLIC, 128),
        (Ip::V4_ONLY_PRIVATE, 32),
        (Ip::V6_ONLY_PRIVATE, 128),
        (Ip::ALL_ONLY_PRIVATE, 128),
        (Ip::V4_ONLY_RESERVED, 32),
        (Ip::V6_ONLY_RESERVED, 128),
        (Ip::ALL_ONLY_RESERVED, 128),
    ];

    /// `new Cidr(...)`. A normalizer is a callable by its type here, so
    /// upstream's "must be a valid callable" check cannot fail.
    pub fn new(options: CidrOptions) -> Result<Self, Error> {
        let version = options.version.unwrap_or_else(|| Ip::ALL.to_owned());
        let Some(&(_, net_max)) = Self::NET_MAXES.iter().find(|(v, _)| *v == version) else {
            let versions: Vec<&str> = Self::NET_MAXES.iter().map(|(v, _)| *v).collect();
            return Err(Error::new(
                Class::ConstraintDefinition,
                format!(
                    "The option \"version\" must be one of \"{}\".",
                    versions.join("\", \"")
                ),
            ));
        };

        let netmask_min = options.netmask_min.unwrap_or(0);
        let netmask_max = options.netmask_max.unwrap_or(net_max);

        if netmask_min < 0 || netmask_max > net_max || netmask_min > netmask_max {
            return Err(Error::new(
                Class::ConstraintDefinition,
                format!("The netmask range must be between 0 and {net_max}."),
            ));
        }

        Ok(Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            version,
            message: options
                .message
                .unwrap_or_else(|| "This value is not a valid CIDR notation.".to_owned()),
            netmask_range_violation_message:
                "The value of the netmask should be between {{ min }} and {{ max }}.".to_owned(),
            netmask_min,
            netmask_max,
            normalizer: options.normalizer,
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("version", Value::from(self.version.as_str()));
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert(
            "netmaskRangeViolationMessage",
            Value::from(self.netmask_range_violation_message.as_str()),
        );
        properties.insert("netmaskMin", Value::from(self.netmask_min));
        properties.insert("netmaskMax", Value::from(self.netmask_max));
        properties.insert(
            "normalizer",
            self.normalizer
                .as_ref()
                .and_then(Normalizer::name)
                .map_or(Value::Null, Value::from),
        );
        properties
    }
}

impl ClassName for Cidr {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Cidr {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `CidrValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CidrValidator;

/// PHP's `(int)` of a string of ASCII digits: it saturates at `PHP_INT_MAX`.
fn digits_to_int(digits: &[u8]) -> i64 {
    digits.iter().fold(0_i64, |n, d| {
        n.saturating_mul(10).saturating_add(i64::from(d - b'0'))
    })
}

impl ConstraintValidatorInterface for CidrValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Cidr>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !matches!(value, Value::String(_))
            && !matches!(value, Value::Object(object) if object.is_stringable())
        {
            return Err(Error::unexpected_value(value, "string"));
        }

        let mut value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));

        if let Some(normalizer) = &constraint.normalizer {
            value = normalizer.call(&value)?.to_php_string().unwrap_or_default();
        }

        let bytes = value.as_bytes();
        let parts = bytes
            .iter()
            .position(|&b| b == b'/')
            .map(|slash| (&bytes[..slash], &bytes[slash + 1..]));

        let Some((ip_address, netmask)) = parts.filter(|(ip, netmask)| {
            !netmask.is_empty() && netmask.iter().all(u8::is_ascii_digit) && !ip.is_empty()
        }) else {
            context
                .build_violation(constraint.message.as_str())?
                .set_code(Cidr::INVALID_CIDR_ERROR)
                .add_violation()?;
            return Ok(());
        };

        let netmask = digits_to_int(netmask);

        if !IpValidator::check_ip(ip_address, &constraint.version) {
            context
                .build_violation(constraint.message.as_str())?
                .set_code(Cidr::INVALID_CIDR_ERROR)
                .add_violation()?;
            return Ok(());
        }

        let mut netmask_max = constraint.netmask_max;

        if validate_ip(ip_address, FILTER_FLAG_IPV4) && netmask_max > 32 {
            netmask_max = 32;
        }

        if netmask < constraint.netmask_min || netmask > netmask_max {
            context
                .build_violation(constraint.netmask_range_violation_message.as_str())?
                .set_parameter("{{ min }}", Value::Int(constraint.netmask_min))
                .set_parameter("{{ max }}", Value::Int(netmask_max))
                .set_code(Cidr::OUT_OF_RANGE_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
