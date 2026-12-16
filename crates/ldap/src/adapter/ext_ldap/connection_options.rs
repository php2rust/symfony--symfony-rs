//! Port of Symfony\Component\Ldap\Adapter\ExtLdap\ConnectionOptions.php:
//! the `LDAP_OPT_*` options a connection takes by name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Adapter/ExtLdap/ConnectionOptions.php

use crate::exception::{Class, Error};

/// `ConnectionOptions::class`.
pub const CLASS: &str = "Symfony\\Component\\Ldap\\Adapter\\ExtLdap\\ConnectionOptions";

/// The constants of the class, in their declaration order.
pub const CONSTANTS: &[(&str, i64)] = &[
    ("API_INFO", 0x00),
    ("DEREF", 0x02),
    ("SIZELIMIT", 0x03),
    ("TIMELIMIT", 0x04),
    ("REFERRALS", 0x08),
    ("RESTART", 0x09),
    ("PROTOCOL_VERSION", 0x11),
    ("SERVER_CONTROLS", 0x12),
    ("CLIENT_CONTROLS", 0x13),
    ("API_FEATURE_INFO", 0x15),
    ("HOST_NAME", 0x30),
    ("ERROR_NUMBER", 0x31),
    ("ERROR_STRING", 0x32),
    ("MATCHED_DN", 0x33),
    ("DEBUG_LEVEL", 0x5001),
    ("TIMEOUT", 0x5002),
    ("NETWORK_TIMEOUT", 0x5005),
    ("X_TLS_CACERTFILE", 0x6002),
    ("X_TLS_CACERTDIR", 0x6003),
    ("X_TLS_CERTFILE", 0x6004),
    ("X_TLS_CRL_ALL", 0x02),
    ("X_TLS_CRL_NONE", 0x00),
    ("X_TLS_CRL_PEER", 0x01),
    ("X_TLS_KEYFILE", 0x6005),
    ("X_TLS_REQUIRE_CERT", 0x6006),
    ("X_TLS_PROTOCOL_MIN", 0x6007),
    ("X_TLS_CIPHER_SUITE", 0x6008),
    ("X_TLS_RANDOM_FILE", 0x6009),
    ("X_TLS_CRLFILE", 0x6010),
    ("X_TLS_PACKAGE", 0x6011),
    ("X_TLS_CRLCHECK", 0x600b),
    ("X_TLS_DHFILE", 0x600e),
    ("X_SASL_MECH", 0x6100),
    ("X_SASL_REALM", 0x6101),
    ("X_SASL_AUTHCID", 0x6102),
    ("X_SASL_AUTHZID", 0x6103),
    ("X_KEEPALIVE_IDLE", 0x6300),
    ("X_KEEPALIVE_PROBES", 0x6301),
    ("X_KEEPALIVE_INTERVAL", 0x6302),
];

/// `ConnectionOptions::getOptionName($name)`.
pub fn get_option_name(name: &str) -> String {
    format!("{CLASS}::{}", name.to_uppercase())
}

/// `ConnectionOptions::getOption($name)`.
///
/// # Errors
///
/// `LdapException` for an unknown option.
pub fn get_option(name: &str) -> Result<i64, Error> {
    let upper = name.to_uppercase();
    CONSTANTS
        .iter()
        .find(|(constant, _)| *constant == upper)
        .map(|(_, value)| *value)
        .ok_or_else(|| Error::new(Class::Ldap, format!("Unknown option \"{name}\".")))
}

/// `ConnectionOptions::isOption($name)`.
pub fn is_option(name: &str) -> bool {
    get_option(name).is_ok()
}
