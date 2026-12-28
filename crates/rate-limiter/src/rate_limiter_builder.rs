//! Port of Symfony\Component\RateLimiter\RateLimiterBuilder.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter RateLimiterBuilder.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::compound_rate_limiter_factory::CompoundRateLimiterFactory;
use crate::exception::Error;
use crate::lock::LimiterLockFactory;
use crate::rate_limiter_factory::RateLimiterFactory;
use crate::rate_limiter_factory_interface::RateLimiterFactoryInterface;
use crate::storage::storage_interface::StorageInterface;

/// PHP's `\DateInterval|string $interval`. A text must be a number followed
/// by "second", "minute", "hour", "day", "week" or "month" (or their plural
/// equivalent).
#[derive(Debug, Clone)]
pub struct Interval(Value);

impl From<&str> for Interval {
    fn from(interval: &str) -> Self {
        Self(interval.into())
    }
}

impl From<DateInterval> for Interval {
    fn from(interval: DateInterval) -> Self {
        Self(Value::new_object(interval))
    }
}

/// PHP's `\DateTimeInterface|string $anchorAt`. Timezone-less texts are
/// parsed as UTC.
#[derive(Debug, Clone)]
pub struct AnchorAt(Value);

impl From<&str> for AnchorAt {
    fn from(anchor_at: &str) -> Self {
        Self(anchor_at.into())
    }
}

impl From<DateTimeImmutable> for AnchorAt {
    fn from(anchor_at: DateTimeImmutable) -> Self {
        Self(Value::new_object(anchor_at))
    }
}

/// Creates rate limiter factories on the fly, for limits that are not
/// configured up front.
#[derive(Clone)]
pub struct RateLimiterBuilder {
    storage: Arc<dyn StorageInterface>,
    lock_factory: Option<Arc<dyn LimiterLockFactory>>,
}

impl std::fmt::Debug for RateLimiterBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RateLimiterBuilder").finish_non_exhaustive()
    }
}

impl RateLimiterBuilder {
    pub const CLASS: &'static str = "Symfony\\Component\\RateLimiter\\RateLimiterBuilder";

    pub fn new(
        storage: Arc<dyn StorageInterface>,
        lock_factory: Option<Arc<dyn LimiterLockFactory>>,
    ) -> Self {
        Self {
            storage,
            lock_factory,
        }
    }

    /// `slidingWindow($id, $limit, $interval)`: at most `limit` hits for the
    /// interval.
    pub fn sliding_window(
        &self,
        id: &str,
        limit: i64,
        interval: impl Into<Interval>,
    ) -> Result<RateLimiterFactory, Error> {
        self.factory([
            ("id", id.into()),
            ("policy", "sliding_window".into()),
            ("limit", limit.into()),
            ("interval", interval.into().0),
        ])
    }

    /// `fixedWindow($id, $limit, $interval, $anchorAt)`: at most `limit`
    /// hits for the interval. With an anchor, the window is aligned to a
    /// calendar starting at this time instead of the first hit; this
    /// requires an interval of at least one month.
    pub fn fixed_window(
        &self,
        id: &str,
        limit: i64,
        interval: impl Into<Interval>,
        anchor_at: Option<AnchorAt>,
    ) -> Result<RateLimiterFactory, Error> {
        self.factory([
            ("id", id.into()),
            ("policy", "fixed_window".into()),
            ("limit", limit.into()),
            ("interval", interval.into().0),
            (
                "anchor_at",
                anchor_at.map_or(Value::Null, |anchor| anchor.0),
            ),
        ])
    }

    /// `tokenBucket($id, $limit, $interval, $amount = 1)`: at most `limit`
    /// hits in a burst; `amount` tokens are added back per interval.
    pub fn token_bucket(
        &self,
        id: &str,
        limit: i64,
        interval: impl Into<Interval>,
        amount: i64,
    ) -> Result<RateLimiterFactory, Error> {
        let rate: PhpArray = [("interval", interval.into().0), ("amount", amount.into())]
            .into_iter()
            .collect();
        self.factory([
            ("id", id.into()),
            ("policy", "token_bucket".into()),
            ("limit", limit.into()),
            ("rate", rate.into()),
        ])
    }

    /// `compound(...$factories)`.
    #[expect(clippy::unused_self, reason = "a method of the builder, as in PHP")]
    pub fn compound(
        &self,
        factories: Vec<Arc<dyn RateLimiterFactoryInterface>>,
    ) -> CompoundRateLimiterFactory {
        CompoundRateLimiterFactory::new(factories)
    }

    /// `noop()`: a factory of limiters that accept every hit.
    pub fn noop(&self) -> Result<RateLimiterFactory, Error> {
        self.factory([("id", "noop".into()), ("policy", "no_limit".into())])
    }

    fn factory<const N: usize>(
        &self,
        config: [(&str, Value); N],
    ) -> Result<RateLimiterFactory, Error> {
        let config: PhpArray = config.into_iter().collect();
        Ok(RateLimiterFactory::new(&config, Arc::clone(&self.storage))?
            .with_lock_factory(self.lock_factory.clone()))
    }
}
