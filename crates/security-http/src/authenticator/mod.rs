//! Port of the `Symfony\Component\Security\Http\Authenticator`
//! namespace: passports, the form login and HTTP basic authenticators,
//! and the debug decorators.
//!
//! Upstream: none

pub mod abstract_authenticator;
pub mod abstract_login_form_authenticator;
pub mod abstract_pre_authenticated_authenticator;
pub mod access_token_authenticator;
pub mod debug;
pub mod fallback_user_loader;
pub mod form_login_authenticator;
pub mod http_basic_authenticator;
pub mod json_login_authenticator;
pub mod login_link_authenticator;
#[cfg(feature = "oidc")]
pub mod oidc;
#[cfg(feature = "oidc")]
pub mod oidc_login_authenticator;
pub mod passport;
pub mod remember_me_authenticator;
pub mod remote_user_authenticator;
pub mod token;
pub mod x509_authenticator;

pub use access_token_authenticator::AccessTokenAuthenticator;
pub use fallback_user_loader::FallbackUserLoader;
pub use form_login_authenticator::FormLoginAuthenticator;
pub use http_basic_authenticator::HttpBasicAuthenticator;
pub use json_login_authenticator::JsonLoginAuthenticator;
pub use login_link_authenticator::LoginLinkAuthenticator;
#[cfg(feature = "oidc")]
pub use oidc_login_authenticator::{OidcLoginAuthenticator, OidcLoginAuthenticatorArguments};
pub use remember_me_authenticator::RememberMeAuthenticator;
pub use remote_user_authenticator::RemoteUserAuthenticator;
pub use x509_authenticator::{X509Authenticator, X509Keys};
