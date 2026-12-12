//! Port of Symfony\Component\Security\Http\Authorization\AccessDeniedHandlerInterface.php:
//! the handler of an `AccessDeniedException` for a fully authenticated
//! user.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authorization/AccessDeniedHandlerInterface.php

use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;

/// `interface AccessDeniedHandlerInterface`.
pub trait AccessDeniedHandlerInterface: Send + Sync {
    /// `handle($request, $accessDeniedException)`: the response, or `None`
    /// to leave the exception to the kernel.
    ///
    /// # Errors
    ///
    /// What the handler throws.
    fn handle(
        &self,
        request: &RequestHandle,
        access_denied_exception: &Error,
    ) -> Result<Option<Response>, Throwable>;
}
