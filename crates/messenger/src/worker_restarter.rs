//! Port of Symfony\Component\Messenger\WorkerRestarter.php: signals the
//! running workers to stop after their current message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger WorkerRestarter.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, clock};

use crate::event_listener::{RestartSignalPool, StopWorkerOnRestartSignalListener};
use crate::exception::{ExceptionClass, MessengerException, Result};

/// `WorkerRestarter` (final).
#[derive(Clone)]
pub struct WorkerRestarter {
    restart_signal_cache_pool: Arc<dyn RestartSignalPool>,
}

impl fmt::Debug for WorkerRestarter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkerRestarter").finish_non_exhaustive()
    }
}

impl WorkerRestarter {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\WorkerRestarter";

    /// `new WorkerRestarter($restartSignalCachePool)`.
    pub fn new(restart_signal_cache_pool: Arc<dyn RestartSignalPool>) -> Self {
        Self {
            restart_signal_cache_pool,
        }
    }

    /// `$restarter(...$transportNames)`: the transports whose workers to
    /// stop, or none to stop all workers.
    ///
    /// # Errors
    ///
    /// What the cache pool throws; a `RuntimeException` when the signal
    /// cannot be stored.
    pub fn invoke(&self, transport_names: &[String]) -> Result<()> {
        let mut keys: Vec<String> = transport_names
            .iter()
            .map(|name| StopWorkerOnRestartSignalListener::transport_key(name))
            .collect();
        if keys.is_empty() {
            keys.push(
                StopWorkerOnRestartSignalListener::RESTART_REQUESTED_TIMESTAMP_KEY.to_owned(),
            );
        }

        let now = clock::microtime();
        let mut all_saved = true;
        for key in &keys {
            all_saved &= self
                .restart_signal_cache_pool
                .set_and_save(key, Value::Float(now))?;
        }

        if !all_saved {
            return Err(MessengerException::new(
                ExceptionClass::Runtime,
                "Failed to send the signal to stop the running workers.",
            )
            .into());
        }
        Ok(())
    }
}
