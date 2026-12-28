//! Port of Symfony\Component\Security\Http\OAuth2\AccessTokenType\DpopTokenType.php:
//! an access token bound to a key that the client holds (RFC 9449).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http OAuth2/AccessTokenType/DpopTokenType.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_client::contracts::Response;
use symfony_security_core::Error;

use super::AccessTokenTypeInterface;
use crate::access_token::cas::cas2_handler::client_error;
use crate::oauth2::dpop::DpopProofFactory;
use crate::oauth2::set_in;
use crate::oidc::authentication;

const TOKEN_TYPE: &str = "DPoP";

/// The header that a server names a nonce in (Section 8).
const NONCE_HEADER: &str = "dpop-nonce";

/// The error of a server that wants the next proof to carry a nonce of its
/// own (Section 8).
const NONCE_ERROR: &str = "use_dpop_nonce";

/// `final class DpopTokenType implements AccessTokenTypeInterface`.
#[derive(Debug)]
pub struct DpopTokenType {
    proof_factory: Arc<DpopProofFactory>,
    /// The nonce that each server last named, by the origin that named it
    /// (Section 9: a nonce is only accepted by the server that issued it).
    nonces: Mutex<HashMap<String, String>>,
}

impl DpopTokenType {
    /// `new DpopTokenType($proofFactory)`.
    pub fn new(proof_factory: Arc<DpopProofFactory>) -> Self {
        Self {
            proof_factory,
            nonces: Mutex::new(HashMap::new()),
        }
    }

    fn nonces(&self) -> MutexGuard<'_, HashMap<String, String>> {
        self.nonces.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn proof(&self, method: &str, url: &str, access_token: Option<&str>) -> Result<Value, Error> {
        let nonce = self.nonces().get(&origin(url)).cloned();
        self.proof_factory
            .create_proof(method, url, access_token, nonce.as_deref())
            .map(Value::from)
    }
}

impl AccessTokenTypeInterface for DpopTokenType {
    fn get_token_type(&self) -> &'static str {
        TOKEN_TYPE
    }

    /// Refuses a response that did not bind the token (Section 5).
    fn check_token_response(&self, token_response: &PhpArray) -> Result<(), Error> {
        let shown = match token_response.get(&Key::from("token_type")) {
            Some(Value::String(token_type)) => {
                if token_type
                    .as_bytes()
                    .eq_ignore_ascii_case(TOKEN_TYPE.as_bytes())
                {
                    return Ok(());
                }
                token_type.to_string_lossy().into_owned()
            }
            token_type => token_type.unwrap_or(&Value::Null).debug_type(),
        };

        Err(authentication(format!(
            "The OIDC provider answered the token request with a \"token_type\" of \"{shown}\", so it did not bind the access token to the key of this client (RFC 9449, Section 5). Register the client for DPoP at the provider, or stop configuring a DPoP key for this firewall."
        )))
    }

    fn prepare_token_request(&self, url: &str, mut options: PhpArray) -> Result<PhpArray, Error> {
        set_in(
            &mut options,
            "headers",
            "DPoP",
            self.proof("POST", url, None)?,
        );

        Ok(options)
    }

    fn present_token(
        &self,
        access_token: &str,
        method: &str,
        url: &str,
        mut options: PhpArray,
    ) -> Result<PhpArray, Error> {
        set_in(
            &mut options,
            "headers",
            "Authorization",
            Value::from(format!("{TOKEN_TYPE} {access_token}")),
        );
        set_in(
            &mut options,
            "headers",
            "DPoP",
            self.proof(method, url, Some(access_token))?,
        );

        Ok(options)
    }

    /// Records the nonce that the server named. The request is only repeated
    /// once the server has named a nonce that this client had not already
    /// used for it.
    fn on_response(&self, response: &Response, url: &str) -> Result<bool, Error> {
        let origin = origin(url);
        let headers = response.get_headers(false).map_err(|e| client_error(&e))?;
        let nonce = header(&headers, NONCE_HEADER)
            .into_iter()
            .next()
            .filter(|nonce| !nonce.is_empty());

        let (previous, current) = {
            let mut nonces = self.nonces();
            let previous = nonces.get(&origin).cloned();
            if let Some(nonce) = nonce {
                nonces.insert(origin.clone(), nonce);
            }
            (previous, nonces.get(&origin).cloned())
        };

        Ok(wants_nonce(response)? && current.is_some() && current != previous)
    }
}

/// `$headers[$name] ?? []`, its strings.
fn header(headers: &PhpArray, name: &str) -> Vec<String> {
    match headers.get(&Key::from(name)) {
        Some(Value::Array(values)) => values
            .values()
            .filter_map(|value| match value {
                Value::String(value) => Some(value.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `origin($url)`: the scheme, host and port of a URL, which is what
/// identifies the server that issued a nonce.
fn origin(url: &str) -> String {
    let Some(parts) = php2rs_compatibility_tools::value::url::parse_url(url.as_bytes()) else {
        return url.to_owned();
    };
    let part = |part: Option<&[u8]>| String::from_utf8_lossy(part.unwrap_or_default()).into_owned();

    format!(
        "{}://{}{}",
        part(parts.scheme.as_deref()),
        part(parts.host.as_deref()),
        parts
            .port
            .map_or_else(String::new, |port| format!(":{port}"))
    )
}

/// `wantsNonce($response)`.
fn wants_nonce(response: &Response) -> Result<bool, Error> {
    let Ok(status_code) = response.get_status_code() else {
        return Ok(false);
    };
    if status_code != 400 && status_code != 401 {
        return Ok(false);
    }

    // the token endpoint says it in the error of a JSON body, a resource such
    // as the UserInfo endpoint in the "error" parameter of its challenge
    let pattern = Pcre::new(
        format!(r#"/(?:^|[\s,])error\s*=\s*(?:"{NONCE_ERROR}"|{NONCE_ERROR})\s*(?:,|$)/"#)
            .as_bytes(),
    )
    .map_err(|e| Error::php("RuntimeException", format!("{e:?}")))?;
    let headers = response.get_headers(false).map_err(|e| client_error(&e))?;
    if header(&headers, "www-authenticate")
        .iter()
        .any(|challenge| matches!(pattern.captures_from(challenge.as_bytes(), 0), Ok(Some(_))))
    {
        return Ok(true);
    }

    // an error page rather than the JSON that the endpoint owes says nothing
    // about a nonce, and is reported by the caller that reads the response
    Ok(response.to_array(false).is_ok_and(|body| {
        matches!(
            body.get(&Key::from("error")),
            Some(Value::String(error)) if error.as_bytes() == NONCE_ERROR.as_bytes()
        )
    }))
}
