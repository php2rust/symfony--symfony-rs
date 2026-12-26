//! Port of Symfony\Component\Security\Core\Authentication\AuthenticationMethod.php:
//! the names of the authentication methods that a token can hold a proof
//! of. They are the values of RFC 8176, and [`UNSPECIFIED`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/AuthenticationMethod.php

/// `AuthenticationMethod::UNSPECIFIED`.
pub const UNSPECIFIED: &str = "*";
/// `AuthenticationMethod::FACE`.
pub const FACE: &str = "face";
/// `AuthenticationMethod::FINGERPRINT`.
pub const FINGERPRINT: &str = "fpt";
/// `AuthenticationMethod::GEOLOCATION`.
pub const GEOLOCATION: &str = "geo";
/// `AuthenticationMethod::HARDWARE_KEY`.
pub const HARDWARE_KEY: &str = "hwk";
/// `AuthenticationMethod::IRIS`.
pub const IRIS: &str = "iris";
/// `AuthenticationMethod::KNOWLEDGE_BASED`.
pub const KNOWLEDGE_BASED: &str = "kba";
/// `AuthenticationMethod::MULTIPLE_CHANNELS`.
pub const MULTIPLE_CHANNELS: &str = "mca";
/// `AuthenticationMethod::MULTIPLE_FACTORS`.
pub const MULTIPLE_FACTORS: &str = "mfa";
/// `AuthenticationMethod::ONE_TIME_PASSWORD`.
pub const ONE_TIME_PASSWORD: &str = "otp";
/// `AuthenticationMethod::PIN`.
pub const PIN: &str = "pin";
/// `AuthenticationMethod::PASSWORD`.
pub const PASSWORD: &str = "pwd";
/// `AuthenticationMethod::RISK_BASED`.
pub const RISK_BASED: &str = "rba";
/// `AuthenticationMethod::RETINA`.
pub const RETINA: &str = "retina";
/// `AuthenticationMethod::SMART_CARD`.
pub const SMART_CARD: &str = "sc";
/// `AuthenticationMethod::SMS`.
pub const SMS: &str = "sms";
/// `AuthenticationMethod::SOFTWARE_KEY`.
pub const SOFTWARE_KEY: &str = "swk";
/// `AuthenticationMethod::TELEPHONE_CALL`.
pub const TELEPHONE_CALL: &str = "tel";
/// `AuthenticationMethod::USER_PRESENCE`.
pub const USER_PRESENCE: &str = "user";
/// `AuthenticationMethod::VOICE`.
pub const VOICE: &str = "vbm";
/// `AuthenticationMethod::WINDOWS_INTEGRATED`.
pub const WINDOWS_INTEGRATED: &str = "wia";
