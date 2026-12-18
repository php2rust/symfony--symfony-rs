//! `Symfony\Component\Tui\Loop\TickRuntimeInterface`: the runtime contract
//! used by the adaptive ticker driver.
//!
//! Upstream: symfony/tui Loop/TickRuntimeInterface.php

/// `TickRuntimeInterface`.
pub trait TickRuntimeInterface {
    /// `tick()`.
    fn tick(&mut self);

    /// `isRunning()`.
    fn is_running(&self) -> bool;
}
