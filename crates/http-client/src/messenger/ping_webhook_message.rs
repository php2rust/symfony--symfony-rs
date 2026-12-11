//! Port of Symfony\Component\HttpClient\Messenger\PingWebhookMessage.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-client Messenger/PingWebhookMessage.php

use std::fmt;

use php_value::PhpArray;

/// A request to send to a webhook: `method`, `url` and `options` as for
/// `HttpClientInterface::request()`; with `throw`, a 3xx/4xx/5xx answer is
/// an exception.
#[derive(Debug, Clone, PartialEq)]
pub struct PingWebhookMessage {
    pub method: String,
    pub url: String,
    pub options: PhpArray,
    pub throw: bool,
}

impl PingWebhookMessage {
    /// `new PingWebhookMessage($method, $url)`: no options, `throw` true.
    pub fn new(method: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            method: method.into(),
            url: url.into(),
            options: PhpArray::new(),
            throw: true,
        }
    }

    /// The `$options` argument.
    #[must_use]
    pub fn with_options(mut self, options: PhpArray) -> Self {
        self.options = options;
        self
    }

    /// The `$throw` argument.
    #[must_use]
    pub const fn with_throw(mut self, throw: bool) -> Self {
        self.throw = throw;
        self
    }
}

/// `__toString()`: `[METHOD] url`.
impl fmt::Display for PingWebhookMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.method, self.url)
    }
}
