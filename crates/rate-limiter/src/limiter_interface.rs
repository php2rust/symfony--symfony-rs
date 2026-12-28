//! Port of Symfony\Component\RateLimiter\LimiterInterface.php and
//! LimiterStateInterface.php.
//!
//! A limiter state is stored as PHP stores it (serialized, or as a value
//! in a PSR-6 pool), so it is a php-value object ([`PhpObject`]): its
//! properties are what its `__serialize()` returns.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter LimiterInterface.php LimiterStateInterface.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpObject;

use crate::exception::Error;
use crate::rate_limit::RateLimit;
use crate::reservation::Reservation;

/// `Symfony\Component\RateLimiter\LimiterStateInterface`.
pub const LIMITER_STATE_INTERFACE: &str = "Symfony\\Component\\RateLimiter\\LimiterStateInterface";

/// `LimiterInterface`. `instanceof` a concrete limiter is a downcast of
/// `&dyn Any`.
pub trait LimiterInterface: Any + Send + Sync {
    /// `reserve($tokens = 1, $maxTime = null)`: waits until the tokens are
    /// available or `max_time` seconds have passed. Throws
    /// `MaxWaitDurationExceededException` when the tokens are not free
    /// within `max_time`, `ReserveNotSupportedException` for a limiter
    /// that cannot reserve, and `\InvalidArgumentException` for more
    /// tokens than the limit.
    fn reserve(&self, tokens: i64, max_time: Option<f64>) -> Result<Reservation, Error>;

    /// `consume($tokens = 1)`: uses tokens if they are free now.
    fn consume(&self, tokens: i64) -> Result<RateLimit, Error>;

    /// `reset()`: forgets every hit.
    fn reset(&self) -> Result<(), Error>;
}

/// `LimiterStateInterface`: the state a limiter keeps in its storage.
pub trait LimiterStateInterface: PhpObject {
    fn get_id(&self) -> String;

    /// `getExpirationTime()`: the seconds the state must be kept, or
    /// `None` for no expiration.
    fn get_expiration_time(&self) -> Option<i64>;
}

/// A limiter state, shared as the PHP object is.
pub type State = Arc<dyn LimiterStateInterface>;

/// `$state instanceof T`: a copy of the state when it is of class `T`.
pub(crate) fn state_as<T: PhpObject + Clone>(state: &State) -> Option<T> {
    let object: &dyn PhpObject = &**state;
    object.downcast_ref::<T>().cloned()
}
