//! Security fixtures shared by the token processor tests.
//!
//! Upstream: none

use symfony_security_core::authentication::token::{TokenRef, UsernamePasswordToken};
use symfony_security_core::user::{InMemoryUser, UserRef};

/// `new InMemoryUser($username, $password, $roles)`.
pub fn user(username: &str, password: &str, roles: &[&str]) -> UserRef {
    InMemoryUser::new(Some(username), Some(password), role_names(roles), true)
        .unwrap()
        .into_ref()
}

/// A list of role names.
pub fn role_names(roles: &[&str]) -> Vec<String> {
    roles.iter().map(|role| (*role).to_owned()).collect()
}

/// `new UsernamePasswordToken(new InMemoryUser($username, 'password',
/// [$role]), 'provider', [$role])`.
pub fn username_password_token(username: &str, role: &str) -> TokenRef {
    UsernamePasswordToken::new(
        user(username, "password", &[role]),
        "provider",
        role_names(&[role]),
    )
    .unwrap()
    .into_ref()
}
