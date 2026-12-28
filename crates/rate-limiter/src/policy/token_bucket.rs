//! Port of Symfony\Component\RateLimiter\Policy\TokenBucket.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Policy/TokenBucket.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Value};

use crate::exception::Error;
use crate::limiter_interface::{LIMITER_STATE_INTERFACE, LimiterStateInterface};
use crate::php;
use crate::policy::rate::Rate;
use crate::policy::token_bucket_limiter::TokenBucketLimiter;
use crate::state_classes::{as_float, as_int, as_string, key, key_bytes, pack_n, unpack_n};

/// The state of a `TokenBucketLimiter`.
#[derive(Debug, Clone, PartialEq)]
pub struct TokenBucket {
    id: String,
    tokens: i64,
    burst_size: i64,
    rate: Rate,
    timer: f64,
}

impl TokenBucket {
    pub const CLASS: &'static str = "Symfony\\Component\\RateLimiter\\Policy\\TokenBucket";

    /// The largest burst size serialization stores (`pack('N')`).
    pub const MAX_BURST_SIZE: i64 = 2_147_483_647;

    /// `new TokenBucket($id, $initialTokens, $rate, $timer = null)`; the
    /// timer defaults to now.
    pub fn new(
        id: &str,
        initial_tokens: i64,
        rate: Rate,
        timer: Option<f64>,
    ) -> Result<Self, Error> {
        if initial_tokens < 1 {
            return Err(Error::InvalidArgument(format!(
                "Cannot set the limit of \"{}\" to 0, as that would never accept any hit.",
                TokenBucketLimiter::CLASS
            )));
        }

        let burst_size = initial_tokens.min(Self::MAX_BURST_SIZE);
        Ok(Self {
            id: id.to_owned(),
            tokens: burst_size,
            burst_size,
            rate,
            timer: timer.unwrap_or_else(php::microtime),
        })
    }

    pub fn set_timer(&mut self, microtime: f64) {
        self.timer = microtime;
    }

    pub fn get_timer(&self) -> f64 {
        self.timer
    }

    pub fn set_tokens(&mut self, tokens: i64) {
        self.tokens = tokens;
    }

    /// `getAvailableTokens($now)`: refills the bucket up to now (moving its
    /// timer by whole refill intervals) and gives the tokens in it.
    pub fn get_available_tokens(&mut self, now: f64) -> Result<i64, Error> {
        let elapsed = (now - self.timer).max(0.0);
        let new_tokens = self.rate.calculate_new_tokens_during_interval(elapsed)?;

        if new_tokens > 0 {
            self.timer += php::float(self.rate.calculate_refill_interval(elapsed)?);
        }

        Ok(self.burst_size.min(self.tokens.saturating_add(new_tokens)))
    }

    pub fn configure(&mut self, burst_size: i64, rate: Rate) {
        // TokenBucketLimiter enforces a lower burst size. A larger burst size keeps the bucket in storage long enough for limiters that still use that size.
        self.burst_size = self.burst_size.max(burst_size.min(Self::MAX_BURST_SIZE));
        self.rate = rate;
    }

    /// `__unserialize($data)`.
    pub fn unserialize(data: &PhpArray) -> Option<Self> {
        // BC layer for old objects serialized via __sleep
        if data.len() == 5 {
            let values: Vec<&Value> = data.values().collect();
            if matches!(values[4], Value::Object(_)) {
                return None;
            }
            return Some(Self {
                id: as_string(values[0])?,
                tokens: as_int(values[1])?,
                timer: as_float(values[2])?,
                burst_size: as_int(values[3])?,
                rate: Rate::from_string(&as_string(values[4])?).ok()?,
            });
        }

        let mut entries = data.iter();
        let (pack, tokens) = entries.next()?;
        let (rate, timer) = entries.next()?;
        let pack = key_bytes(pack);

        Some(Self {
            tokens: as_int(tokens)?,
            timer: as_float(timer)?,
            rate: Rate::from_string(&String::from_utf8_lossy(&key_bytes(rate))).ok()?,
            burst_size: unpack_n(&pack, 0)?,
            id: String::from_utf8_lossy(pack.get(4..).unwrap_or_default()).into_owned(),
        })
    }
}

impl LimiterStateInterface for TokenBucket {
    fn get_id(&self) -> String {
        self.id.clone()
    }

    /// The bucket must persist long enough to cover both a natural refill
    /// back to the burst size and any outstanding reservation debt — the
    /// latter is tracked by a negative token count. Evicting early would
    /// lose the debt and let a fresh bucket hand out already-reserved
    /// tokens.
    fn get_expiration_time(&self) -> Option<i64> {
        self.rate
            .calculate_time_for_tokens(self.burst_size.max(self.burst_size - self.tokens))
            .ok()
    }
}

/// `__serialize()`: the properties `serialize()` writes.
impl PhpObject for TokenBucket {
    fn deep_clone(&self, _cloner: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        Ok(Arc::new(self.clone()))
    }

    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut pack = pack_n(self.burst_size).to_vec();
        pack.extend_from_slice(self.id.as_bytes());
        let mut data = PhpArray::new();
        data.insert(key(&pack), Value::Int(self.tokens));
        data.insert(
            key(self.rate.to_string().as_bytes()),
            Value::Float(self.timer),
        );
        data
    }

    fn instance_of(&self, class: &str) -> bool {
        class == LIMITER_STATE_INTERFACE
    }
}
