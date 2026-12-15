//! Port of Symfony\Component\Security\Core\User: users, their providers
//! and checkers.
//!
//! Upstream: none

pub mod chain_user_checker;
pub mod chain_user_provider;
pub mod in_memory_user;
pub mod in_memory_user_checker;
pub mod in_memory_user_provider;
pub mod password_upgrader_interface;
pub mod user_checker_interface;
pub mod user_interface;
pub mod user_provider_interface;

pub use chain_user_provider::ChainUserProvider;
pub use in_memory_user::InMemoryUser;
pub use user_interface::{UserInterface, UserRef};
