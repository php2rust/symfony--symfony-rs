//! Port of Symfony\Component\HttpKernel\DataCollector\DataCollectorInterface.php.
//!
//! Upstream: symfony/http-kernel DataCollector/DataCollectorInterface.php

use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

use crate::exception::Throwable;

/// `DataCollectorInterface` (a `ResetInterface`): collects data for a
/// request and its response.
pub trait DataCollectorInterface {
    /// `collect($request, $response, $exception)`.
    fn collect(&mut self, request: &Request, response: &Response, exception: Option<&Throwable>);

    /// `collect()` for a collector that changes the response it gets (PHP
    /// objects are handles: `RequestDataCollector` sets a cookie). By
    /// default the response is only read.
    fn collect_response(
        &mut self,
        request: &Request,
        response: &mut Response,
        exception: Option<&Throwable>,
    ) {
        self.collect(request, response, exception);
    }

    /// `collect()` for a request handle, as the profiler calls it. A
    /// collector that reads the request stack overrides it, as the
    /// collected request is locked during `collect_response`.
    fn collect_handle(
        &mut self,
        request: &RequestHandle,
        response: &mut Response,
        exception: Option<&Throwable>,
    ) {
        request.with(|r| self.collect_response(r, response, exception));
    }

    /// `collect()` as the profiler calls it, for a collector whose
    /// collection can throw (PHP lets the exception leave `collect()`):
    /// [`Self::collect_handle`] by default, which cannot.
    ///
    /// # Errors
    ///
    /// What the collector's collection throws.
    fn try_collect_handle(
        &mut self,
        request: &RequestHandle,
        response: &mut Response,
        exception: Option<&Throwable>,
    ) -> Result<(), Throwable> {
        self.collect_handle(request, response, exception);
        Ok(())
    }

    /// `getName()`: the collector's name.
    fn get_name(&self) -> String;

    /// `reset()`: back to the state of a new collector.
    fn reset(&mut self);
}
