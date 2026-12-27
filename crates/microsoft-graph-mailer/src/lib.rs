//! Port of symfony/microsoft-graph-mailer: the Microsoft Graph transport of
//! symfony/mailer.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod token_manager;
pub mod transport;

pub use token_manager::{SharedTokenManager, TokenManager, TokenManagerInterface};
