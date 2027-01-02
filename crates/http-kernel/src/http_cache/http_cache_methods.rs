//! The methods of `HttpCache` that a subclass overrides in PHP.
//!
//! Upstream: none

use symfony_http_foundation::request_stack::RequestHandle;

use super::http_cache::HttpCache;
use crate::controller::ResponseHandle;
use crate::exception::Throwable;

/// The overridable methods of [`HttpCache`]: each one is the method of the
/// class itself when it is not written. Set with [`HttpCache::set_methods`].
pub trait HttpCacheMethods: Send + Sync {
    /// `handle($request, $type, $catch)`: also called for the parts that a
    /// surrogate includes.
    ///
    /// # Errors
    ///
    /// As [`HttpCache::handle_request`].
    fn handle(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        request_type: i64,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        cache.handle_request(request, request_type, catch)
    }

    /// `terminate($request, $response)`.
    ///
    /// # Errors
    ///
    /// As [`HttpCache::terminate_request`].
    fn terminate(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        cache.terminate_request(request, response)
    }

    /// `pass($request, $catch)`: forwards the Request to the backend
    /// without storing the Response in the cache.
    ///
    /// # Errors
    ///
    /// As [`HttpCache::parent_pass`].
    fn pass(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        cache.parent_pass(request, catch)
    }

    /// `invalidate($request, $catch)`: invalidates non-safe methods (like
    /// POST, PUT, and DELETE); RFC2616 13.10.
    ///
    /// # Errors
    ///
    /// As [`HttpCache::parent_invalidate`].
    fn invalidate(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        cache.parent_invalidate(request, catch)
    }

    /// `lookup($request, $catch)`: a fresh cache entry, a validated stale
    /// one, or a response fetched on a miss.
    ///
    /// # Errors
    ///
    /// As [`HttpCache::parent_lookup`].
    fn lookup(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        cache.parent_lookup(request, catch)
    }

    /// `validate($request, $entry, $catch)`: the original request is used
    /// as a template for a conditional GET request with the backend.
    ///
    /// # Errors
    ///
    /// As [`HttpCache::parent_validate`].
    fn validate(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        entry: &ResponseHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        cache.parent_validate(request, entry, catch)
    }

    /// `fetch($request, $catch)`: unconditionally fetches a fresh response
    /// from the backend and stores it in the cache if is cacheable.
    ///
    /// # Errors
    ///
    /// As [`HttpCache::parent_fetch`].
    fn fetch(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        cache.parent_fetch(request, catch)
    }

    /// `forward($request, $catch, $entry)`: all backend requests (cache
    /// passes, fetches, cache validations) run through this method.
    ///
    /// # Errors
    ///
    /// As [`HttpCache::parent_forward`].
    fn forward(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        catch: bool,
        entry: Option<&ResponseHandle>,
    ) -> Result<ResponseHandle, Throwable> {
        cache.parent_forward(request, catch, entry)
    }

    /// `store($request, $response)`: writes the Response to the cache.
    ///
    /// # Errors
    ///
    /// As [`HttpCache::parent_store`].
    fn store(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        cache.parent_store(request, response)
    }

    /// `isFreshEnough($request, $entry)`: whether the cache entry is
    /// "fresh enough" to satisfy the Request.
    ///
    /// # Errors
    ///
    /// As [`HttpCache::parent_is_fresh_enough`].
    fn is_fresh_enough(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        entry: &ResponseHandle,
    ) -> Result<bool, Throwable> {
        cache.parent_is_fresh_enough(request, entry)
    }

    /// `lock($request, $entry)`: locks a Request during the call to the
    /// backend; whether the cache entry can be returned even if it is
    /// stale.
    ///
    /// # Errors
    ///
    /// As [`HttpCache::parent_lock`].
    fn lock(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        entry: &ResponseHandle,
    ) -> Result<bool, Throwable> {
        cache.parent_lock(request, entry)
    }

    /// `processResponseBody($request, $response)`.
    ///
    /// # Errors
    ///
    /// As [`HttpCache::parent_process_response_body`].
    fn process_response_body(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        cache.parent_process_response_body(request, response)
    }
}
