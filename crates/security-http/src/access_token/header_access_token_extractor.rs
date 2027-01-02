//! Port of Symfony\Component\Security\Http\AccessToken\HeaderAccessTokenExtractor.php:
//! the access token of a request header (RFC 6750, section 2.1).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/HeaderAccessTokenExtractor.php

use std::sync::Arc;

use php2rs_compatibility_tools::regex::Pcre;
use symfony_http_foundation::request::Request;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};

use super::AccessTokenExtractorInterface;

/// `final class HeaderAccessTokenExtractor`.
pub struct HeaderAccessTokenExtractor {
    header_parameter: String,
    regex: Vec<u8>,
}

impl Default for HeaderAccessTokenExtractor {
    fn default() -> Self {
        Self::new("Authorization", "Bearer")
    }
}

impl HeaderAccessTokenExtractor {
    /// `new HeaderAccessTokenExtractor($headerParameter, $tokenType)`.
    pub fn new(header_parameter: &str, token_type: &str) -> Self {
        let mut pattern = b"/^".to_vec();
        if !token_type.is_empty() {
            pattern.extend(php2rs_compatibility_tools::regex::preg_quote(
                token_type.as_bytes(),
                None,
            ));
            pattern.extend_from_slice(b"\\s+");
        }
        pattern.extend_from_slice(b"([a-zA-Z0-9\\-_\\+~\\/\\.]+=*)$/i");
        Self {
            header_parameter: header_parameter.to_owned(),
            regex: pattern,
        }
    }
}

impl AccessTokenExtractorInterface for HeaderAccessTokenExtractor {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Http\\AccessToken\\HeaderAccessTokenExtractor"
    }

    fn extract_access_token(&self, request: &mut Request) -> Result<Option<String>, Throwable> {
        if !request.headers().has(&self.header_parameter) {
            return Ok(None);
        }
        let Some(header) = request.headers().get(&self.header_parameter, None) else {
            return Ok(None);
        };

        let runtime = |message: String| -> Throwable {
            Arc::new(PhpException::new(PhpClass::RuntimeException, message))
        };
        let regex = Pcre::new(&self.regex).map_err(|e| runtime(format!("{e:?}")))?;
        let groups = regex
            .captures_from(header.as_bytes(), 0)
            .map_err(|e| runtime(format!("{e:?}")))?;
        Ok(groups
            .and_then(|groups| groups.get(1).copied().flatten())
            .map(|(start, end)| {
                String::from_utf8_lossy(&header.as_bytes()[start..end]).into_owned()
            }))
    }
}
