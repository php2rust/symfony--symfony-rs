//! Port of Symfony\Component\Validator\Constraints\Ip.php and
//! IpValidator.php: an IPv4 and/or IPv6 address, optionally limited to or
//! excluding the private and reserved ranges.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Ip.php Constraints/IpValidator.php

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use php2rs_compatibility_tools::value::filter::{
    FILTER_FLAG_IPV4, FILTER_FLAG_IPV6, FILTER_FLAG_NO_PRIV_RANGE, FILTER_FLAG_NO_RES_RANGE,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, Normalizer, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};
use crate::php::filter_ip::validate_ip;

/// The named arguments of `new Ip(...)`.
#[derive(Debug, Clone, Default)]
pub struct IpOptions {
    pub version: Option<String>,
    pub message: Option<String>,
    pub normalizer: Option<Normalizer>,
    pub common: Common,
}

/// `Ip`.
#[derive(Debug, Clone, PartialEq)]
pub struct Ip {
    pub base: ConstraintBase,
    pub version: String,
    pub message: String,
    pub normalizer: Option<Normalizer>,
}

impl Ip {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Ip";

    pub const V4: &'static str = "4";
    pub const V6: &'static str = "6";
    pub const ALL: &'static str = "all";

    // adds inverse FILTER_FLAG_NO_RES_RANGE and FILTER_FLAG_NO_PRIV_RANGE
    // flags (skip both)
    pub const V4_NO_PUBLIC: &'static str = "4_no_public";
    pub const V6_NO_PUBLIC: &'static str = "6_no_public";
    pub const ALL_NO_PUBLIC: &'static str = "all_no_public";

    // adds FILTER_FLAG_NO_PRIV_RANGE flag (skip private ranges)
    pub const V4_NO_PRIVATE: &'static str = "4_no_priv";
    pub const V4_NO_PRIV: &'static str = Self::V4_NO_PRIVATE;
    pub const V6_NO_PRIVATE: &'static str = "6_no_priv";
    pub const V6_NO_PRIV: &'static str = Self::V6_NO_PRIVATE;
    pub const ALL_NO_PRIVATE: &'static str = "all_no_priv";
    pub const ALL_NO_PRIV: &'static str = Self::ALL_NO_PRIVATE;

    // adds FILTER_FLAG_NO_RES_RANGE flag (skip reserved ranges)
    pub const V4_NO_RESERVED: &'static str = "4_no_res";
    pub const V4_NO_RES: &'static str = Self::V4_NO_RESERVED;
    pub const V6_NO_RESERVED: &'static str = "6_no_res";
    pub const V6_NO_RES: &'static str = Self::V6_NO_RESERVED;
    pub const ALL_NO_RESERVED: &'static str = "all_no_res";
    pub const ALL_NO_RES: &'static str = Self::ALL_NO_RESERVED;

    // adds FILTER_FLAG_NO_PRIV_RANGE and FILTER_FLAG_NO_RES_RANGE flags
    // (skip both)
    pub const V4_ONLY_PUBLIC: &'static str = "4_public";
    pub const V6_ONLY_PUBLIC: &'static str = "6_public";
    pub const ALL_ONLY_PUBLIC: &'static str = "all_public";

    // adds inverse FILTER_FLAG_NO_PRIV_RANGE
    pub const V4_ONLY_PRIVATE: &'static str = "4_private";
    pub const V6_ONLY_PRIVATE: &'static str = "6_private";
    pub const ALL_ONLY_PRIVATE: &'static str = "all_private";

    // adds inverse FILTER_FLAG_NO_RES_RANGE
    pub const V4_ONLY_RESERVED: &'static str = "4_reserved";
    pub const V6_ONLY_RESERVED: &'static str = "6_reserved";
    pub const ALL_ONLY_RESERVED: &'static str = "all_reserved";

    pub const INVALID_IP_ERROR: &'static str = "b1b427ae-9f6f-41b0-aa9b-84511fbb3c5b";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::INVALID_IP_ERROR, "INVALID_IP_ERROR")];

    /// `VERSIONS`.
    pub const VERSIONS: [&'static str; 21] = [
        Self::V4,
        Self::V6,
        Self::ALL,
        Self::V4_NO_PUBLIC,
        Self::V6_NO_PUBLIC,
        Self::ALL_NO_PUBLIC,
        Self::V4_NO_PRIVATE,
        Self::V6_NO_PRIVATE,
        Self::ALL_NO_PRIVATE,
        Self::V4_NO_RESERVED,
        Self::V6_NO_RESERVED,
        Self::ALL_NO_RESERVED,
        Self::V4_ONLY_PUBLIC,
        Self::V6_ONLY_PUBLIC,
        Self::ALL_ONLY_PUBLIC,
        Self::V4_ONLY_PRIVATE,
        Self::V6_ONLY_PRIVATE,
        Self::ALL_ONLY_PRIVATE,
        Self::V4_ONLY_RESERVED,
        Self::V6_ONLY_RESERVED,
        Self::ALL_ONLY_RESERVED,
    ];

