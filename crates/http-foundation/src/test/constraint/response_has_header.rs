//! Port of Symfony\Component\HttpFoundation\Test\Constraint\ResponseHasHeader.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Test/Constraint/ResponseHasHeader.php

use super::Constraint;
use crate::response::Response;

/// `ResponseHasHeader`.
#[derive(Debug, Clone)]
pub struct ResponseHasHeader {
    header_name: String,
}

impl ResponseHasHeader {
    /// `new ResponseHasHeader($headerName)`.
    #[must_use]
    pub fn new(header_name: &str) -> Self {
        Self {
            header_name: header_name.to_owned(),
        }
    }
}

impl Constraint<Response> for ResponseHasHeader {
    fn to_string(&self) -> String {
        format!("has header \"{}\"", self.header_name)
    }

    fn matches(&self, response: &Response) -> crate::exception::Result<bool> {
        Ok(response.headers().has(&self.header_name))
    }

    fn failure_description(&self, _response: &Response) -> String {
        format!("the Response {}", self.to_string())
    }
}
