//! Port of the `Symfony\Component\Security\Core\Event` namespace: the
//! events of security-core.
//!
//! Upstream: none

pub mod vote_event;

pub use vote_event::VoteEvent;
