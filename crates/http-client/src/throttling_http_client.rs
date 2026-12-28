//! Port of Symfony\Component\HttpClient\ThrottlingHttpClient.php: limits
//! the number of requests within a certain period.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-client ThrottlingHttpClient.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_rate_limiter::{LimiterInterface, php};

use crate::callback;
use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::decorator_trait::DecoratorTrait;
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

impl<C: HttpClientInterface> DecoratorTrait for ThrottlingHttpClient<C> {
    type Client = C;

    fn client(&self) -> &C {
        &self.client
    }

    fn with_client(&self, client: C) -> Self {
        Self {
            client,
            rate_limiter: Arc::clone(&self.rate_limiter),
        }
    }
}

impl<C: HttpClientInterface> HttpClientInterface for ThrottlingHttpClient<C> {
    fn class_name(&self) -> &'static str {
        "Symfony\\Component\\HttpClient\\ThrottlingHttpClient"
    }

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
        self.decorated_stream(responses, timeout)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self> {
        self.decorated_with_options(options)
    }

    fn reset(&self) {
        // `traitReset()`.
        self.decorated_reset();
        // `ResetInterface::reset()` has no error: a storage that fails to
        // delete the state leaves it.
        self.rate_limiter.reset().ok();
    }

    fn shutdown(&self) {
        self.decorated_shutdown();
        self.rate_limiter.reset().ok();
    }
}
