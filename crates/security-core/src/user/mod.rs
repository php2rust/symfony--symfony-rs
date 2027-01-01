//! Port of Symfony\Component\Security\Core\User: users, their providers
//! and checkers.
//!
//! Upstream: none

pub mod chain_user_checker;
pub mod chain_user_provider;
mod claims;
pub mod in_memory_user;
pub mod in_memory_user_checker;
pub mod in_memory_user_provider;
pub mod missing_user_provider;
pub mod oauth2_user;
pub mod object_user;
pub mod oidc_user;
#[cfg(feature = "string")]
pub mod oidc_user_provider;
pub mod password_upgrader_interface;
#[cfg(feature = "password-hasher")]
pub mod password_user;
pub mod php_objects;
pub mod user_checker_interface;
pub mod user_interface;
pub mod user_provider_interface;

pub use chain_user_provider::ChainUserProvider;
pub use in_memory_user::InMemoryUser;
pub use oauth2_user::OAuth2User;
pub use object_user::ObjectUser;
pub use oidc_user::OidcUser;
#[cfg(feature = "string")]
pub use oidc_user_provider::OidcUserProvider;
pub use php_objects::{UserCheckerObject, UserProviderObject};
pub use user_interface::{UserInterface, UserRef};
