//! Port of Symfony\Component\Security\Http\Oidc\OidcDiscovery.php:
//! the discovery document of an `OpenID` Connect provider, fetched once,
//! checked and cached.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Oidc/OidcDiscovery.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::{Key, PhpArray, Value};
use symfony_http_client::contracts::{HttpClientInterface, Response};
use symfony_security_core::Error;

use super::{authentication, is_client_error, logic, xxh128};
use crate::access_token::cas::cas2_handler::client_error;
use crate::access_token::oidc::oidc_token_handler::{
    DiscoveryCache, from_cache_error, to_cache_error,
};

/// `OidcDiscovery::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\Oidc\\OidcDiscovery";

/// Discovery documents are small. This limits untrusted data retained by the
/// cache.
const MAX_CONFIGURATION_SIZE: usize = 1024 * 1024;

const WELL_KNOWN: &str = ".well-known/openid-configuration";

/// The optional arguments of `new OidcDiscovery()`.
#[derive(Debug, Clone)]
pub struct OidcDiscoveryOptions {
    /// `$openIdConfigurationUrl`: the URL of the discovery document,
    /// absolute, or relative to the issuer (to the base URI of the client
    /// without an issuer).
    pub open_id_configuration_url: String,
    /// `$issuer`: the issuer that the document has to announce; `None` when
    /// it is not checked.
    pub issuer: Option<String>,
    /// `$cacheTtl`: the lifetime of the cached document, in seconds; `None`
    /// leaves it to the pool.
    pub cache_ttl: Option<i64>,
    /// `$cacheKey`: the key of the cached document; `None` derives it from
    /// the URL.
    pub cache_key: Option<String>,
    /// `$checkedEndpoints`: the endpoints that the document has to announce,
    /// over `https` when it was itself served over `https`; a document that
    /// does not is never cached.
    pub checked_endpoints: Vec<String>,
    /// `$checkedMtlsAliases`: the endpoints whose `mtls_endpoint_aliases`
    /// (RFC 8705, Section 5) are held to the same rule, when announced.
    pub checked_mtls_aliases: Vec<String>,
}

impl Default for OidcDiscoveryOptions {
    fn default() -> Self {
        Self {
            open_id_configuration_url: WELL_KNOWN.to_owned(),
            issuer: None,
            cache_ttl: Some(3600),
            cache_key: None,
            checked_endpoints: Vec::new(),
            checked_mtls_aliases: Vec::new(),
        }
    }
}

#[derive(Default)]
struct State {
    /// The response of a request that `prefetch()` sent.
    response: Option<Response>,
    /// The decoded document, kept for the lifetime of the instance.
    configuration: Option<PhpArray>,
}

/// `final class OidcDiscovery implements ResetInterface`.
pub struct OidcDiscovery {
    http_client: Arc<dyn HttpClientInterface>,
    cache: Arc<dyn DiscoveryCache>,
    options: OidcDiscoveryOptions,
    state: Mutex<State>,
}

