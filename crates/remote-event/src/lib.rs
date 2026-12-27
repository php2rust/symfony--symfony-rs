//! Port of the symfony/remote-event component. See README.md for the
//! contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

pub mod attribute;
#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod consumer;
pub mod event;
pub mod exception;
pub mod messenger;
pub mod payload_converter_interface;
pub mod remote_event;

pub use consumer::ConsumerInterface;
pub use exception::{Exception, ExceptionClass, Result};
pub use payload_converter_interface::PayloadConverterInterface;
pub use remote_event::{Event, RemoteEvent};
