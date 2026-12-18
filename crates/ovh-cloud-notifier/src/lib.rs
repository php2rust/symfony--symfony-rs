//! Port of symfony/ovh-cloud-notifier: the `OvhCloud` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod ovh_cloud_transport;
pub mod ovh_cloud_transport_factory;

pub use ovh_cloud_transport::OvhCloudTransport;
pub use ovh_cloud_transport_factory::OvhCloudTransportFactory;
