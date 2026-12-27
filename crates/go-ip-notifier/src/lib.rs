//! Port of symfony/go-ip-notifier: the `GoIP` SMS gateway transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod go_ip_options;
pub mod go_ip_transport;
pub mod go_ip_transport_factory;

pub use go_ip_options::GoIpOptions;
pub use go_ip_transport::GoIpTransport;
pub use go_ip_transport_factory::GoIpTransportFactory;
