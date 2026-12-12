//! Port of the Symfony\Component\Security\Http\Impersonate namespace: the
//! URLs to switch to another user and back.
//!
//! Upstream: none

pub mod impersonate_url_generator;

pub use impersonate_url_generator::{ImpersonateUrlGenerator, SwitchUserConfigs};
