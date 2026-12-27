//! Port of symfony/firebase-notifier: the Firebase push transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod firebase_options;
pub mod firebase_transport;
pub mod firebase_transport_factory;
pub mod notification;
pub mod target_type;

pub use firebase_options::FirebaseOptions;
pub use firebase_transport::FirebaseTransport;
pub use firebase_transport_factory::FirebaseTransportFactory;
pub use target_type::TargetType;
