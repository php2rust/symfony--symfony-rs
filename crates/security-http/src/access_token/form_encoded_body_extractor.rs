//! Port of Symfony\Component\Security\Http\AccessToken\FormEncodedBodyExtractor.php:
//! the access token of a form-encoded POST body (RFC 6750, section 2.2).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/FormEncodedBodyExtractor.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_http_foundation::request::Request;
use symfony_http_kernel::exception::Throwable;

use super::AccessTokenExtractorInterface;

/// `final class FormEncodedBodyExtractor`.
pub struct FormEncodedBodyExtractor {
    parameter: String,
}

impl Default for FormEncodedBodyExtractor {
    fn default() -> Self {
        Self::new("access_token")
    }
}

impl FormEncodedBodyExtractor {
    /// `new FormEncodedBodyExtractor($parameter)`.
    pub fn new(parameter: &str) -> Self {
        Self {
            parameter: parameter.to_owned(),
        }
    }
}

fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

impl AccessTokenExtractorInterface for FormEncodedBodyExtractor {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Http\\AccessToken\\FormEncodedBodyExtractor"
    }

    fn extract_access_token(&self, request: &mut Request) -> Result<Option<String>, Throwable> {
        let content_type = request
            .headers()
            .get("CONTENT_TYPE", Some(""))
            .unwrap_or_default();
        if request.get_method().map_err(boxed)?.as_bytes() != b"POST"
            || !content_type
                .as_bytes()
                .starts_with(b"application/x-www-form-urlencoded")
        {
            return Ok(None);
        }
        let parameter = request
            .request()
            .get(&self.parameter, Value::Null)
            .map_err(boxed)?;

        Ok(match parameter {
            Value::String(parameter) => Some(parameter.to_string_lossy().into_owned()),
            _ => None,
        })
    }
}
