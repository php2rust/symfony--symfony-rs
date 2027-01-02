//! Port of Symfony\Component\HttpKernel\HttpCache: a reverse proxy cache
//! written in Rust (`Store`, `HttpCache`), the ESI and SSI surrogates, the
//! strategy that merges the cache headers of embedded responses, and the
//! handler of sub-requests the fragment renderers and the cache share.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel HttpCache/SubRequestHandler.php

pub mod abstract_surrogate;
pub mod esi;
#[expect(
    clippy::module_inception,
    reason = "upstream's HttpCache/HttpCache.php"
)]
pub mod http_cache;
pub mod http_cache_methods;
pub mod response_cache_strategy;
pub mod response_cache_strategy_interface;
pub mod ssi;
pub mod store;
pub mod store_interface;
pub mod sub_request_handler;
pub mod surrogate_interface;

pub use abstract_surrogate::AbstractSurrogate;
pub use esi::Esi;
pub use http_cache::{CacheWasLockedException, HttpCache, Options, TraceLevel};
pub use http_cache_methods::HttpCacheMethods;
pub use response_cache_strategy::ResponseCacheStrategy;
pub use response_cache_strategy_interface::ResponseCacheStrategyInterface;
pub use ssi::Ssi;
pub use store::Store;
pub use store_interface::{Lock, StoreInterface};
pub use surrogate_interface::{SurrogateCache, SurrogateInterface};
