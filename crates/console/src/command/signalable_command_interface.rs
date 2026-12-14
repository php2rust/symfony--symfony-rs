//! Port of Symfony\Component\Console\Command\SignalableCommandInterface.php:
//! a command that reacts to signals.
//!
//! The application calls these methods from a signal handler, while the
//! command runs (and its `Command` is busy): an implementation keeps
//! what it changes behind shared, interior-mutable state, as PHP's
//! object properties are shared.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Command/SignalableCommandInterface.php

use crate::exception::Result;

/// `SignalableCommandInterface::class`.
pub const SIGNALABLE_COMMAND_INTERFACE: &str =
    "Symfony\\Component\\Console\\Command\\SignalableCommandInterface";

/// `SignalableCommandInterface`.
pub trait SignalableCommandInterface: Send + Sync {
    /// `getSubscribedSignals()`: the list of signals to subscribe.
    ///
    /// # Errors
    ///
    /// What the method throws.
    fn get_subscribed_signals(&self) -> Result<Vec<i64>>;

    /// `handleSignal($signal, $previousExitCode)`: called when the
    /// application is signaled. `None` is PHP's `false`, for the exit
    /// code as for the result: the exit code to return, or `None` to
    /// continue the normal execution.
    ///
    /// # Errors
    ///
    /// What the method throws.
    fn handle_signal(&self, signal: i64, previous_exit_code: Option<i64>) -> Result<Option<i64>>;
}
