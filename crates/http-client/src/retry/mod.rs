//! The retry strategies of `RetryableHttpClient`.
//!
//! Upstream: none

pub mod generic_retry_strategy;
pub mod retry_strategy_interface;

pub use generic_retry_strategy::GenericRetryStrategy;
pub use retry_strategy_interface::RetryStrategyInterface;
