//! `Symfony\Component\Console\SignalRegistry`.
//!
//! Upstream: none

pub mod signal_map;
#[expect(
    clippy::module_inception,
    reason = "upstream's SignalRegistry/SignalRegistry.php"
)]
pub mod signal_registry;
