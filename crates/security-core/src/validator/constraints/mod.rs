//! Port of Symfony\Component\Security\Core\Validator\Constraints.
//!
//! Upstream: none

pub mod user_password;
pub mod user_password_validator;

pub use user_password::UserPassword;
pub use user_password_validator::UserPasswordValidator;
