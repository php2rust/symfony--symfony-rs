//! Port of symfony/doctrine-messenger: the Doctrine DBAL transport of
//! symfony/messenger.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod event_listener;
pub mod inbox;
pub mod transport;
