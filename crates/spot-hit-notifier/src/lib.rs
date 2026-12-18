//! Port of symfony/spot-hit-notifier: the `SpotHit` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod spot_hit_transport;
pub mod spot_hit_transport_factory;

pub use spot_hit_transport::SpotHitTransport;
pub use spot_hit_transport_factory::SpotHitTransportFactory;
