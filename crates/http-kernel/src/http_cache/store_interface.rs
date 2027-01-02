//! Port of Symfony\Component\HttpKernel\HttpCache\StoreInterface.php: what
//! the HTTP cache keeps its entries in (request and response headers, and
//! response bodies), and the locks it takes while a backend works.
//!
//! A store is shared by the caches that use it, so its methods take
//! `&self`; requests and responses are handles, as PHP passes objects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel HttpCache/StoreInterface.php

use php2rs_compatibility_tools::value::PhpString;
use symfony_http_foundation::request_stack::RequestHandle;

use crate::controller::ResponseHandle;
use crate::exception::Throwable;

/// What `lock()` returns (`bool|string`): `true`, `false`, or the path of
/// the lock another process holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lock {
    /// `true`: the lock is acquired (or was already held by this store).
    Acquired,
    /// The path of the current lock.
    Held(PhpString),
    /// `false`: not acquired, without a path (a store other than `Store`
    /// may answer so).
    Refused,
}

/// `StoreInterface`.
pub trait StoreInterface: Send + Sync {
    /// `lookup($request)`: a cached response for the request, or `None`.
    fn lookup(&self, request: &RequestHandle) -> Result<Option<ResponseHandle>, Throwable>;

    /// `write($request, $response)`: stores the response and returns the
    /// key under which it was stored.
    fn write(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<PhpString, Throwable>;

    /// `invalidate($request)`: invalidates all cache entries that match
    /// the request.
    fn invalidate(&self, request: &RequestHandle) -> Result<(), Throwable>;

    /// `lock($request)`: locks the cache for the request, without
    /// blocking.
    fn lock(&self, request: &RequestHandle) -> Result<Lock, Throwable>;

    /// `unlock($request)`: whether the lock was released.
    fn unlock(&self, request: &RequestHandle) -> Result<bool, Throwable>;

    /// `isLocked($request)`: whether a lock exists for the request.
    fn is_locked(&self, request: &RequestHandle) -> Result<bool, Throwable>;

    /// `purge($url)`: whether a URL was purged from the cache.
    fn purge(&self, url: &[u8]) -> Result<bool, Throwable>;

    /// `$store instanceof Store`: whether the body of a `QUERY` request is
    /// part of the cache key, which the interface does not ask for.
    fn is_keyed_by_body(&self) -> bool {
        false
    }

    /// `cleanup()`: releases the locks.
    fn cleanup(&self) -> Result<(), Throwable>;
}
