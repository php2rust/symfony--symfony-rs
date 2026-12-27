//! Port of Symfony\Component\Security\Http\AccessToken\ChainAccessTokenExtractor.php:
//! the first access token that one of several extractors finds.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/ChainAccessTokenExtractor.php

use std::sync::Arc;

use symfony_http_foundation::request::Request;
use symfony_http_kernel::exception::Throwable;

use super::AccessTokenExtractorInterface;

/// `final class ChainAccessTokenExtractor`.
pub struct ChainAccessTokenExtractor {
    access_token_extractors: Vec<Arc<dyn AccessTokenExtractorInterface>>,
}

impl ChainAccessTokenExtractor {
    /// `new ChainAccessTokenExtractor($accessTokenExtractors)`.
    pub fn new(access_token_extractors: Vec<Arc<dyn AccessTokenExtractorInterface>>) -> Self {
        Self {
            access_token_extractors,
        }
    }
}

impl AccessTokenExtractorInterface for ChainAccessTokenExtractor {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Http\\AccessToken\\ChainAccessTokenExtractor"
    }

    fn extract_access_token(&self, request: &mut Request) -> Result<Option<String>, Throwable> {
        for extractor in &self.access_token_extractors {
            // PHP's truthiness: neither null, '' nor '0'.
            if let Some(access_token) = extractor.extract_access_token(request)?
                && !access_token.is_empty()
                && access_token != "0"
            {
                return Ok(Some(access_token));
            }
        }

        Ok(None)
    }
}
