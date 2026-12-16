//! The Security classes of symfony/ldap: role fetchers always; users,
//! the user provider, the authenticator and its listener with the
//! `security` feature.
//!
//! Upstream: none

pub mod assign_default_roles;
pub mod member_of_roles;
pub mod role_fetcher_interface;

pub use assign_default_roles::AssignDefaultRoles;
pub use member_of_roles::MemberOfRoles;
pub use role_fetcher_interface::RoleFetcherInterface;
