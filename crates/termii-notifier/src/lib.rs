//! Port of symfony/termii-notifier: the `Termii` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod termii_options;
pub mod termii_transport;
pub mod termii_transport_factory;

pub use termii_options::TermiiOptions;
pub use termii_transport::TermiiTransport;
pub use termii_transport_factory::TermiiTransportFactory;
