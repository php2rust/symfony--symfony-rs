//! Port of Symfony\Component\HttpKernel\Log\DebugLoggerConfigurator.php:
//! pushes a debug processor onto Monolog loggers, and finds the debug
//! logger of a logger.
//!
//! PHP's `getDebugLogger()` finds the processor by `instanceof
//! DebugLoggerInterface`. A Monolog processor here is an
//! `Arc<dyn ProcessorInterface>`, which cannot be asked for another trait,
//! so a processor that is also a debug logger is made shared with
//! [`debug_processor`]: it remembers the processor, and
//! [`DebugLoggerConfigurator::get_debug_logger`] finds it among a
//! logger's processors by identity.
//!
//! PHP's default for `$enable` reads `PHP_SAPI`. A Rust build has no
//! SAPI, so the default takes it as an argument
//! ([`DebugLoggerConfigurator::with_sapi`]); [`DebugLoggerConfigurator::new`]
//! is the CLI's, as `LoggerPass::new()` is.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Log/DebugLoggerConfigurator.php

use std::sync::{Arc, Mutex, PoisonError, Weak};

use monolog::processor::ProcessorInterface;
use monolog::{Logger, SharedProcessor};

use super::DebugLoggerInterface;

/// `DebugLoggerConfigurator::class`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\Log\\DebugLoggerConfigurator";

/// The processors [`debug_processor`] made shared: the address of each
/// one's data, and the processor as a debug logger.
type Known = Vec<(usize, Weak<dyn DebugLoggerInterface>)>;

static DEBUG_PROCESSORS: Mutex<Known> = Mutex::new(Vec::new());

/// The address of an `Arc`'s data, the same for each of its trait objects.
fn address<T: ?Sized>(value: &Arc<T>) -> usize {
    Arc::as_ptr(value).cast::<()>() as usize
}

/// `processor` as a Monolog processor that [`DebugLoggerConfigurator::get_debug_logger`]
/// knows to be a `DebugLoggerInterface`.
pub fn debug_processor<P>(processor: Arc<P>) -> SharedProcessor
where
    P: ProcessorInterface + DebugLoggerInterface + 'static,
{
    let as_debug_logger: Arc<dyn DebugLoggerInterface> = Arc::clone(&processor) as _;
    let mut known = DEBUG_PROCESSORS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    known.retain(|(_, logger)| logger.strong_count() > 0);
    let key = address(&processor);
    if !known.iter().any(|(address, _)| *address == key) {
        known.push((key, Arc::downgrade(&as_debug_logger)));
    }
    processor
}

/// `Symfony\Component\HttpKernel\Log\DebugLoggerConfigurator`.
#[derive(Clone, Default)]
pub struct DebugLoggerConfigurator {
    processor: Option<SharedProcessor>,
}

impl std::fmt::Debug for DebugLoggerConfigurator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DebugLoggerConfigurator")
            .field("enabled", &self.processor.is_some())
            .finish()
    }
}

impl DebugLoggerConfigurator {
    /// `new DebugLoggerConfigurator($processor, $enable)` under the CLI's
    /// `PHP_SAPI`: without `enable`, the processor is not used.
    pub fn new(processor: SharedProcessor, enable: Option<bool>) -> Self {
        Self::with_sapi(processor, enable, "cli")
    }

    /// `new DebugLoggerConfigurator($processor, $enable)` under the given
    /// `PHP_SAPI`: without `enable`, the processor is used outside the
    /// `cli`, `phpdbg` and `embed` SAPIs.
    pub fn with_sapi(processor: SharedProcessor, enable: Option<bool>, sapi: &str) -> Self {
        let enable = enable.unwrap_or(!matches!(sapi, "cli" | "phpdbg" | "embed"));
        Self {
            processor: enable.then_some(processor),
        }
    }

    /// `pushDebugLogger($logger)`: the processor, when enabled, runs
    /// first on the logger's records.
    pub fn push_debug_logger(&self, logger: &Logger) {
        if let Some(processor) = &self.processor {
            logger.push_processor(Arc::clone(processor));
        }
    }

    /// `DebugLoggerConfigurator::getDebugLogger($logger)` of a Monolog
    /// logger: its first processor made by [`debug_processor`]. (A logger
    /// that is itself a `DebugLoggerInterface` is its own debug logger.)
    pub fn get_debug_logger(logger: &Logger) -> Option<Arc<dyn DebugLoggerInterface>> {
        let known = DEBUG_PROCESSORS
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        logger.get_processors().iter().find_map(|processor| {
            let key = address(processor);
            known
                .iter()
                .find(|(address, _)| *address == key)
                .and_then(|(_, logger)| logger.upgrade())
        })
    }
}
