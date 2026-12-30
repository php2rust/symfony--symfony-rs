//! What `unserialize()` reads of this crate: the token that a session
//! holds, and the exceptions of a failed sign-in.
//!
//! PHP's autoloader finds each class. Here, a table must have them before a
//! session of another process is read.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::serialize::Classes;
use php2rs_compatibility_tools::value::{Object, PhpArray};
use symfony_security_core::Error;

#[cfg(feature = "oidc")]
use crate::access_token::oidc::exception::{
    INVALID_SIGNATURE_EXCEPTION, MISSING_CLAIM_EXCEPTION, invalid_signature, missing_claim,
};
use crate::authenticator::token::post_authentication_token;
use crate::exception_object::ExceptionObject;
use crate::login_link::exception::{
    INVALID_LOGIN_LINK_AUTHENTICATION_EXCEPTION, invalid_login_link_authentication,
};

/// Adds the classes of security-core and those of this crate to an
/// `unserialize()` class table.
pub fn allow_classes(classes: &mut Classes) -> &mut Classes {
    symfony_security_core::php::allow_classes(classes);
    post_authentication_token::allow_class(classes);
    allow_exception(classes, INVALID_LOGIN_LINK_AUTHENTICATION_EXCEPTION, || {
        invalid_login_link_authentication("", None)
    });
    #[cfg(feature = "oidc")]
    {
        allow_exception(classes, INVALID_SIGNATURE_EXCEPTION, invalid_signature);
        allow_exception(classes, MISSING_CLAIM_EXCEPTION, || missing_claim(""));
    }
    classes
}

/// Adds a class that extends an authentication exception. `exception` makes
/// a new exception of the class.
pub fn allow_exception(classes: &mut Classes, class: &str, exception: fn() -> Error) {
    classes.allow_with_try(
        class,
        Arc::new(move |data: PhpArray| {
            ExceptionObject::unserialize_subclass(exception(), &data)
                .map(|object| Arc::new(object) as Object)
                .map_err(|e| e.to_thrown())
        }),
    );
}
