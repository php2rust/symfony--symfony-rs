//! Port of Symfony\Component\HttpClient\ThrottlingHttpClient.php: limits
//! the number of requests within a certain period.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-client ThrottlingHttpClient.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_rate_limiter::{LimiterInterface, php};

use crate::callback;
use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::exception::{Exception, Result};

/// `ThrottlingHttpClient`: after each request, waits until the limiter has
/// a token for the next one.
pub struct ThrottlingHttpClient<C> {
    client: C,
    rate_limiter: Arc<dyn LimiterInterface>,
}

impl<C: HttpClientInterface> ThrottlingHttpClient<C> {
    /// `new ThrottlingHttpClient($client, $rateLimiter)`.
    pub fn new(client: C, rate_limiter: Arc<dyn LimiterInterface>) -> Self {
        Self {
            client,
            rate_limiter,
        }
    }
}

impl<C: HttpClientInterface> HttpClientInterface for ThrottlingHttpClient<C> {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        let response = self.client.request(method, url, options)?;

        let wait_duration = self
            .rate_limiter
            .reserve(1, None)
            .map_err(|e| Exception::other(e.class().to_owned(), e.message()))?
            .get_wait_duration();
        if 0.0 < wait_duration {
            let pause = response.get_info(Some("pause_handler"));
            if callback::is_callable(&pause) {
                callback::call(&pause, &[Value::Float(wait_duration)])?;
            } else {
                php::usleep(php::int(1e6 * wait_duration));
            }
        }

        Ok(response)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.client.stream(responses, timeout)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self> {
        Ok(Self {
            client: self.client.with_options(options)?,
            rate_limiter: Arc::clone(&self.rate_limiter),
        })
    }

    fn reset(&self) {
        self.client.reset();
        // `ResetInterface::reset()` has no error: a storage that fails to
        // delete the state leaves it.
        self.rate_limiter.reset().ok();
    }
}
