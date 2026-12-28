//! Port of Symfony\Component\HttpKernel\HttpCache\SurrogateInterface.php:
//! a surrogate language (ESI, SSI) the cache understands: its capability
//! headers, its include tags, and how it turns a response with tags into
//! one the cache can evaluate.
//!
//! `handle()` takes the cache through [`SurrogateCache`], the two methods
//! of `HttpCache` it calls, which tests replace.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel HttpCache/SurrogateInterface.php

use php2rs_compatibility_tools::value::PhpString;
use symfony_http_foundation::request_stack::RequestHandle;

use super::response_cache_strategy_interface::ResponseCacheStrategyInterface;
use crate::controller::ResponseHandle;
use crate::exception::Throwable;

/// What a surrogate's `handle()` calls on the `HttpCache`.
pub trait SurrogateCache: Send + Sync {
    /// `getRequest()`: the main request.
    fn get_request(&self) -> RequestHandle;

    /// `handle($request, $type, $catch)`.
    fn handle(
        &self,
        request: &RequestHandle,
        request_type: i64,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable>;
}

/// `SurrogateInterface`.
pub trait SurrogateInterface: Send + Sync {
    /// `getName()`: the surrogate's name, in lower case.
    fn get_name(&self) -> &'static str;

    /// `createCacheStrategy()`.
    fn create_cache_strategy(&self) -> Box<dyn ResponseCacheStrategyInterface>;

    /// `hasSurrogateCapability($request)`.
    fn has_surrogate_capability(&self, request: &RequestHandle) -> bool;

    /// `addSurrogateCapability($request)`.
    fn add_surrogate_capability(&self, request: &RequestHandle) -> Result<(), Throwable>;

    /// `addSurrogateControl($response)`.
    fn add_surrogate_control(&self, response: &ResponseHandle) -> Result<(), Throwable>;

    /// `needsParsing($response)`.
    fn needs_parsing(&self, response: &ResponseHandle) -> Result<bool, Throwable>;

    /// `renderIncludeTag($uri, $alt, $ignoreErrors, $comment)`.
    fn render_include_tag(
        &self,
        uri: &[u8],
        alt: Option<&[u8]>,
        ignore_errors: bool,
        comment: &[u8],
    ) -> PhpString;

    /// `process($request, $response)`: the same response, changed.
    fn process(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<ResponseHandle, Throwable>;

    /// `handle($cache, $uri, $alt, $ignoreErrors)`: the content of the
    /// included URI.
    fn handle(
        &self,
        cache: &dyn SurrogateCache,
        uri: &[u8],
        alt: &[u8],
        ignore_errors: bool,
    ) -> Result<PhpString, Throwable>;
}
