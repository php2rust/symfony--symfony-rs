//! Port of Symfony\Component\HttpClient\DecoratorTrait.php: what a client
//! that decorates another one sends on to it.
//!
//! A decorator implements [`DecoratorTrait`] (its `$client`, and a copy
//! with another one) and calls the provided methods from its
//! `HttpClientInterface` methods, as a PHP class that `use`s the trait
//! gets them (or calls them under an alias, as `ThrottlingHttpClient`
//! calls `traitReset()`). The constructor's `$client ??
//! HttpClient::create()` is the decorator's own: Rust decorators take the
//! client they decorate.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-client DecoratorTrait.php

use php2rs_compatibility_tools::value::PhpArray;

use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::exception::Result;

/// `DecoratorTrait`.
pub trait DecoratorTrait {
    /// The decorated client's type.
    type Client: HttpClientInterface;

    /// `$this->client`.
    fn client(&self) -> &Self::Client;

    /// `clone $this` with `$clone->client = $client`.
    #[must_use]
    fn with_client(&self, client: Self::Client) -> Self
    where
        Self: Sized;

    /// `request($method, $url, $options)`: the decorated client's.
    ///
    /// # Errors
    ///
    /// What the decorated client raises.
    fn decorated_request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        self.client().request(method, url, options)
    }

    /// `stream($responses, $timeout)`: the decorated client's.
    fn decorated_stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.client().stream(responses, timeout)
    }

    /// `withOptions($options)`: a copy over the decorated client's
    /// `withOptions()`.
    ///
    /// # Errors
    ///
    /// What the decorated client's `withOptions()` raises.
    fn decorated_with_options(&self, options: PhpArray) -> Result<Self>
    where
        Self: Sized,
    {
        Ok(self.with_client(self.client().with_options(options)?))
    }

    /// `reset()`: the decorated client's (nothing when it does not
    /// implement `ResetInterface`).
    fn decorated_reset(&self) {
        self.client().reset();
    }

    /// `reset(true)`: the decorated client's.
    fn decorated_shutdown(&self) {
        self.client().shutdown();
    }
}
