//! Port of Symfony\Component\HttpKernel\RateLimiter\AppliedRateLimit.php
//! (internal): what a limiter answered for a `#[RateLimit]` attribute, in
//! the `_rate_limit` request attribute.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel RateLimiter/AppliedRateLimit.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_rate_limiter::RateLimit;
use symfony_rate_limiter::service_object::RateLimitObject;

/// `new AppliedRateLimit($rateLimit, $tokens, $exposeHeaders)`.
#[derive(Debug, Clone, PartialEq)]
pub struct AppliedRateLimit {
    pub rate_limit: RateLimit,
    pub tokens: i64,
    pub expose_headers: bool,
}

impl AppliedRateLimit {
    /// `AppliedRateLimit::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\RateLimiter\\AppliedRateLimit";

    /// `getRemainingCalls()`: the calls left, as opposed to the tokens.
    #[expect(clippy::cast_precision_loss, reason = "PHP divides to a float")]
    pub fn get_remaining_calls(&self) -> f64 {
        self.rate_limit.get_remaining_tokens() as f64 / self.tokens as f64
    }

    /// The limits of a `_rate_limit` request attribute, in order.
    pub(crate) fn list_of(value: &Value) -> Vec<Self> {
        let Value::Array(list) = value else {
            return Vec::new();
        };
        list.values()
            .filter_map(|v| v.as_object()?.downcast_ref::<Self>().cloned())
            .collect()
    }
}

impl PhpObject for AppliedRateLimit {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("rateLimit", RateLimitObject::value(self.rate_limit.clone()));
        properties.insert("tokens", Value::Int(self.tokens));
        properties.insert("exposeHeaders", Value::Bool(self.expose_headers));
        properties
    }
}
