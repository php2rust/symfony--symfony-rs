//! Port of the `Symfony\Component\Security\Core\Event` namespace: the
//! events of security-core.
//!
//! Upstream: none

pub mod authentication_event;
pub mod vote_event;

pub use authentication_event::{AuthenticationEvent, AuthenticationSuccessEvent};
pub use vote_event::VoteEvent;
