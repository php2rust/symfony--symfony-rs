//! Port of Symfony\Component\Security\Core\Authentication.
//!
//! Upstream: none

pub mod authentication_trust_resolver;
pub mod token;

pub use authentication_trust_resolver::{
    AuthenticationTrustResolver, AuthenticationTrustResolverInterface,
};
