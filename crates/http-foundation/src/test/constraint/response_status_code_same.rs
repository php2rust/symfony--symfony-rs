//! Port of Symfony\Component\HttpFoundation\Test\Constraint\ResponseStatusCodeSame.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Test/Constraint/ResponseStatusCodeSame.php

use super::{Constraint, response_text};
use crate::response::Response;

/// `ResponseStatusCodeSame`.
#[derive(Debug, Clone, Copy)]
pub struct ResponseStatusCodeSame {
    status_code: i64,
    verbose: bool,
}

impl ResponseStatusCodeSame {
    /// `new ResponseStatusCodeSame($statusCode, $verbose)`.
    #[must_use]
    pub fn new(status_code: i64, verbose: bool) -> Self {
        Self {
            status_code,
            verbose,
        }
    }
}

impl Constraint<Response> for ResponseStatusCodeSame {
    fn to_string(&self) -> String {
        format!("status code is {}", self.status_code)
    }

    fn matches(&self, response: &Response) -> crate::exception::Result<bool> {
        Ok(self.status_code == response.get_status_code())
    }

    fn failure_description(&self, _response: &Response) -> String {
        format!("the Response {}", self.to_string())
    }

    fn additional_failure_description(&self, response: &Response) -> String {
        response_text(response, self.verbose)
    }
}
