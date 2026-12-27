//! Port of symfony/gateway-api-notifier: the `GatewayAPI` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod gateway_api_options;
pub mod gateway_api_transport;
pub mod gateway_api_transport_factory;

pub use gateway_api_options::GatewayApiOptions;
pub use gateway_api_transport::GatewayApiTransport;
pub use gateway_api_transport_factory::GatewayApiTransportFactory;
