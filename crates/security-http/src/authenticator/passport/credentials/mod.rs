//! Port of Symfony\Component\Security\Http\Authenticator\Passport\Credentials\CredentialsInterface.php:
//! credentials are badges that a listener must resolve.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Passport/Credentials/CredentialsInterface.php

pub mod custom_credentials;
pub mod password_credentials;

pub use custom_credentials::CustomCredentials;
pub use password_credentials::PasswordCredentials;

use super::badge::BadgeInterface;

/// `interface CredentialsInterface extends BadgeInterface`.
pub trait CredentialsInterface: BadgeInterface {}
