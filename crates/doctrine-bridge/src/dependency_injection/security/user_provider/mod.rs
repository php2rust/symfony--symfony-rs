//! Port of Symfony\Bridge\Doctrine\DependencyInjection\Security\UserProvider:
//! the `entity` user provider factory.
//!
//! Upstream: none

mod entity_factory;

pub use entity_factory::EntityFactory;
