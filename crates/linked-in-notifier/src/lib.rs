//! Port of symfony/linked-in-notifier: the `LinkedIn` chat transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod linked_in_author_type;
pub mod linked_in_options;
pub mod linked_in_transport;
pub mod linked_in_transport_factory;
pub mod share;

pub use linked_in_author_type::LinkedInAuthorType;
pub use linked_in_options::LinkedInOptions;
pub use linked_in_transport::LinkedInTransport;
pub use linked_in_transport_factory::LinkedInTransportFactory;
