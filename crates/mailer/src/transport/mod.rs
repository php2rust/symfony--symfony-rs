//! The `Transport` namespace.
//!
//! Upstream: none

#[cfg(feature = "http-client")]
pub mod abstract_api_transport;
#[cfg(feature = "http-client")]
pub mod abstract_http_transport;
pub mod abstract_transport;
pub mod abstract_transport_factory;
#[cfg(feature = "http-client")]
pub mod api_support;
pub mod dsn;
pub mod native_transport_factory;
pub mod null_transport;
pub mod null_transport_factory;
pub mod round_robin_transport;
pub mod sendmail_transport;
pub mod sendmail_transport_factory;
pub mod smtp;
pub mod transport_factory_interface;
pub mod transport_interface;
pub mod transports;

#[cfg(feature = "http-client")]
pub use abstract_api_transport::AbstractApiTransport;
#[cfg(feature = "http-client")]
pub use abstract_http_transport::AbstractHttpTransport;
pub use abstract_transport::AbstractTransport;
pub use abstract_transport_factory::AbstractTransportFactory;
pub use dsn::Dsn;
pub use native_transport_factory::NativeTransportFactory;
pub use null_transport::NullTransport;
pub use null_transport_factory::NullTransportFactory;
pub use round_robin_transport::RoundRobinTransport;
pub use sendmail_transport::SendmailTransport;
pub use sendmail_transport_factory::SendmailTransportFactory;
pub use transport_factory_interface::{SharedTransportFactory, TransportFactoryInterface};
pub use transport_interface::{SharedTransport, TransportInterface};
pub use transports::Transports;
