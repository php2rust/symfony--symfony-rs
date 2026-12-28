//! Port of Symfony\Component\Security\Http\Authenticator\Passport\Credentials\CustomCredentials.php:
//! credentials that a callable checks.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Passport/Credentials/CustomCredentials.php

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::Value;
use symfony_security_core::exception::{Class, Error};
use symfony_security_core::user::UserRef;

use super::CredentialsInterface;
use crate::authenticator::passport::badge::BadgeInterface;

/// `CustomCredentials::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Credentials\\CustomCredentials";

/// The checker: the credentials and the user give `true` when the
/// credentials are valid; any other value (or a thrown exception) fails.
pub type CustomCredentialsChecker =
    Box<dyn Fn(&Value, &UserRef) -> Result<Value, Error> + Send + Sync>;

/// `class CustomCredentials implements CredentialsInterface`.
#[expect(clippy::struct_field_names, reason = "upstream's property names")]
pub struct CustomCredentials {
    custom_credentials_checker: CustomCredentialsChecker,
    credentials: Value,
    resolved: AtomicBool,
}

impl fmt::Debug for CustomCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CustomCredentials")
            .field("resolved", &self.is_resolved())
            .finish_non_exhaustive()
    }
}

impl CustomCredentials {
    /// `new CustomCredentials($customCredentialsChecker, $credentials)`.
    pub fn new(
        custom_credentials_checker: impl Fn(&Value, &UserRef) -> Result<Value, Error>
        + Send
        + Sync
        + 'static,
        credentials: Value,
    ) -> Self {
        Self {
            custom_credentials_checker: Box::new(custom_credentials_checker),
            credentials,
            resolved: AtomicBool::new(false),
        }
    }

    /// `executeCustomChecker($user)`.
    ///
    /// # Errors
    ///
    /// `BadCredentialsException` when the checker does not return `true`,
    /// or what the checker throws.
    pub fn execute_custom_checker(&self, user: &UserRef) -> Result<(), Error> {
        let checker = &self.custom_credentials_checker;

        if checker(&self.credentials, user)? != Value::Bool(true) {
            return Err(Error::new(
                Class::BadCredentials,
                "Credentials check failed as the callable passed to CustomCredentials did not return \"true\".",
            ));
        }

        self.resolved.store(true, Ordering::SeqCst);
        Ok(())
    }
}

impl BadgeInterface for CustomCredentials {
    fn class(&self) -> &str {
        CLASS
    }

    fn is_resolved(&self) -> bool {
        self.resolved.load(Ordering::SeqCst)
    }
}

impl CredentialsInterface for CustomCredentials {}
