//! Port of Symfony\Component\Security\Http\Exception\InvalidCsrfTokenException.php:
//! thrown when the CSRF token checked by the `#[IsCsrfTokenValid]`
//! attribute is invalid.
//!
//! Unlike its security-core counterpart, which reports an authentication
//! failure, this one reports a forbidden request: the controller is reached
//! by an already identified caller.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Exception/InvalidCsrfTokenException.php

use symfony_http_kernel::exception::{HttpArgs, HttpException};

/// `InvalidCsrfTokenException::class`.
pub const INVALID_CSRF_TOKEN_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Http\\Exception\\InvalidCsrfTokenException";

/// `new InvalidCsrfTokenException($message, $previous, $code, $headers)`:
/// an `HttpException` with the status 403. An empty message is upstream's
/// default, `Invalid CSRF token.`
pub fn invalid_csrf_token(mut args: HttpArgs) -> HttpException {
    if args.message.as_bytes().is_empty() {
        args.message = "Invalid CSRF token.".into();
    }
    HttpException::subclass(INVALID_CSRF_TOKEN_EXCEPTION, 403, args)
}
