//! Port of the Symfony\Component\Form\Extension\PasswordHasher namespace:
//! hashes a password field into a property of the form's user object.
//!
//! Upstream: none

pub mod event_listener;
pub mod password_hasher_extension;
pub mod types;

pub use event_listener::PasswordHasherListener;
pub use password_hasher_extension::{PasswordHasherExtension, password_hasher_extension};
pub use types::{FormTypePasswordHasherExtension, PasswordTypePasswordHasherExtension};
