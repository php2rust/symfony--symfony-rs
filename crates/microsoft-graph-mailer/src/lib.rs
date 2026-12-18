//! Port of symfony/microsoft-graph-mailer: the Microsoft Graph transport of
//! symfony/mailer.
//!
//! Upstream: none

pub mod token_manager;
pub mod transport;

pub use token_manager::{SharedTokenManager, TokenManager, TokenManagerInterface};
