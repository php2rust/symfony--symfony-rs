//! Port of symfony/gateway-api-notifier: the `GatewayAPI` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod gateway_api_options;
pub mod gateway_api_transport;
pub mod gateway_api_transport_factory;

pub use gateway_api_options::GatewayApiOptions;
pub use gateway_api_transport::GatewayApiTransport;
pub use gateway_api_transport_factory::GatewayApiTransportFactory;
