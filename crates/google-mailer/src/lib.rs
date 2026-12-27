//! Port of symfony/google-mailer: the Gmail SMTP and API transports of
//! symfony/mailer.
//!
//! Upstream: none

mod token_manager;
pub mod transport;

pub use token_manager::TokenManager;
