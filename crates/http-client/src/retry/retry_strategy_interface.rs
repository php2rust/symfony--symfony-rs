//! Port of Symfony\Component\HttpClient\Retry\RetryStrategyInterface.php.
//!
//! The exception given to a strategy is a `TransportExceptionInterface`;
//! [`RetryStrategyInterface::class`] stands for `$strategy::class` in
//! `RetryableHttpClient`'s messages.
//!
//! Upstream: symfony/http-client Retry/RetryStrategyInterface.php

use crate::exception::{Exception, Result};
use crate::response::AsyncContext;

/// `RetryStrategyInterface`.
pub trait RetryStrategyInterface: Send + Sync {
    /// `shouldRetry($context, $responseContent, $exception)`: whether the
    /// request should be retried; `None` asks for the body to decide.
    /// `response_content` is `None` when the body did not arrive yet.
    ///
    /// # Errors
    ///
    /// What the strategy throws.
    fn should_retry(
        &self,
        context: &AsyncContext,
        response_content: Option<&[u8]>,
        exception: Option<&Exception>,
    ) -> Result<Option<bool>>;

    /// `getDelay($context, $responseContent, $exception)`: the time to
    /// wait, in milliseconds.
    ///
    /// # Errors
    ///
    /// What the strategy throws.
    fn get_delay(
        &self,
        context: &AsyncContext,
        response_content: Option<&[u8]>,
        exception: Option<&Exception>,
    ) -> Result<i64>;

    /// `$strategy::class`.
    fn class(&self) -> &str;
}
