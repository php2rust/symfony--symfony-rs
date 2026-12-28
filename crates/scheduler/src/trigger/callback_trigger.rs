//! Port of Symfony\Component\Scheduler\Trigger\CallbackTrigger.php: the
//! next run date comes from a callback.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Trigger/CallbackTrigger.php

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

use php2rs_compatibility_tools::date::DateTimeImmutable;

use super::trigger_interface::TriggerInterface;
use crate::exception::Result;

/// The callback: `fn($run): ?\DateTimeImmutable`.
pub type NextRunDate =
    dyn Fn(&DateTimeImmutable) -> Result<Option<DateTimeImmutable>> + Send + Sync;

/// `spl_object_id()` of the closures this port makes: a counter.
static OBJECT_IDS: AtomicU64 = AtomicU64::new(1);

/// `CallbackTrigger`.
pub struct CallbackTrigger {
    callback: Box<NextRunDate>,
    description: String,
}

impl fmt::Debug for CallbackTrigger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CallbackTrigger")
            .field("description", &self.description)
            .finish_non_exhaustive()
    }
}

impl CallbackTrigger {
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Trigger\\CallbackTrigger";

    /// `new CallbackTrigger($callback, $description)`; without a
    /// description, the closure's object id.
    pub fn new(
        callback: impl Fn(&DateTimeImmutable) -> Result<Option<DateTimeImmutable>>
        + Send
        + Sync
        + 'static,
        description: Option<&str>,
    ) -> Self {
        Self {
            callback: Box::new(callback),
            description: description.map_or_else(
                || OBJECT_IDS.fetch_add(1, Ordering::Relaxed).to_string(),
                str::to_owned,
            ),
        }
    }
}

impl TriggerInterface for CallbackTrigger {
    fn to_php_string(&self) -> String {
        self.description.clone()
    }

    fn class(&self) -> &str {
        Self::CLASS
    }

    fn get_next_run_date(&self, run: &DateTimeImmutable) -> Result<Option<DateTimeImmutable>> {
        (self.callback)(run)
    }
}
