//! Port of Symfony\Component\HttpFoundation\Test\Constraint\ResponseIsSuccessful.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Test/Constraint/ResponseIsSuccessful.php

use super::{Constraint, response_text};
use crate::response::Response;

/// `ResponseIsSuccessful`.
#[derive(Debug, Clone, Copy)]
pub struct ResponseIsSuccessful {
    verbose: bool,
}

impl ResponseIsSuccessful {
    /// `new ResponseIsSuccessful($verbose)`: with `verbose`, the whole response is
    /// printed on failure; without, the body is left out.
    #[must_use]
    pub fn new(verbose: bool) -> Self {
        Self { verbose }
    }
}

impl Default for ResponseIsSuccessful {
    fn default() -> Self {
        Self::new(true)
    }
}

impl Constraint<Response> for ResponseIsSuccessful {
    fn to_string(&self) -> String {
        "is successful".to_owned()
    }

    fn matches(&self, response: &Response) -> crate::exception::Result<bool> {
        Ok(response.is_successful())
    }

    fn failure_description(&self, _response: &Response) -> String {
        format!("the Response {}", self.to_string())
    }

    fn additional_failure_description(&self, response: &Response) -> String {
        response_text(response, self.verbose)
    }
}
