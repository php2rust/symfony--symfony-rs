//! Port of the symfony/security-csrf component. See README.md for the
//! contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

pub mod csrf_token;
pub mod csrf_token_manager;
pub mod csrf_token_manager_interface;
pub mod delegating_csrf_token_manager;
pub mod exception;
pub mod php;
pub mod same_origin_csrf_listener;
pub mod same_origin_csrf_token_manager;
pub mod token_generator;
pub mod token_storage;
pub mod values;

pub use csrf_token::CsrfToken;
pub use csrf_token_manager::{CsrfTokenManager, Namespace};
pub use csrf_token_manager_interface::{CsrfTokenManagerInterface, CsrfTokenManagerRef};
pub use delegating_csrf_token_manager::DelegatingCsrfTokenManager;
pub use exception::Error;
pub use same_origin_csrf_listener::{DEFAULT_COOKIE_NAME, SameOriginCsrfListener};
pub use same_origin_csrf_token_manager::{CheckHeader, SameOriginCsrfTokenManager};
