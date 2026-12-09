//! `VersionStrategy\*`: how a version is added to an asset path.
//!
//! Upstream: none

mod empty_version_strategy;
mod json_manifest_version_strategy;
mod static_version_strategy;
mod version_strategy_interface;

pub use empty_version_strategy::EmptyVersionStrategy;
pub use json_manifest_version_strategy::JsonManifestVersionStrategy;
pub use static_version_strategy::StaticVersionStrategy;
pub use version_strategy_interface::VersionStrategyInterface;
