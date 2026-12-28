//! Port of Symfony\Component\HttpFoundation\Test\Constraint\ResponseFormatSame.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Test/Constraint/ResponseFormatSame.php

use php2rs_compatibility_tools::value::PhpString;

use super::{Constraint, response_text};
use crate::request::Request;
use crate::response::Response;

/// `ResponseFormatSame`.
#[derive(Debug, Clone)]
pub struct ResponseFormatSame {
    request: Request,
    format: Option<String>,
    verbose: bool,
}

impl ResponseFormatSame {
    /// `new ResponseFormatSame($request, $format, $verbose)`.
    #[must_use]
    pub fn new(request: Request, format: Option<&str>, verbose: bool) -> Self {
        Self {
            request,
            format: format.map(str::to_owned),
            verbose,
        }
    }
}

impl Constraint<Response> for ResponseFormatSame {
    fn to_string(&self) -> String {
        format!("format is {}", self.format.as_deref().unwrap_or("null"))
    }

    fn matches(&self, response: &Response) -> crate::exception::Result<bool> {
        let content_type = response.headers().get("Content-Type", None);
        let format = self
            .request
            .get_format(content_type.as_ref().map(PhpString::as_bytes), false);
        Ok(format.as_ref().map(PhpString::as_bytes) == self.format.as_deref().map(str::as_bytes))
    }

    fn failure_description(&self, _response: &Response) -> String {
        format!("the Response {}", self.to_string())
    }

    fn additional_failure_description(&self, response: &Response) -> String {
        response_text(response, self.verbose)
    }
}