    /// `new Ip(...)`. A normalizer is a callable by its type here, so
    /// upstream's "must be a valid callable" check cannot fail.
    pub fn new(options: IpOptions) -> Result<Self, Error> {
        let version = options.version.unwrap_or_else(|| Self::V4.to_owned());
        if !Self::VERSIONS.contains(&version.as_str()) {
            return Err(Error::new(
                Class::ConstraintDefinition,
                format!(
                    "The option \"version\" must be one of \"{}\".",
                    Self::VERSIONS.join("\", \"")
                ),
            ));
        }
        Ok(Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            version,
            message: options
                .message
                .unwrap_or_else(|| "This is not a valid IP address.".to_owned()),
            normalizer: options.normalizer,
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("version", Value::from(self.version.as_str()));
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("normalizer", Normalizer::to_value(self.normalizer.as_ref()));
        properties
    }
}

impl ClassName for Ip {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Ip {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// IPv4 subnets that cannot be reached over the public internet because
/// they are special-purpose: the entries of the IANA IPv4 Special-Purpose
/// Address Registry (RFC 6890) that are not globally reachable, plus the
/// multicast range.
/// `filter_var()` covers some of them under `FILTER_FLAG_NO_PRIV_RANGE`,
/// others under `FILTER_FLAG_NO_RES_RANGE`, and ignores the other ones.
const NON_PUBLIC_V4_SUBNETS: [(Ipv4Addr, u32); 15] = [
    (Ipv4Addr::UNSPECIFIED, 8), // "this" network, including the unspecified address
    (Ipv4Addr::new(10, 0, 0, 0), 8), // private use
    (Ipv4Addr::new(100, 64, 0, 0), 10), // shared address space
    (Ipv4Addr::new(127, 0, 0, 0), 8), // loopback
    (Ipv4Addr::new(169, 254, 0, 0), 16), // link local
    (Ipv4Addr::new(172, 16, 0, 0), 12), // private use
    (Ipv4Addr::new(192, 0, 0, 0), 24), // IETF protocol assignments
    (Ipv4Addr::new(192, 0, 2, 0), 24), // documentation TEST-NET-1
    (Ipv4Addr::new(192, 88, 99, 0), 24), // 6to4 relay anycast, deprecated
    (Ipv4Addr::new(192, 168, 0, 0), 16), // private use
    (Ipv4Addr::new(198, 18, 0, 0), 15), // benchmarking
    (Ipv4Addr::new(198, 51, 100, 0), 24), // documentation TEST-NET-2
    (Ipv4Addr::new(203, 0, 113, 0), 24), // documentation TEST-NET-3
    (Ipv4Addr::new(224, 0, 0, 0), 4), // multicast
    (Ipv4Addr::new(240, 0, 0, 0), 4), // reserved, including the broadcast address
];

/// IPv6 subnets that cannot be reached over the public internet, either
/// because they are special-purpose or because they carry a non-public IPv4
/// address: the entries of the IANA IPv6 Special-Purpose Address Registry
/// (RFC 6890) that are not globally reachable, plus the multicast range.
const NON_PUBLIC_V6_SUBNETS: [(Ipv6Addr, u32); 14] = [
    (Ipv6Addr::LOCALHOST, 128),                           // loopback
    (Ipv6Addr::new(0xfc00, 0, 0, 0, 0, 0, 0, 0), 7),      // unique local address
    (Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 0), 10),     // link local address
    (Ipv6Addr::new(0xfec0, 0, 0, 0, 0, 0, 0, 0), 10), // site local address, deprecated by RFC 3879
    (Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0, 0), 96), // IPv4-mapped
    (Ipv6Addr::UNSPECIFIED, 96), // IPv4-compatible, including the unspecified address
    (Ipv6Addr::new(0x100, 0, 0, 0, 0, 0, 0, 0), 64), // discard-only
    (Ipv6Addr::new(0x2002, 0, 0, 0, 0, 0, 0, 0), 16), // 6to4
    (Ipv6Addr::new(0x2001, 0, 0, 0, 0, 0, 0, 0), 32), // Teredo tunneling
    (Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0), 32), // documentation
    (Ipv6Addr::new(0x2001, 2, 0, 0, 0, 0, 0, 0), 48), // benchmarking
    (Ipv6Addr::new(0x64, 0xff9b, 0, 0, 0, 0, 0, 0), 96), // NAT64 well-known prefix
    (Ipv6Addr::new(0x64, 0xff9b, 1, 0, 0, 0, 0, 0), 48), // NAT64 local-use prefix
    (Ipv6Addr::new(0xff00, 0, 0, 0, 0, 0, 0, 0), 8), // multicast
];

