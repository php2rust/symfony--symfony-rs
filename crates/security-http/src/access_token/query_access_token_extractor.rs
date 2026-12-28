//! Port of Symfony\Component\Security\Http\AccessToken\QueryAccessTokenExtractor.php:
//! the access token of a query parameter (RFC 6750, section 2.3).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/QueryAccessTokenExtractor.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_http_foundation::request::Request;
use symfony_http_kernel::exception::Throwable;

use super::AccessTokenExtractorInterface;

/// `final class QueryAccessTokenExtractor`.
pub struct QueryAccessTokenExtractor {
    parameter: String,
}

impl QueryAccessTokenExtractor {
    /// `QueryAccessTokenExtractor::PARAMETER`.
    pub const PARAMETER: &'static str = "access_token";

    /// `new QueryAccessTokenExtractor($parameter)`.
    pub fn new(parameter: &str) -> Self {
        Self {
            parameter: parameter.to_owned(),
        }
    }
}

impl Default for QueryAccessTokenExtractor {
    fn default() -> Self {
        Self::new(Self::PARAMETER)
    }
}

impl AccessTokenExtractorInterface for QueryAccessTokenExtractor {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Http\\AccessToken\\QueryAccessTokenExtractor"
    }

    fn extract_access_token(&self, request: &mut Request) -> Result<Option<String>, Throwable> {
        let parameter = request
            .query()
            .get(&self.parameter, Value::Null)
            .map_err(|e| -> Throwable { Arc::new(e) })?;

        Ok(match parameter {
            Value::String(parameter) => Some(parameter.to_string_lossy().into_owned()),
            _ => None,
        })
    }
}