impl OidcDiscovery {
    /// `new OidcDiscovery($httpClient, $cache, ...)`.
    pub fn new(
        http_client: Arc<dyn HttpClientInterface>,
        cache: Arc<dyn DiscoveryCache>,
        mut options: OidcDiscoveryOptions,
    ) -> Self {
        options.issuer = options
            .issuer
            .map(|issuer| issuer.trim_end_matches('/').to_owned());
        if options.open_id_configuration_url.is_empty() {
            WELL_KNOWN.clone_into(&mut options.open_id_configuration_url);
        }

        // OIDC Discovery 1.0, Section 4.1: the well-known path is appended
        // to the issuer
        let lower = options.open_id_configuration_url.to_ascii_lowercase();
        if let Some(issuer) = &options.issuer
            && !lower.starts_with("http://")
            && !lower.starts_with("https://")
        {
            options.open_id_configuration_url = format!(
                "{issuer}/{}",
                options.open_id_configuration_url.trim_start_matches('/')
            );
        }

        Self {
            http_client,
            cache,
            options,
            state: Mutex::new(State::default()),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getConfiguration()`: the discovery document.
    ///
    /// # Errors
    ///
    /// An `AuthenticationException` when the document cannot be fetched or
    /// read, is not served over a secure transport, or announces another
    /// issuer than the expected one.
    pub fn get_configuration(&self) -> Result<PhpArray, Error> {
        // Checked outside the cache callback so it also applies to warm
        // entries, and here rather than only in the configuration of the
        // firewall because a "provider_uri" coming from an environment
        // variable is unknown until runtime.
        if let Some(issuer) = &self.options.issuer
            && !Self::is_secure_url(issuer)
        {
            return Err(authentication(format!(
                "The OIDC issuer \"{issuer}\" must use HTTPS: the authorization code, the PKCE verifier and the tokens it is exchanged for are only confidential over TLS."
            )));
        }
        self.check_discovery_url()?;

        // the decoded document is kept for the lifetime of the instance, so
        // repeated endpoint reads within one authentication do not read the
        // cache again nor decode again, and a zero cache TTL costs a single
        // HTTP request per authentication instead of one per read
        if let Some(configuration) = &self.state().configuration {
            return Ok(configuration.clone());
        }

        let value = self
            .cache
            .get(self.get_cache_key().as_bytes(), &mut |item, save| {
                if let Some(ttl) = self.options.cache_ttl {
                    item.expires_after(ttl);
                }
                self.fetch_configuration(save).map_err(to_cache_error)
            })
            .map_err(|e| from_cache_error(&e))?;

        // a request sent by prefetch() is dropped when another process warmed
        // the entry in between, instead of being consumed the next time the
        // document is read
        self.state().response = None;

        let payload = match &value {
            Value::Array(value) => match value.get(&Key::from("payload")) {
                Some(Value::String(payload)) => payload.as_bytes().to_vec(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        let configuration = self.decode(&payload)?;
        self.check_issuer(&configuration)?;
        self.state().configuration = Some(configuration.clone());

        Ok(configuration)
    }

    /// The value of the cache entry: the raw payload next to the URL that
    /// served it, rather than the decoded document, so that the whole
    /// document survives the round trip unchanged.
    fn fetch_configuration(&self, save: &mut bool) -> Result<Value, Error> {
        // the request may have been sent by prefetch() already, and is
        // consumed once
        let sent = self.state().response.take();
        let response = match sent {
            Some(response) => response,
            None => self.request()?,
        };

        // decoding here rejects a malformed document before it reaches the
        // cache, where it would otherwise fail on every read until the entry
        // expires
        let payload = self.get_configuration_payload(&response)?;
        let configuration = self.decode(&payload)?;
        self.check_issuer(&configuration)?;

        // checked before the document is stored, so that a document sending
        // its clients to plain HTTP is never cached, and a cached
        // configuration does not tell which URL served it, so store only when
        // that URL is known
        let url = match response.get_info(Some("url")) {
            Value::String(url) => url.to_string_lossy().into_owned(),
            _ => String::new(),
        };
        for endpoint in &self.options.checked_endpoints {
            check_endpoint_scheme(
                configuration.get(&Key::from(endpoint.as_str())),
                endpoint,
                &url,
            )?;
        }

        // an alias is optional: without one, the endpoint checked above is
        // used
        if let Some(Value::Array(aliases)) = configuration.get(&Key::from("mtls_endpoint_aliases"))
        {
            for endpoint in &self.options.checked_mtls_aliases {
                if let Some(alias) = aliases.get(&Key::from(endpoint.as_str())) {
                    check_endpoint_scheme(
                        Some(alias),
                        &format!("mtls_endpoint_aliases.{endpoint}"),
                        &url,
                    )?;
                }
            }
        }

        *save = !url.is_empty();

        let mut value = PhpArray::new();
        value.insert("url", Value::from(url.as_str()));
        value.insert("payload", Value::string(payload));
        Ok(Value::Array(value))
    }

    /// `prefetch()`: sends the request of the document without waiting for
    /// its body, when the document is not cached, so that several providers
    /// are asked at the same time.
    ///
    /// # Errors
    ///
    /// As [`Self::get_configuration`].
    pub fn prefetch(&self) -> Result<(), Error> {
        {
            let state = self.state();
            if state.response.is_some() || state.configuration.is_some() {
                return Ok(());
            }
        }

        self.cache
            .get(self.get_cache_key().as_bytes(), &mut |_, save| {
                // the document is not cached: its request is sent and left
                // for get_configuration() to consume, so nothing is computed
                // nor stored here
                *save = false;
                let response = self.request().map_err(to_cache_error)?;
                self.state().response = Some(response);

                Ok(Value::from(""))
            })
            .map(|_| ())
            .map_err(|e| from_cache_error(&e))
    }

    /// `reset()`.
    pub fn reset(&self) {
        *self.state() = State::default();
    }

    /// `getSecureEndpoint($endpoint)`: the URL that the provider announces
    /// for an endpoint, over HTTPS or on a loopback host.
    ///
    /// # Errors
    ///
    /// An `AuthenticationException` when the endpoint is not announced or not
    /// secure, or as [`Self::get_configuration`].
    pub fn get_secure_endpoint(&self, endpoint: &str) -> Result<String, Error> {
        let configuration = self.get_configuration()?;
        let url = match configuration.get(&Key::from(endpoint)) {
            Some(Value::String(url)) if !url.is_empty() => url.to_string_lossy().into_owned(),
            _ => {
                return Err(authentication(format!(
                    "The OIDC provider does not announce any \"{endpoint}\"."
                )));
            }
        };

        if !Self::is_secure_url(&url) {
            return Err(authentication(format!(
                "The \"{endpoint}\" announced by the OIDC provider must use HTTPS (got \"{url}\"): the authorization code, the PKCE verifier and the tokens it is exchanged for are only confidential over TLS."
            )));
        }

        Ok(url)
    }

    /// `getIssuer()`: the issuer that the provider announces, checked
    /// against the expected one.
    ///
    /// # Errors
    ///
    /// `\LogicException` when no issuer is expected; an
    /// `AuthenticationException` when the provider announces none, or as
    /// [`Self::get_configuration`].
    pub fn get_issuer(&self) -> Result<String, Error> {
        if self.options.issuer.is_none() {
            return Err(logic(format!(
                "The issuer announced at \"{}\" cannot be trusted since no expected issuer was given to check it against: pass one to the constructor of \"{CLASS}\".",
                self.options.open_id_configuration_url
            )));
        }

        match self.get_configuration()?.get(&Key::from("issuer")) {
            Some(Value::String(issuer)) if !issuer.is_empty() => {
                Ok(issuer.to_string_lossy().into_owned())
            }
            _ => Err(authentication(
                "The OIDC provider does not announce any \"issuer\".",
            )),
        }
    }

    /// `OidcDiscovery::isSecureUrl($url)`: whether a URL uses HTTPS or a
    /// loopback host.
    pub fn is_secure_url(url: &str) -> bool {
        let parts = php_value::url::parse_url(url.as_bytes());
        let (scheme, host) = parts.map_or((None, None), |parts| (parts.scheme, parts.host));
        // a scheme is case-insensitive
        if scheme.is_some_and(|scheme| scheme.eq_ignore_ascii_case(b"https")) {
            return true;
        }

        // parse_url() keeps the square brackets around IPv6 hosts
        let host = String::from_utf8_lossy(&host.unwrap_or_default()).to_ascii_lowercase();
        let host = host.trim_matches(['[', ']']);

        // domain names that can be considered secure because DNS resolvers
        // should always return the IP loopback address: RFC 6761, Section 6.3
        matches!(host, "localhost" | "127.0.0.1" | "::1") || host.ends_with(".localhost")
    }

    /// `checkIssuer($configuration)`.
    fn check_issuer(&self, configuration: &PhpArray) -> Result<(), Error> {
        let issuer = match configuration.get(&Key::from("issuer")) {
            Some(Value::String(issuer)) => issuer.to_string_lossy().into_owned(),
            _ => String::new(),
        };
        match &self.options.issuer {
            Some(expected) if issuer.trim_end_matches('/') != expected => {
                Err(authentication(format!(
                    "The OIDC provider announced the issuer \"{issuer}\", which does not match the configured issuer \"{expected}\"."
                )))
            }
            _ => Ok(()),
        }
    }

    /// `checkDiscoveryUrl()`.
    fn check_discovery_url(&self) -> Result<(), Error> {
        let url = &self.options.open_id_configuration_url;
        if self.options.issuer.is_some() && !Self::is_secure_url(url) {
            return Err(authentication(format!(
                "The OIDC discovery URL \"{url}\" must use HTTPS, or a loopback host for local development."
            )));
        }

        Ok(())
    }

    /// `request()`.
    fn request(&self) -> Result<Response, Error> {
        self.check_discovery_url()?;

        // redirects are not followed: the endpoints announced by the document
        // are checked against the URL it was requested from, which a redirect
        // would change
        let mut options = PhpArray::new();
        options.insert("max_redirects", Value::Int(0));
        let response = self
            .http_client
            .request(
                "GET",
                self.options.open_id_configuration_url.as_bytes(),
                options,
            )
            .map_err(|e| self.cannot_fetch(client_error(&e)))?;
        // the exception of a 3xx, 4xx or 5xx status
        response
            .get_headers(true)
            .map_err(|e| self.cannot_fetch(client_error(&e)))?;

        Ok(response)
    }

    /// `getConfigurationPayload($response)`.
    fn get_configuration_payload(&self, response: &Response) -> Result<Vec<u8>, Error> {
        let mut payload = Vec::new();
        for streamed in self.http_client.stream(vec![Arc::clone(response)], None) {
            let content = streamed
                .and_then(|(_, chunk)| chunk.get_content())
                .map_err(|e| self.cannot_fetch(client_error(&e)))?;
            payload.extend_from_slice(content.as_bytes());
            if payload.len() > MAX_CONFIGURATION_SIZE {
                response.cancel();

                return Err(authentication(
                    "The OIDC discovery document exceeds the maximum size of 1 MiB.",
                ));
            }
        }

        Ok(payload)
    }

    /// `cannotFetch($e)`.
    fn cannot_fetch(&self, previous: Error) -> Error {
        debug_assert!(is_client_error(&previous) || previous.is_a("\\JsonException"));
        authentication(format!(
            "The OIDC discovery document could not be fetched from \"{}\": \"{}\"",
            self.options.open_id_configuration_url, previous.message
        ))
        .with_previous(previous)
    }

    /// `decode($payload)`.
    fn decode(&self, payload: &[u8]) -> Result<PhpArray, Error> {
        match php_value::json::decode_assoc(payload, 512, false) {
            Ok(Value::Array(configuration)) => Ok(configuration),
            // a valid JSON payload may still hold a scalar, which none of the
            // readers expect
            Ok(_) => Err(self.cannot_fetch(Error::php(
                "JsonException",
                "The document is not a JSON object.",
            ))),
            Err(e) => {
                let previous = Error::php("JsonException", e.to_string());
                Err(self.cannot_fetch(
                    Error::php(
                        "JsonException",
                        format!("Invalid JSON: \"{}\"", previous.message),
                    )
                    .with_previous(previous),
                ))
            }
        }
    }

    /// `getCacheKey()`.
    fn get_cache_key(&self) -> String {
        self.options.cache_key.clone().unwrap_or_else(|| {
            format!(
                "oidc_discovery.{}",
                xxh128(self.options.open_id_configuration_url.as_bytes())
            )
        })
    }
}

/// `checkEndpointScheme($endpoint, $key, $discoveryUrl)`: an endpoint has to
/// be announced, and must not downgrade the transport of the document.
fn check_endpoint_scheme(
    endpoint: Option<&Value>,
    key: &str,
    discovery_url: &str,
) -> Result<(), Error> {
    let Some(Value::String(endpoint)) =
        endpoint.filter(|e| !matches!(e, Value::String(s) if s.is_empty()))
    else {
        return Err(authentication(format!(
            "The \"{key}\" is missing from the OIDC discovery document."
        )));
    };

    let scheme = php_value::url::parse_url(endpoint.as_bytes())
        .and_then(|url| url.scheme)
        .filter(|scheme| !scheme.is_empty() && scheme != b"0");
    if let Some(scheme) = scheme
        && !scheme.eq_ignore_ascii_case(b"https")
        && discovery_url.starts_with("https://")
    {
        return Err(authentication(format!(
            "The \"{key}\" found in the OIDC discovery document must use the \"https\" scheme, \"{}\" given.",
            String::from_utf8_lossy(&scheme)
        )));
    }

    Ok(())
}
