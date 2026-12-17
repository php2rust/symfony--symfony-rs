//! Port of symfony/psr-http-message-bridge: PSR-7 messages to and from
//! `HttpFoundation` requests and responses. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

#[cfg(feature = "http-kernel")]
pub mod argument_value_resolver;
pub mod error;
#[cfg(feature = "http-kernel")]
pub mod event_listener;
pub mod factory;
pub mod http_foundation_factory_interface;
pub mod http_message_factory_interface;
pub mod message_object;

pub use error::{Error, Result};
pub use factory::{HttpFoundationFactory, PsrHttpFactory, UploadedFile};
pub use http_foundation_factory_interface::HttpFoundationFactoryInterface;
pub use http_message_factory_interface::HttpMessageFactoryInterface;
pub use message_object::{MessageClass, ResponseObject, ServerRequestObject};
