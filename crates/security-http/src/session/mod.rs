//! Port of the `Symfony\Component\Security\Http\Session` namespace: what
//! happens to the session when a user logs in.
//!
//! Upstream: none

pub mod session_authentication_strategy;

pub use session_authentication_strategy::{
    SessionAuthenticationStrategy, SessionAuthenticationStrategyInterface,
};
