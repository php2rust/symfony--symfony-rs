//! Port of Symfony\Component\Security\Http\EntryPoint\RedirectAuthenticationEntryPoint.php:
//! redirects the user to a path or a route to start the authentication.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EntryPoint/RedirectAuthenticationEntryPoint.php

use std::sync::Arc;

use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;

use super::AuthenticationEntryPointInterface;
use crate::http_utils::HttpUtils;

/// `final class RedirectAuthenticationEntryPoint implements
/// AuthenticationEntryPointInterface`.
pub struct RedirectAuthenticationEntryPoint {
    http_utils: Arc<HttpUtils>,
    path: String,
}

impl RedirectAuthenticationEntryPoint {
    /// `RedirectAuthenticationEntryPoint::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Security\\Http\\EntryPoint\\RedirectAuthenticationEntryPoint";

    /// `new RedirectAuthenticationEntryPoint($httpUtils, $path)`: a path,
    /// an absolute URL or a route name.
    pub fn new(http_utils: Arc<HttpUtils>, path: impl Into<String>) -> Self {
        Self {
            http_utils,
            path: path.into(),
        }
    }
}

impl AuthenticationEntryPointInterface for RedirectAuthenticationEntryPoint {
    fn start(
        &self,
        request: &RequestHandle,
        _auth_exception: Option<&Error>,
    ) -> Result<Response, Throwable> {
        let url = request.with_mut(|r| self.http_utils.generate_uri(r, self.path.as_bytes()))?;
        let response = RedirectResponse::new(url, 302, Vec::<(&str, &str)>::new())
            .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(Response::from(response))
    }
}
