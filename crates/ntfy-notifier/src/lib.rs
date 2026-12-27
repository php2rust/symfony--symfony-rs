//! Port of symfony/ntfy-notifier: the Ntfy push transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod ntfy_options;
pub mod ntfy_transport;
pub mod ntfy_transport_factory;

pub use ntfy_options::NtfyOptions;
pub use ntfy_transport::NtfyTransport;
pub use ntfy_transport_factory::NtfyTransportFactory;
