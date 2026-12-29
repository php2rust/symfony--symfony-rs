//! Port of symfony/joli-notif-notifier: desktop notifications.
//!
//! The module [`jolinotif`] is what the bridge uses of the library
//! jolicode/jolinotif.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod joli_notif_options;
pub mod joli_notif_transport;
pub mod joli_notif_transport_factory;
pub mod jolinotif;

pub use joli_notif_options::JoliNotifOptions;
pub use joli_notif_transport::JoliNotifTransport;
pub use joli_notif_transport_factory::JoliNotifTransportFactory;
