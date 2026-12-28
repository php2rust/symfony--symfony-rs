//! Port of Symfony\Component\Security\Http\Authenticator\Oidc\OidcClient.php:
//! the HTTP client of an `OpenID` Connect provider.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Oidc/OidcClient.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_client::contracts::{HttpClientInterface, Response};
use symfony_security_core::Error;

use super::OidcClientInterface;
use crate::access_token::cas::cas2_handler::client_error;
use crate::exception::oidc_invalid_grant;
use crate::oauth2::access_token_type::{AccessTokenTypeInterface, BearerTokenType, DpopTokenType};
use crate::oauth2::client_authentication::ClientAuthenticationInterface;
use crate::oauth2::dpop::DpopProofFactory;
use crate::oidc::{OidcDiscovery, authentication, is_client_error};

const TOKEN_ENDPOINT: &str = "token_endpoint";

/// The endpoints whose requests carry a `DPoP` proof: those that a token or
/// a code is bound at (RFC 9449, Sections 5 and 10.1).
const PROOF_ENDPOINTS: [&str; 2] = [TOKEN_ENDPOINT, "pushed_authorization_request_endpoint"];

/// `final class OidcClient implements OidcClientInterface`.
pub struct OidcClient {
    http_client: Arc<dyn HttpClientInterface>,
    discovery: Arc<OidcDiscovery>,
    client_id: String,
    client_authentication: Arc<dyn ClientAuthenticationInterface>,
    certificate_options: PhpArray,
    access_token_type: Box<dyn AccessTokenTypeInterface>,
}

/// `new AuthenticationException(sprintf($message, $e->getMessage()),
/// previous: $e)` of an HTTP client exception; any other error as it is.
fn request_failed(endpoint: &str, e: Error) -> Error {
    if !is_client_error(&e) {
        return e;
    }
    authentication(format!(
        "The OIDC {endpoint} endpoint request failed: \"{}\"",
        e.message
    ))
    .with_previous(e)
}

/// `$first + $second`.
fn union(first: &PhpArray, second: &PhpArray) -> PhpArray {
    let mut merged = first.clone();
    merged.union(second);
    merged
}

impl OidcClient {
    /// `new OidcClient($httpClient, $discovery, $clientId,
    /// $clientAuthentication, $certificateOptions, $dpopProofFactory)`: the
    /// certificate options are the client certificate of RFC 8705 (empty for
    /// none), and the proof factory asks for `DPoP`-bound access tokens.
    pub fn new(
        http_client: Arc<dyn HttpClientInterface>,
        discovery: Arc<OidcDiscovery>,
        client_id: impl Into<String>,
        client_authentication: Arc<dyn ClientAuthenticationInterface>,
        certificate_options: PhpArray,
        dpop_proof_factory: Option<Arc<DpopProofFactory>>,
    ) -> Self {
        Self {
            http_client,
            discovery,
            client_id: client_id.into(),
            client_authentication,
            certificate_options,
            access_token_type: match dpop_proof_factory {
                Some(factory) => Box::new(DpopTokenType::new(factory)),
                None => Box::new(BearerTokenType),
            },
        }
    }

    /// `endpoint($endpoint)`: the URL of an endpoint, its
    /// `mtls_endpoint_aliases` (RFC 8705, Section 5) when the client
    /// presents a certificate.
    fn endpoint(&self, endpoint: &str) -> Result<String, Error> {
        let configuration = if self.certificate_options.is_empty() {
            None
        } else {
            Some(self.discovery.get_configuration()?)
        };
        let alias = configuration.as_ref().and_then(|configuration| {
            match configuration.get(&Key::from("mtls_endpoint_aliases")) {
                Some(Value::Array(aliases)) => aliases.get(&Key::from(endpoint)),
                _ => None,
            }
        });
        let Some(alias) = alias else {
            return self.discovery.get_secure_endpoint(endpoint);
        };

        // checked again here, as the document may have been cached by a
        // discovery checking no alias
        match alias {
            Value::String(alias) if OidcDiscovery::is_secure_url(&alias.to_string_lossy()) => {
                Ok(alias.to_string_lossy().into_owned())
            }
            _ => Err(authentication(format!(
                "The \"mtls_endpoint_aliases.{endpoint}\" announced by the OIDC provider must be an HTTPS URL."
            ))),
        }
    }

    /// `send($url, $send)`.
    fn send(
        &self,
        url: &str,
        send: &dyn Fn() -> Result<Response, Error>,
    ) -> Result<Response, Error> {
        let mut response = send()?;

        // at most one repeat: a server that named what the next request must
        // carry answers the request carrying it, and a second refusal is a
        // refusal and not an instruction
        if self.access_token_type.on_response(&response, url)? {
            response = send()?;
            self.access_token_type.on_response(&response, url)?;
        }

        Ok(response)
    }
}

