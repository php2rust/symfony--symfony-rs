//! Port of the `Symfony\Component\Security\Http\Authenticator`
//! namespace: passports, the form login and HTTP basic authenticators,
//! and the debug decorators.
//!
//! Upstream: none

pub mod abstract_login_form_authenticator;
pub mod debug;
pub mod form_login_authenticator;
pub mod http_basic_authenticator;
pub mod passport;
pub mod token;

pub use form_login_authenticator::FormLoginAuthenticator;
pub use http_basic_authenticator::HttpBasicAuthenticator;
