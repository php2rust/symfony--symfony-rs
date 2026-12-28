//! Port of Symfony\Component\Validator\Constraints\MacAddress.php and
//! MacAddressValidator.php: a MAC address, optionally of one kind (local or
//! universal, unicast or multicast, broadcast).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/MacAddress.php Constraints/MacAddressValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, Normalizer, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};
use crate::php::filter_mac::validate_mac;

/// The named arguments of `new MacAddress(...)`.
#[derive(Debug, Clone, Default)]
pub struct MacAddressOptions {
    pub message: Option<String>,
    pub r#type: Option<String>,
    pub normalizer: Option<Normalizer>,
    pub common: Common,
}

/// `MacAddress`.
#[derive(Debug, Clone, PartialEq)]
pub struct MacAddress {
    pub base: ConstraintBase,
    pub normalizer: Option<Normalizer>,
    pub message: String,
    pub r#type: String,
}

impl MacAddress {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\MacAddress";

    pub const ALL: &'static str = "all";
    pub const ALL_NO_BROADCAST: &'static str = "all_no_broadcast";
    pub const LOCAL_ALL: &'static str = "local_all";
    pub const LOCAL_NO_BROADCAST: &'static str = "local_no_broadcast";
    pub const LOCAL_UNICAST: &'static str = "local_unicast";
    pub const LOCAL_MULTICAST: &'static str = "local_multicast";
    pub const LOCAL_MULTICAST_NO_BROADCAST: &'static str = "local_multicast_no_broadcast";
    pub const UNIVERSAL_ALL: &'static str = "universal_all";
    pub const UNIVERSAL_UNICAST: &'static str = "universal_unicast";
    pub const UNIVERSAL_MULTICAST: &'static str = "universal_multicast";
    pub const UNICAST_ALL: &'static str = "unicast_all";
    pub const MULTICAST_ALL: &'static str = "multicast_all";
    pub const MULTICAST_NO_BROADCAST: &'static str = "multicast_no_broadcast";
    pub const BROADCAST: &'static str = "broadcast";

    pub const INVALID_MAC_ERROR: &'static str = "a183fbff-6968-43b4-82a2-cc5cf7150036";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::INVALID_MAC_ERROR, "INVALID_MAC_ERROR")];

    /// `TYPES`.
    const TYPES: [&'static str; 14] = [
        Self::ALL,
        Self::ALL_NO_BROADCAST,
        Self::LOCAL_ALL,
        Self::LOCAL_NO_BROADCAST,
        Self::LOCAL_UNICAST,
        Self::LOCAL_MULTICAST,
        Self::LOCAL_MULTICAST_NO_BROADCAST,
        Self::UNIVERSAL_ALL,
        Self::UNIVERSAL_UNICAST,
        Self::UNIVERSAL_MULTICAST,
        Self::UNICAST_ALL,
        Self::MULTICAST_ALL,
        Self::MULTICAST_NO_BROADCAST,
        Self::BROADCAST,
    ];

    /// `new MacAddress(...)`.
    pub fn new(options: MacAddressOptions) -> Result<Self, Error> {
        let r#type = options.r#type.unwrap_or_else(|| Self::ALL.to_owned());
        if !Self::TYPES.contains(&r#type.as_str()) {
            return Err(Error::new(
                Class::ConstraintDefinition,
                format!(
                    "The option \"type\" must be one of \"{}\".",
                    Self::TYPES.join("\", \"")
                ),
            ));
        }
        Ok(Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            normalizer: options.normalizer,
            message: options
                .message
                .unwrap_or_else(|| "This value is not a valid MAC address.".to_owned()),
            r#type,
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert(
            "normalizer",
            // `$normalizer(...)`: PHP keeps a `Closure`
            self.normalizer
                .as_ref()
                .map_or(Value::Null, Normalizer::closure),
        );
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("type", Value::from(self.r#type.as_str()));
        properties
    }
}

impl ClassName for MacAddress {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(MacAddress {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `MacAddressValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MacAddressValidator;

impl MacAddressValidator {
    /// `checkMac()`.
    fn check_mac(mac: &[u8], r#type: &str) -> bool {
        if !validate_mac(mac) {
            return false;
        }

        let sanitized = Self::sanitize(mac);
        let unicast = Self::is_unicast(&sanitized);
        let local = Self::is_local(&sanitized);
        let broadcast = Self::is_broadcast(&sanitized);

        match r#type {
            MacAddress::ALL_NO_BROADCAST => !broadcast,
            MacAddress::LOCAL_ALL => local,
            MacAddress::LOCAL_NO_BROADCAST => local && !broadcast,
            MacAddress::LOCAL_UNICAST => local && unicast,
            MacAddress::LOCAL_MULTICAST => local && !unicast,
            MacAddress::LOCAL_MULTICAST_NO_BROADCAST => local && !unicast && !broadcast,
            MacAddress::UNIVERSAL_ALL => !local,
            MacAddress::UNIVERSAL_UNICAST => !local && unicast,
            MacAddress::UNIVERSAL_MULTICAST => !local && !unicast,
            MacAddress::UNICAST_ALL => unicast,
            MacAddress::MULTICAST_ALL => !unicast,
            MacAddress::MULTICAST_NO_BROADCAST => !unicast && !broadcast,
            MacAddress::BROADCAST => broadcast,
            // MacAddress::ALL; the constructor allows no other type.
            _ => true,
        }
    }

    /// `isUnicast()`: whether a MAC address is unicast or multicast.
    fn is_unicast(sanitized: &[u8]) -> bool {
        matches!(
            sanitized.get(1),
            Some(b'0' | b'4' | b'8' | b'c' | b'2' | b'6' | b'a' | b'e')
        )
    }

    /// `isLocal()`: whether a MAC address is local or universal.
    fn is_local(sanitized: &[u8]) -> bool {
        matches!(
            sanitized.get(1),
            Some(b'2' | b'6' | b'a' | b'e' | b'3' | b'7' | b'b' | b'f')
        )
    }

    /// `isBroadcast()`.
    fn is_broadcast(sanitized: &[u8]) -> bool {
        sanitized == b"ffffffffffff"
    }

    /// `sanitize()`: `strtolower(str_replace([':', '-', '.'], '', $mac))`.
    fn sanitize(mac: &[u8]) -> Vec<u8> {
        mac.iter()
            .filter(|b| !matches!(b, b':' | b'-' | b'.'))
            .map(u8::to_ascii_lowercase)
            .collect()
    }
}

impl ConstraintValidatorInterface for MacAddressValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<MacAddress>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let mut value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));

        if let Some(normalizer) = &constraint.normalizer {
            value = normalizer.call(&value)?.to_php_string().unwrap_or_default();
        }

        if !Self::check_mac(value.as_bytes(), &constraint.r#type) {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(value), Format::NONE),
                )
                .set_code(MacAddress::INVALID_MAC_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
