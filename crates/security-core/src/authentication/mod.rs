//! Port of Symfony\Component\Security\Core\Authentication.
//!
//! Upstream: none

pub mod authentication_method;
pub mod authentication_trust_resolver;
#[cfg(feature = "cache")]
pub mod remember_me;
pub mod token;
pub mod trust_resolver_object;

pub use authentication_trust_resolver::{
    AuthenticationTrustResolver, AuthenticationTrustResolverInterface,
};
pub use trust_resolver_object::TrustResolverObject;