/// `IpValidator::isNonPublicIp()`: whether an address belongs to one of the
/// non-public subnets, whatever its textual spelling. `None` for an address
/// that cannot be read (`@inet_pton($ip)` is `false`), which upstream counts
/// as non-public.
fn is_non_public_ip(ip: &[u8]) -> Option<bool> {
    let ip: IpAddr = str::from_utf8(ip).ok()?.parse().ok()?;
    Some(match ip {
        IpAddr::V4(ip) => NON_PUBLIC_V4_SUBNETS
            .iter()
            .any(|(subnet, bits)| (ip.to_bits() ^ subnet.to_bits()) >> (u32::BITS - bits) == 0),
        IpAddr::V6(ip) => NON_PUBLIC_V6_SUBNETS
            .iter()
            .any(|(subnet, bits)| (ip.to_bits() ^ subnet.to_bits()) >> (u128::BITS - bits) == 0),
    })
}

/// `IpValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct IpValidator;

impl IpValidator {
    /// `IpValidator::checkIp()`.
    pub fn check_ip(ip: &[u8], version: &str) -> bool {
        let flag = match version {
            Ip::V4 | Ip::V4_NO_PUBLIC | Ip::V4_ONLY_PRIVATE | Ip::V4_ONLY_RESERVED => {
                FILTER_FLAG_IPV4
            }
            Ip::V6 | Ip::V6_NO_PUBLIC | Ip::V6_ONLY_PRIVATE | Ip::V6_ONLY_RESERVED => {
                FILTER_FLAG_IPV6
            }
            Ip::V4_NO_PRIVATE => FILTER_FLAG_IPV4 | FILTER_FLAG_NO_PRIV_RANGE,
            Ip::V6_NO_PRIVATE => FILTER_FLAG_IPV6 | FILTER_FLAG_NO_PRIV_RANGE,
            Ip::ALL_NO_PRIVATE => FILTER_FLAG_NO_PRIV_RANGE,
            Ip::V4_NO_RESERVED => FILTER_FLAG_IPV4 | FILTER_FLAG_NO_RES_RANGE,
            Ip::V6_NO_RESERVED => FILTER_FLAG_IPV6 | FILTER_FLAG_NO_RES_RANGE,
            Ip::ALL_NO_RESERVED => FILTER_FLAG_NO_RES_RANGE,
            Ip::V4_ONLY_PUBLIC => {
                FILTER_FLAG_IPV4 | FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE
            }
            Ip::V6_ONLY_PUBLIC => {
                FILTER_FLAG_IPV6 | FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE
            }
            Ip::ALL_ONLY_PUBLIC => FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE,
            _ => 0,
        };

        if !validate_ip(ip, flag) {
            return false;
        }

        if flag & (FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE) != 0
            && is_non_public_ip(ip).unwrap_or(true)
        {
            return false;
        }

        // filter_var() considers some of the non-public subnets as public
        if matches!(
            version,
            Ip::V4_NO_PUBLIC | Ip::V6_NO_PUBLIC | Ip::ALL_NO_PUBLIC
        ) && is_non_public_ip(ip) == Some(true)
        {
            return true;
        }

        let inverse_flag = match version {
            Ip::V4_NO_PUBLIC | Ip::V6_NO_PUBLIC | Ip::ALL_NO_PUBLIC => {
                FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE
            }
            Ip::V4_ONLY_PRIVATE | Ip::V6_ONLY_PRIVATE | Ip::ALL_ONLY_PRIVATE => {
                FILTER_FLAG_NO_PRIV_RANGE
            }
            Ip::V4_ONLY_RESERVED | Ip::V6_ONLY_RESERVED | Ip::ALL_ONLY_RESERVED => {
                FILTER_FLAG_NO_RES_RANGE
            }
            _ => 0,
        };

        !(inverse_flag != 0 && validate_ip(ip, inverse_flag))
    }
}

impl ConstraintValidatorInterface for IpValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Ip>(constraint)?;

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

        if !Self::check_ip(value.as_bytes(), &constraint.version) {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(value), Format::NONE),
                )
                .set_code(Ip::INVALID_IP_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
