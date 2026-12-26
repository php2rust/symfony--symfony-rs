//! `Symfony\Component\Translation\DataCollector`: the profiler's
//! translation collector (feature `data-collector`).
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod services;
pub mod translation_data_collector;

pub use translation_data_collector::TranslationDataCollector;
