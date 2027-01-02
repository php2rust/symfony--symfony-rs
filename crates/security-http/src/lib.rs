//! Port of the symfony/security-http component. See README.md for the
//! contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

pub mod access_map;
pub mod access_token;
pub mod application_objects;
pub mod attribute;
pub mod authentication;
pub mod authenticator;
pub mod authorization;
#[cfg(feature = "console")]
pub mod command {
    //! Command/: the console commands.
    //!
    //! Upstream: none

    pub mod oidc_token_generate_command;

    pub use oidc_token_generate_command::OidcTokenGenerateCommand;
}
pub mod controller;
pub mod entry_point;
pub mod event;
pub mod event_listener;
pub mod exception;
pub mod exception_object;
pub mod firewall;
pub mod firewall_map;
pub mod http_utils;
pub mod impersonate;
pub mod login_link;
pub mod logout;
#[cfg(feature = "oidc")]
pub mod oauth2;
#[cfg(feature = "oidc")]
pub mod oidc;
pub mod parameter_bag_utils;
pub mod php;
pub mod rate_limiter;
pub mod remember_me;
pub mod security_events;
pub mod security_request_attributes;
pub mod session;
pub mod util;

pub use firewall::{FIREWALL, Firewall};
