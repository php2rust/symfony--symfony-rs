//! Port of Symfony\Component\Security\Http\LoginLink\Exception\*.php:
//! the exceptions of the login links, as security-core errors of a
//! subclass.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http LoginLink/Exception/ExpiredLoginLinkException.php LoginLink/Exception/InvalidLoginLinkAuthenticationException.php LoginLink/Exception/InvalidLoginLinkException.php LoginLink/Exception/InvalidLoginLinkExceptionInterface.php

use symfony_security_core::Error;
use symfony_security_core::exception::{Class, Subclass};

/// `InvalidLoginLinkExceptionInterface::class`.
pub const INVALID_LOGIN_LINK_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\LoginLink\\Exception\\InvalidLoginLinkExceptionInterface";

/// `ExpiredLoginLinkException::class`.
pub const EXPIRED_LOGIN_LINK_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Http\\LoginLink\\Exception\\ExpiredLoginLinkException";

/// `InvalidLoginLinkException::class`.
pub const INVALID_LOGIN_LINK_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Http\\LoginLink\\Exception\\InvalidLoginLinkException";

/// `InvalidLoginLinkAuthenticationException::class`.
pub const INVALID_LOGIN_LINK_AUTHENTICATION_EXCEPTION: &str = "Symfony\\Component\\Security\\Http\\LoginLink\\Exception\\InvalidLoginLinkAuthenticationException";

/// An error of a class that extends another one.
pub(crate) fn subclass(
    name: &'static str,
    parent: Class,
    interfaces: &'static [&'static str],
    message_key: Option<&'static str>,
    message: &str,
    previous: Option<Error>,
) -> Error {
    let error = Error::new(
        Class::Subclass(Box::new(Subclass {
            name,
            parent,
            interfaces,
            message_key,
        })),
        message,
    );
    match previous {
        Some(previous) => error.with_previous(previous),
        None => error,
    }
}

/// `new ExpiredLoginLinkException($message, 0, $previous)` (extends
/// `ExpiredSignatureException`).
pub fn expired_login_link(message: &str, previous: Option<Error>) -> Error {
    subclass(
        EXPIRED_LOGIN_LINK_EXCEPTION,
        Class::ExpiredSignature,
        &[INVALID_LOGIN_LINK_EXCEPTION_INTERFACE],
        None,
        message,
        previous,
    )
}

/// `new InvalidLoginLinkException($message, 0, $previous)` (extends
/// `\RuntimeException`).
pub fn invalid_login_link(message: &str, previous: Option<Error>) -> Error {
    subclass(
        INVALID_LOGIN_LINK_EXCEPTION,
        Error::php("RuntimeException", "").class,
        &[INVALID_LOGIN_LINK_EXCEPTION_INTERFACE],
        None,
        message,
        previous,
    )
}

/// `new InvalidLoginLinkAuthenticationException($message, 0, $previous)`
/// (extends `AuthenticationException`; its message key is
/// `Invalid or expired login link.`).
pub fn invalid_login_link_authentication(message: &str, previous: Option<Error>) -> Error {
    subclass(
        INVALID_LOGIN_LINK_AUTHENTICATION_EXCEPTION,
        Class::Authentication,
        &[],
        Some("Invalid or expired login link."),
        message,
        previous,
    )
}
