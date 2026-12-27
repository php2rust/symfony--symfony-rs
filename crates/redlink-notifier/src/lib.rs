//! Port of symfony/redlink-notifier: the Redlink SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod redlink_options;
pub mod redlink_transport;
pub mod redlink_transport_factory;

pub use redlink_options::RedlinkOptions;
pub use redlink_transport::RedlinkTransport;
pub use redlink_transport_factory::RedlinkTransportFactory;
