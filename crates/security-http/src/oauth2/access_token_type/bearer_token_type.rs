//! Port of Symfony\Component\Security\Http\OAuth2\AccessTokenType\BearerTokenType.php:
//! the bearer token of RFC 6750, which is used by whoever holds it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http OAuth2/AccessTokenType/BearerTokenType.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_client::contracts::Response;
use symfony_security_core::Error;

use super::AccessTokenTypeInterface;
use crate::oidc::authentication;

const TOKEN_TYPE: &str = "Bearer";

/// `final class BearerTokenType implements AccessTokenTypeInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct BearerTokenType;

impl AccessTokenTypeInterface for BearerTokenType {
    fn get_token_type(&self) -> &'static str {
        TOKEN_TYPE
    }

    /// Refuses a token of another type, and accepts a response that names
    /// none.
    fn check_token_response(&self, token_response: &PhpArray) -> Result<(), Error> {
        let shown = match token_response.get(&Key::from("token_type")) {
            None | Some(Value::Null) => return Ok(()),
            Some(Value::String(token_type)) => {
                if token_type.is_empty()
                    || token_type
                        .as_bytes()
                        .eq_ignore_ascii_case(TOKEN_TYPE.as_bytes())
                {
                    return Ok(());
                }
                token_type.to_string_lossy().into_owned()
            }
            Some(token_type) => token_type.debug_type(),
        };

        Err(authentication(format!(
            "The OIDC provider issued an access token of the \"{shown}\" type, which this client cannot use: it presents bearer tokens (RFC 6749, Section 7.1)."
        )))
    }

    fn prepare_token_request(&self, _url: &str, options: PhpArray) -> Result<PhpArray, Error> {
        Ok(options)
    }

    fn present_token(
        &self,
        access_token: &str,
        _method: &str,
        _url: &str,
        mut options: PhpArray,
    ) -> Result<PhpArray, Error> {
        options.insert("auth_bearer", Value::from(access_token));

        Ok(options)
    }

    fn on_response(&self, _response: &Response, _url: &str) -> Result<bool, Error> {
        Ok(false)
    }
}
