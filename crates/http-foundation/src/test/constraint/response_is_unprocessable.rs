//! Port of Symfony\Component\HttpFoundation\Test\Constraint\ResponseIsUnprocessable.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Test/Constraint/ResponseIsUnprocessable.php

use super::{Constraint, response_text};
use crate::response::Response;

/// `ResponseIsUnprocessable`.
#[derive(Debug, Clone, Copy)]
pub struct ResponseIsUnprocessable {
    verbose: bool,
}

impl ResponseIsUnprocessable {
    /// `new ResponseIsUnprocessable($verbose)`: with `verbose`, the whole response is
    /// printed on failure; without, the body is left out.
    #[must_use]
    pub fn new(verbose: bool) -> Self {
        Self { verbose }
    }
}

impl Default for ResponseIsUnprocessable {
    fn default() -> Self {
        Self::new(true)
    }
}

impl Constraint<Response> for ResponseIsUnprocessable {
    fn to_string(&self) -> String {
        "is unprocessable".to_owned()
    }

    fn matches(&self, response: &Response) -> crate::exception::Result<bool> {
        Ok(Response::HTTP_UNPROCESSABLE_ENTITY == response.get_status_code())
    }

    fn failure_description(&self, _response: &Response) -> String {
        format!("the Response {}", self.to_string())
    }

    fn additional_failure_description(&self, response: &Response) -> String {
        response_text(response, self.verbose)
    }
}
