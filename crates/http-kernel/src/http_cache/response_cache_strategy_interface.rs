//! Port of Symfony\Component\HttpKernel\HttpCache\ResponseCacheStrategyInterface.php:
//! computes the cache headers of a main response from the responses
//! embedded in it (ESI or SSI fragments).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel HttpCache/ResponseCacheStrategyInterface.php

use symfony_http_foundation::response::Response;

use crate::exception::Throwable;

/// `ResponseCacheStrategyInterface`.
pub trait ResponseCacheStrategyInterface: Send {
    /// `add($response)`: adds an embedded response.
    fn add(&mut self, response: &Response) -> Result<(), Throwable>;

    /// `update($response)`: updates the main response's cache headers.
    fn update(&mut self, response: &mut Response) -> Result<(), Throwable>;
}
