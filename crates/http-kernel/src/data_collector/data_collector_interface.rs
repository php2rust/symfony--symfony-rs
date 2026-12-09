//! Port of Symfony\Component\HttpKernel\DataCollector\DataCollectorInterface.php.
//!
//! Upstream: symfony/http-kernel DataCollector/DataCollectorInterface.php

use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;

use crate::exception::Throwable;

/// `DataCollectorInterface` (a `ResetInterface`): collects data for a
/// request and its response.
pub trait DataCollectorInterface {
    /// `collect($request, $response, $exception)`.
    fn collect(&mut self, request: &Request, response: &Response, exception: Option<&Throwable>);

    /// `getName()`: the collector's name.
    fn get_name(&self) -> String;

    /// `reset()`: back to the state of a new collector.
    fn reset(&mut self);
}
