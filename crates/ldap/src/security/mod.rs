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
#[cfg(feature = "security")]
pub mod check_ldap_credentials_listener;
#[cfg(feature = "security")]
pub mod ldap_authenticator;
#[cfg(feature = "security")]
pub mod ldap_badge;
#[cfg(feature = "security")]
pub mod ldap_user;
#[cfg(feature = "security")]
pub mod ldap_user_provider;
#[cfg(feature = "security")]
pub mod php;

#[cfg(feature = "security")]
pub use check_ldap_credentials_listener::CheckLdapCredentialsListener;
#[cfg(feature = "security")]
pub use ldap_authenticator::LdapAuthenticator;
#[cfg(feature = "security")]
pub use ldap_badge::LdapBadge;
#[cfg(feature = "security")]
pub use ldap_user::LdapUser;
#[cfg(feature = "security")]
pub use ldap_user_provider::LdapUserProvider;
