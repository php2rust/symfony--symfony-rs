//! Port of `DispatchPcntlSignalListener`: while a worker runs, dispatches
//! the pending signals (`pcntl_signal_dispatch()`) at each loop, so that
//! a signal handler (`messenger:consume`'s `SIGTERM`) runs between two
//! messages. It needs symfony/console's `pcntl` emulation, which this
//! port's signal handling uses (feature `console`); with it the function
//! always exists, so the subscriber always listens.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger EventListener/DispatchPcntlSignalListener.php

use symfony_console::pcntl;

use super::subscriber;
use crate::event::WorkerRunningEvent;
use crate::exception::{Result, thrown};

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
    pub fn on_worker_running(&self, _event: &WorkerRunningEvent) -> Result<()> {
        pcntl::pcntl_signal_dispatch()
            .map(|_| ())
            .map_err(|e| thrown(e.class(), e.message()))
    }
}

subscriber!(DispatchPcntlSignalListener, DispatchPcntlSignalListener::CLASS, [
    WorkerRunningEvent => "onWorkerRunning" => on_worker_running, 100;
]);
