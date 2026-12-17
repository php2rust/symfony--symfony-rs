//! The Transport namespace of symfony/notifier.
//!
//! Upstream: none

pub mod abstract_transport;
pub mod abstract_transport_factory;
pub mod dsn;
#[cfg(feature = "http-client")]
pub mod http_support;
pub mod null_transport;
pub mod null_transport_factory;
pub mod round_robin_transport;
pub mod transport_factory_interface;
pub mod transport_interface;
pub mod transports;

pub use abstract_transport::{AbstractTransport, ConfigurableTransport, supports_with_options};
#[cfg(feature = "http-client")]
pub use abstract_transport::{SharedHttpClient, http_client};
pub use abstract_transport_factory::AbstractTransportFactory;
pub use dsn::Dsn;
pub use null_transport::NullTransport;
pub use null_transport_factory::NullTransportFactory;
pub use round_robin_transport::{RoundRobinTransport, failover_transport};
pub use transport_factory_interface::TransportFactoryInterface;
pub use transport_interface::{SharedTransport, TransportInterface};
pub use transports::Transports;
