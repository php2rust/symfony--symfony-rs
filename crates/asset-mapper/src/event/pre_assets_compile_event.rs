//! Port of Symfony\Component\AssetMapper\Event\PreAssetsCompileEvent.php:
//! dispatched by `asset-map:compile` before the assets are compiled.
//!
//! A dispatched event must own its data, so the output listeners write to
//! is a buffer with the command output's verbosity and decoration; the
//! command writes what they wrote to its own output after the dispatch,
//! before anything else.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Event/PreAssetsCompileEvent.php

use symfony_console::output::output::{BufferedOutput, OutputInterface};
use symfony_event_dispatcher_contracts::{Event, EventObject};

/// `class PreAssetsCompileEvent extends Event`.
#[derive(Debug)]
pub struct PreAssetsCompileEvent {
    event: Event,
    output: BufferedOutput,
}

impl PreAssetsCompileEvent {
    /// `Symfony\Component\AssetMapper\Event\PreAssetsCompileEvent`.
    pub const CLASS: &'static str = "Symfony\\Component\\AssetMapper\\Event\\PreAssetsCompileEvent";

    /// `new PreAssetsCompileEvent($output)`: a buffer like `output`.
    pub fn new(output: &dyn OutputInterface) -> Self {
        Self {
            event: Event::new(),
            output: BufferedOutput::new(Some(output.get_verbosity()), output.is_decorated(), None),
        }
    }

    /// `getOutput()`.
    pub fn get_output(&mut self) -> &mut dyn OutputInterface {
        &mut self.output
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.event.stop_propagation();
    }

    /// What the listeners wrote, emptied.
    pub(crate) fn fetch(&mut self) -> String {
        self.output.fetch()
    }
}

impl EventObject for PreAssetsCompileEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.event.is_propagation_stopped()
    }
}
