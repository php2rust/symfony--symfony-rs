//! Port of Symfony\Component\HttpClient\Messenger\PingWebhookMessageHandler.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-client Messenger/PingWebhookMessageHandler.php

use crate::contracts::{HttpClientInterface, Response};
use crate::exception::Result;
use crate::messenger::PingWebhookMessage;

/// Sends a [`PingWebhookMessage`] and waits for the answer's headers.
#[derive(Debug)]
pub struct PingWebhookMessageHandler<C> {
    http_client: C,
}

impl<C: HttpClientInterface> PingWebhookMessageHandler<C> {
    /// `new PingWebhookMessageHandler($httpClient)`.
    pub const fn new(http_client: C) -> Self {
        Self { http_client }
    }

    /// `__invoke($message)`.
    ///
    /// # Errors
    ///
    /// The request's transport error, or with `throw` the exception of a
    /// 3xx/4xx/5xx answer.
    pub fn invoke(&self, message: &PingWebhookMessage) -> Result<Response> {
        let response = self.http_client.request(
            &message.method,
            message.url.as_bytes(),
            message.options.clone(),
        )?;
        response.get_headers(message.throw)?;

        Ok(response)
    }
}
