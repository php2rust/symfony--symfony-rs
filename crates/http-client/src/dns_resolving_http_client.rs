//! Port of Symfony\Component\HttpClient\DnsResolvingHttpClient.php: a
//! decorator that resolves host names with a given resolver, for the first
//! request and for each followed redirect.
//!
//! PHP's resolver is a callable that may also implement `ResetInterface`;
//! here it is a [`DnsResolver`], which closures implement.
//!
//! Upstream: symfony/http-client DnsResolvingHttpClient.php

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use crate::async_decorator_trait;
use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::exception::Result;
use crate::http_client_trait::HttpClientTrait;
use crate::internal::follow_redirects_trait::{OnRedirect, edit_extra, follow_redirects, prepare};

const CLASS: &str = "Symfony\\Component\\HttpClient\\DnsResolvingHttpClient";

/// `callable(string $host): ?string`: the IP address the host name should
/// resolve to, or `None` to let the transport resolve it.
pub trait DnsResolver: Send + Sync {
    /// `$resolver($host)`.
    fn resolve(&self, host: &[u8]) -> Option<Vec<u8>>;

    /// `reset()`, for a resolver that implements `ResetInterface`.
    fn reset(&self) {}

    /// `reset(true)`, for a resolver that implements `ShutdownInterface`.
    fn shutdown(&self) {
        self.reset();
    }
}

impl<F: Fn(&[u8]) -> Option<Vec<u8>> + Send + Sync> DnsResolver for F {
    fn resolve(&self, host: &[u8]) -> Option<Vec<u8>> {
        self(host)
    }
}

/// `DnsResolvingHttpClient`.
pub struct DnsResolvingHttpClient<C> {
    default_options: PhpArray,
    configured_options: PhpArray,
    no_auth_options: OnceLock<PhpArray>,
    client: Arc<C>,
    resolver: Arc<dyn DnsResolver>,
    trait_: HttpClientTrait,
}

impl<C: HttpClientInterface + 'static> DnsResolvingHttpClient<C> {
    /// `new DnsResolvingHttpClient($client, $resolver)`.
    pub fn new(client: C, resolver: impl DnsResolver + 'static) -> Self {
        Self {
            default_options: symfony_http_client_contracts::options_defaults(),
            configured_options: PhpArray::new(),
            no_auth_options: OnceLock::new(),
            client: Arc::new(client),
            resolver: Arc::new(resolver),
            trait_: HttpClientTrait::new(CLASS),
        }
    }
}

fn is_resolved(options: &PhpArray, host: &[u8]) -> bool {
    match options.get(&Key::from("resolve")) {
        Some(Value::Array(resolve)) => resolve
            .get(&Key::from(PhpString::from(host)))
            .is_some_and(|ip| !ip.is_null()),
        _ => false,
    }
}

/// `false !== filter_var(trim($host, '[]'), FILTER_VALIDATE_IP)`.
fn is_ip(host: &[u8]) -> bool {
    let start = host
        .iter()
        .position(|b| !b"[]".contains(b))
        .unwrap_or(host.len());
    let end = host
        .iter()
        .rposition(|b| !b"[]".contains(b))
        .map_or(start, |i| i + 1);
    php2rs_compatibility_tools::value::net::validate_ip(&host[start..end], true, true)
}

impl<C: HttpClientInterface + 'static> HttpClientInterface for DnsResolvingHttpClient<C> {
    fn class_name(&self) -> &str {
        CLASS
    }

    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        let mut prepared = prepare(
            &self.trait_,
            method,
            url,
            &options,
            &self.default_options,
            &self.configured_options,
            &[
                "headers",
                "normalized_headers",
                "body",
                "resolve",
                "max_redirects",
            ],
        )?;
        // Redirects must be followed here, so that the hosts they target are resolved
        edit_extra(&mut prepared.options, |extra| {
            extra.remove(&Key::from("pre_connect_max_redirects"));
        });

        let resolver = Arc::clone(&self.resolver);
        let resolve: OnRedirect =
            Arc::new(move |host: &[u8], _url: &[u8], options: &mut PhpArray| {
                if is_resolved(options, host) || is_ip(host) {
                    return Ok(());
                }

                if let Some(ip) = resolver.resolve(host) {
                    let mut resolve = match options.get(&Key::from("resolve")) {
                        Some(Value::Array(resolve)) => resolve.clone(),
                        _ => PhpArray::new(),
                    };
                    resolve.insert(PhpString::from(host), Value::String(ip.into()));
                    options.insert("resolve", Value::Array(resolve));
                }

                Ok(())
            });

        resolve(&prepared.host, &prepared.url, &mut prepared.options)?;

        Ok(follow_redirects(
            Arc::clone(&self.client),
            method,
            prepared,
            resolve,
            &self.no_auth_options,
        )?)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        async_decorator_trait::stream(responses, timeout, CLASS)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self> {
        Ok(Self {
            client: Arc::new(self.client.with_options(options.clone())?),
            configured_options: {
                let mut configured = options.clone();
                configured.union(&self.configured_options);
                configured
            },
            no_auth_options: OnceLock::new(),
            default_options: self
                .trait_
                .with_options(options, &self.default_options, false)?,
            resolver: Arc::clone(&self.resolver),
            trait_: self.trait_.clone(),
        })
    }

    fn reset(&self) {
        self.resolver.reset();

        self.client.reset();
    }

    fn shutdown(&self) {
        self.resolver.shutdown();

        self.client.shutdown();
    }
}