fn to_array(response: &Response, throw: bool) -> Result<PhpArray, Error> {
    response.to_array(throw).map_err(|e| client_error(&e))
}

impl OidcClientInterface for OidcClient {
    fn get_client_authentication_method(&self) -> String {
        self.client_authentication.get_method().to_owned()
    }

    fn request(
        &self,
        endpoint: &str,
        body: &PhpArray,
        options: PhpArray,
    ) -> Result<Response, Error> {
        let url = self.endpoint(endpoint)?;
        // the client authentication is told the token endpoint whatever is
        // requested: an assertion names the audience its registration says,
        // not the endpoint being called
        let token_endpoint = if endpoint == TOKEN_ENDPOINT {
            url.clone()
        } else {
            self.endpoint(TOKEN_ENDPOINT)?
        };

        self.send(&url, &|| {
            let mut client = PhpArray::new();
            client.insert("client_id", Value::from(self.client_id.as_str()));
            let mut options = options.clone();
            options.insert("body", Value::Array(union(&client, body)));
            let mut options = self.client_authentication.authenticate(
                &self.client_id,
                &token_endpoint,
                options,
            )?;
            options.insert("max_redirects", Value::Int(0));
            if PROOF_ENDPOINTS.contains(&endpoint) {
                options = self
                    .access_token_type
                    .prepare_token_request(&url, options)?;
            }

            self.http_client
                .request(
                    "POST",
                    url.as_bytes(),
                    union(&self.certificate_options, &options),
                )
                .map_err(|e| client_error(&e))
        })
    }

    fn exchange_code(
        &self,
        code: &str,
        redirect_uri: &str,
        code_verifier: Option<&str>,
    ) -> Result<PhpArray, Error> {
        let mut body = PhpArray::new();
        body.insert("grant_type", Value::from("authorization_code"));
        body.insert("code", Value::from(code));
        body.insert("redirect_uri", Value::from(redirect_uri));
        if let Some(code_verifier) = code_verifier {
            body.insert("code_verifier", Value::from(code_verifier));
        }

        let token_response = self
            .request(TOKEN_ENDPOINT, &body, PhpArray::new())
            .and_then(|response| to_array(&response, true))
            .map_err(|e| request_failed("token", e))?;
        self.access_token_type
            .check_token_response(&token_response)?;

        Ok(token_response)
    }

    fn refresh_token(&self, refresh_token: &str, scopes: &[&str]) -> Result<PhpArray, Error> {
        let mut body = PhpArray::new();
        body.insert("grant_type", Value::from("refresh_token"));
        body.insert("refresh_token", Value::from(refresh_token));
        if !scopes.is_empty() {
            body.insert("scope", Value::from(scopes.join(" ").as_str()));
        }

        let token_response = self
            .request(TOKEN_ENDPOINT, &body, PhpArray::new())
            .and_then(|response| {
                // RFC 6749, Section 5.2: "invalid_grant" is the one error
                // saying the refresh token itself is gone, where every other
                // failure only means the request may be tried again; the
                // status code is checked first so that a provider error page
                // is never parsed as a token response
                let status_code = response.get_status_code().map_err(|e| client_error(&e))?;
                if (400..500).contains(&status_code)
                    && matches!(
                        to_array(&response, false)?.get(&Key::from("error")),
                        Some(Value::String(error)) if error.as_bytes() == b"invalid_grant"
                    )
                {
                    return Err(oidc_invalid_grant(
                        "The OIDC provider rejected the refresh token: it expired, it was revoked, or it was issued to another client.",
                        None,
                    ));
                }

                to_array(&response, true)
            })
            .map_err(|e| request_failed("token", e))?;
        self.access_token_type
            .check_token_response(&token_response)?;

        Ok(token_response)
    }

    fn fetch_user_info(&self, access_token: &str) -> Result<PhpArray, Error> {
        let user_info_endpoint = self.endpoint("userinfo_endpoint")?;

        self.send(&user_info_endpoint, &|| {
            let mut options = PhpArray::new();
            options.insert("max_redirects", Value::Int(0));
            let options = self.access_token_type.present_token(
                access_token,
                "GET",
                &user_info_endpoint,
                options,
            )?;

            self.http_client
                .request(
                    "GET",
                    user_info_endpoint.as_bytes(),
                    union(&self.certificate_options, &options),
                )
                .map_err(|e| client_error(&e))
        })
        .and_then(|response| to_array(&response, true))
        .map_err(|e| request_failed("userinfo", e))
    }
}
