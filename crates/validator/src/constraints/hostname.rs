//! Port of Symfony\Component\Validator\Constraints\Hostname.php and
//! HostnameValidator.php: a host name, by default with a top-level domain
//! that is not reserved.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Hostname.php Constraints/HostnameValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;
use crate::php::filter_domain::validate_domain;

/// The named arguments of `new Hostname(...)`.
#[derive(Debug, Clone, Default)]
pub struct HostnameOptions {
    pub message: Option<String>,
    pub require_tld: Option<bool>,
    pub common: Common,
}

/// `Hostname`.
#[derive(Debug, Clone, PartialEq)]
pub struct Hostname {
    pub base: ConstraintBase,
    pub message: String,
    pub require_tld: bool,
}

impl Hostname {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Hostname";
    pub const INVALID_HOSTNAME_ERROR: &'static str = "7057ffdb-0af4-4f7e-bd5e-e9acfa6d7a2d";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::INVALID_HOSTNAME_ERROR, "INVALID_HOSTNAME_ERROR")];

    /// `new Hostname(...)`.
    pub fn new(options: HostnameOptions) -> Self {
        Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options
                .message
                .unwrap_or_else(|| "This value is not a valid hostname.".to_owned()),
            require_tld: options.require_tld.unwrap_or(true),
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("requireTld", Value::Bool(self.require_tld));
        properties
    }
}

impl ClassName for Hostname {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Hostname {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `HostnameValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct HostnameValidator;

impl HostnameValidator {
    const RESERVED_TLDS: [&'static [u8]; 4] = [b"example", b"invalid", b"localhost", b"test"];

    /// `isValid()`.
    fn is_valid(domain: &[u8]) -> bool {
        validate_domain(domain, true)
    }

    /// `hasValidTld()`.
    fn has_valid_tld(domain: &[u8]) -> bool {
        domain
            .iter()
            .rposition(|&byte| byte == b'.')
            .is_some_and(|dot| !Self::RESERVED_TLDS.contains(&&domain[dot + 1..]))
    }
}

impl ConstraintValidatorInterface for HostnameValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Hostname>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));
        if value.is_empty() {
            return Ok(());
        }

        let domain = value.as_bytes();
        if !Self::is_valid(domain) || (constraint.require_tld && !Self::has_valid_tld(domain)) {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(value.clone()), Format::NONE),
                )
                .set_code(Hostname::INVALID_HOSTNAME_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
