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
pub mod attribute;
pub mod authentication;
pub mod controller;
pub mod event;
pub mod event_listener;
pub mod firewall;
pub mod firewall_map;
pub mod http_utils;
pub mod security_request_attributes;

pub use firewall::{FIREWALL, Firewall};
