//! Port of Symfony\Component\Asset\Context\RequestStackContext.php: the
//! main request of a request stack, or defaults without one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset Context/RequestStackContext.php

use std::fmt;

use symfony_http_foundation::request_stack::RequestStack;

use super::ContextInterface;
use crate::exception::Result;

/// `class RequestStackContext`.
pub struct RequestStackContext {
    request_stack: RequestStack,
    base_path: Vec<u8>,
    secure: bool,
}

impl fmt::Debug for RequestStackContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RequestStackContext")
            .field("base_path", &String::from_utf8_lossy(&self.base_path))
            .field("secure", &self.secure)
            .finish_non_exhaustive()
    }
}

impl RequestStackContext {
    /// `new RequestStackContext($requestStack, $basePath, $secure)`;
    /// upstream's defaults are `''` and `false`.
    pub fn new(request_stack: RequestStack, base_path: impl Into<Vec<u8>>, secure: bool) -> Self {
        Self {
            request_stack,
            base_path: base_path.into(),
            secure,
        }
    }
}

impl ContextInterface for RequestStackContext {
    fn get_base_path(&self) -> Result<Vec<u8>> {
        let Some(request) = self.request_stack.get_main_request() else {
            return Ok(self.base_path.clone());
        };

        Ok(request
            .with_mut(symfony_http_foundation::request::Request::get_base_path)?
            .as_bytes()
            .to_vec())
    }

    fn is_secure(&self) -> Result<bool> {
        let Some(request) = self.request_stack.get_main_request() else {
            return Ok(self.secure);
        };

        Ok(request.with_mut(symfony_http_foundation::request::Request::is_secure)?)
    }
}
