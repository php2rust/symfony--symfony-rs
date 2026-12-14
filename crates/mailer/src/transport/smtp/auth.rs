//! The SMTP authenticators (`Transport\Smtp\Auth`).
//!
//! Upstream: none

pub mod authenticator_interface;
pub mod cram_md5_authenticator;
pub mod login_authenticator;
pub mod plain_authenticator;
pub mod xoauth2_authenticator;

pub use authenticator_interface::AuthenticatorInterface;
pub use cram_md5_authenticator::CramMd5Authenticator;
pub use login_authenticator::LoginAuthenticator;
pub use plain_authenticator::PlainAuthenticator;
pub use xoauth2_authenticator::XOAuth2Authenticator;
