//! Port of Symfony\Component\HttpClient\HttpClient.php: the factory of
//! the best client for the runtime.
//!
//! PHP picks `AmpHttpClient` or `CurlHttpClient` when amphp/http-client or
//! the curl extension is there, else `NativeHttpClient`. Neither of the
//! first two is ported, so `create()` gives a `NativeHttpClient`, as PHP
//! without them does (PHP's silenced notice is not raised).
//!
//! Upstream: symfony/http-client HttpClient.php

use php2rs_compatibility_tools::value::PhpArray;

use crate::exception::Result;
use crate::native_http_client::NativeHttpClient;
use crate::scoping_http_client::ScopingHttpClient;

/// `HttpClient`.
#[derive(Debug, Clone, Copy)]
pub struct HttpClient;

impl HttpClient {
    /// `HttpClient::create($defaultOptions, $maxHostConnections,
    /// $maxPendingPushes)`; PHP's defaults are `[]`, 6 and 50.
    ///
    /// # Errors
    ///
    /// What the client's constructor throws for the default options.
    pub fn create(
        default_options: PhpArray,
        max_host_connections: i64,
        _max_pending_pushes: i64,
    ) -> Result<NativeHttpClient> {
        NativeHttpClient::new(default_options, max_host_connections)
    }

    /// `HttpClient::createForBaseUri($baseUri, $defaultOptions,
    /// $maxHostConnections, $maxPendingPushes)`: a client that adds the
    /// options only to requests for the base URI.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a base URI that does not parse.
    pub fn create_for_base_uri(
        base_uri: &str,
        default_options: PhpArray,
        max_host_connections: i64,
        max_pending_pushes: i64,
    ) -> Result<ScopingHttpClient<NativeHttpClient>> {
        let client = Self::create(PhpArray::new(), max_host_connections, max_pending_pushes)?;
        ScopingHttpClient::for_base_uri(client, base_uri, default_options, None)
    }
}
