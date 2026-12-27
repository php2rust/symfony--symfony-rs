//! Port of symfony/sweego-notifier: the `Sweego` SMS transport and webhook.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod sweego_options;
pub mod sweego_transport;
pub mod sweego_transport_factory;
pub mod webhook;

pub use sweego_options::SweegoOptions;
pub use sweego_transport::{SweegoSettings, SweegoTransport};
pub use sweego_transport_factory::SweegoTransportFactory;
