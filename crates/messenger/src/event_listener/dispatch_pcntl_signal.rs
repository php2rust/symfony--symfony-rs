//! Port of `DispatchPcntlSignalListener`: while a worker runs, dispatches
//! the pending signals (`pcntl_signal_dispatch()`) at each loop, so that
//! a signal handler (`messenger:consume`'s `SIGTERM`) runs between two
//! messages. The function is symfony/console's `pcntl` emulation, which
//! this port's signal handling uses (feature `console`); without that
//! feature the listener does nothing, as PHP's without the extension.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger EventListener/DispatchPcntlSignalListener.php

use super::subscriber;
use crate::event::WorkerRunningEvent;
use crate::exception::Result;

/// `DispatchPcntlSignalListener`.
#[derive(Debug, Default)]
pub struct DispatchPcntlSignalListener;

impl DispatchPcntlSignalListener {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\EventListener\\DispatchPcntlSignalListener";

    /// `new DispatchPcntlSignalListener()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// `onWorkerRunning()`.
    ///
    /// # Errors
    ///
    /// What a signal handler throws.
    #[expect(
        clippy::unused_self,
        reason = "the subscriber! macro calls listener methods on the instance, as PHP does"
    )]
    #[cfg_attr(
        not(feature = "console"),
        expect(clippy::unnecessary_wraps, reason = "a signal handler can throw")
    )]
    pub fn on_worker_running(&self, _event: &WorkerRunningEvent) -> Result<()> {
        #[cfg(feature = "console")]
        symfony_console::pcntl::pcntl_signal_dispatch()
            .map_err(|e| crate::exception::thrown(e.class(), e.message()))?;
        Ok(())
    }
}

subscriber!(DispatchPcntlSignalListener, DispatchPcntlSignalListener::CLASS, [
    WorkerRunningEvent => "onWorkerRunning" => on_worker_running, 100;
]);
