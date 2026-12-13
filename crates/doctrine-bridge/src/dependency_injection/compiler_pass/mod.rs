//! Port of Symfony\Bridge\Doctrine\DependencyInjection\CompilerPass.
//!
//! Upstream: none

mod doctrine_validation_pass;
mod register_date_point_type_pass;
mod register_event_listeners_and_subscribers_pass;
mod register_mappings_pass;
mod register_uid_type_pass;

pub use doctrine_validation_pass::DoctrineValidationPass;
pub use register_date_point_type_pass::RegisterDatePointTypePass;
pub use register_event_listeners_and_subscribers_pass::RegisterEventListenersAndSubscribersPass;
pub use register_mappings_pass::RegisterMappingsPass;
pub use register_uid_type_pass::RegisterUidTypePass;
