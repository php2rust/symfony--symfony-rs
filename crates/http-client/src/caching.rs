//! Port of Symfony\Component\HttpClient\Caching\Freshness.php: how fresh a
//! response [`CachingHttpClient`](crate::caching_http_client) stored is.
//!
//! Upstream: symfony/http-client Caching/Freshness.php

/// `enum Freshness`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freshness {
    /// The cached response is fresh and can be used without revalidation.
    Fresh,
    /// The cached response is stale and must be revalidated before use.
    MustRevalidate,
    /// The cached response is stale and should not be used.
    Stale,
    /// The cached response is stale but may be used as a fallback in case
    /// of errors.
    StaleButUsable,
}
