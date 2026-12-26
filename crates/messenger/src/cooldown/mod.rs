//! Port of Symfony\Component\Messenger\Cooldown: when a worker stops
//! consuming a transport for a while after failures.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Cooldown/CooldownStatus.php Cooldown/CooldownStrategyInterface.php

mod multiplier_cooldown_strategy;

pub use multiplier_cooldown_strategy::MultiplierCooldownStrategy;
use symfony_clock::php::DateTimeImmutable;

use crate::Envelope;
use crate::exception::{Result, Throwable};

/// `CooldownStatus` (final): whether a transport is cooling down, and
/// until when if that is known.
#[derive(Debug, Clone)]
pub struct CooldownStatus {
    cooling_down: bool,
    end: Option<DateTimeImmutable>,
}

impl CooldownStatus {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Cooldown\\CooldownStatus";

    /// `CooldownStatus::inactive()`.
    pub const fn inactive() -> Self {
        Self {
            cooling_down: false,
            end: None,
        }
    }

    /// `CooldownStatus::until($end)`.
    pub const fn until(end: DateTimeImmutable) -> Self {
        Self {
            cooling_down: true,
            end: Some(end),
        }
    }

    /// `CooldownStatus::indefinite()`: until a time that is not known.
    pub const fn indefinite() -> Self {
        Self {
            cooling_down: true,
            end: None,
        }
    }

    /// `isCoolingDown()`.
    pub const fn is_cooling_down(&self) -> bool {
        self.cooling_down
    }

    /// `getEnd()`: `None` when the transport is not cooling down or the
    /// end is not known.
    pub const fn get_end(&self) -> Option<&DateTimeImmutable> {
        self.end.as_ref()
    }
}

/// `CooldownStrategyInterface`: decides when a worker stops consuming a
/// transport for a while, after messages received from it failed or
/// fetching from it failed.
pub trait CooldownStrategyInterface: Send + Sync {
    /// `checkStatus($transportName)`: the worker calls it once, right
    /// before each fetch from the transport, and skips the transport while
    /// it is cooling down.
    ///
    /// # Errors
    ///
    /// What the strategy throws.
    fn check_status(&self, transport_name: &str) -> Result<CooldownStatus>;

    /// `recordSuccess($transportName, $envelope)`.
    ///
    /// # Errors
    ///
    /// What the strategy throws.
    fn record_success(&self, transport_name: &str, envelope: &Envelope) -> Result<()>;

    /// `recordFailure($transportName, $envelope, $throwable)`: no
    /// envelope when fetching messages from the transport failed.
    ///
    /// # Errors
    ///
    /// What the strategy throws.
    fn record_failure(
        &self,
        transport_name: &str,
        envelope: Option<&Envelope>,
        throwable: &Throwable,
    ) -> Result<()>;
}
