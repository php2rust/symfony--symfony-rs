//! Port of symfony/kaz-info-teh-notifier: the `KazInfoTeh` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod kaz_info_teh_transport;
pub mod kaz_info_teh_transport_factory;

pub use kaz_info_teh_transport::KazInfoTehTransport;
pub use kaz_info_teh_transport_factory::KazInfoTehTransportFactory;
