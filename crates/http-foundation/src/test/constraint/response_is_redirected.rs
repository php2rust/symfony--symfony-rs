//! Port of Symfony\Component\HttpFoundation\Test\Constraint\ResponseIsRedirected.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Test/Constraint/ResponseIsRedirected.php

use super::{Constraint, response_text};
use crate::response::Response;

/// `ResponseIsRedirected`.
#[derive(Debug, Clone, Copy)]
pub struct ResponseIsRedirected {
    verbose: bool,
}

impl ResponseIsRedirected {
    /// `new ResponseIsRedirected($verbose)`: with `verbose`, the whole response is
    /// printed on failure; without, the body is left out.
    #[must_use]
    pub fn new(verbose: bool) -> Self {
        Self { verbose }
    }
}

impl Default for ResponseIsRedirected {
    fn default() -> Self {
        Self::new(true)
    }
}

impl Constraint<Response> for ResponseIsRedirected {
    fn to_string(&self) -> String {
        "is redirected".to_owned()
    }

    fn matches(&self, response: &Response) -> crate::exception::Result<bool> {
        Ok(response.is_redirect(None))
    }

    fn failure_description(&self, _response: &Response) -> String {
        format!("the Response {}", self.to_string())
    }

    fn additional_failure_description(&self, response: &Response) -> String {
        response_text(response, self.verbose)
    }
}
