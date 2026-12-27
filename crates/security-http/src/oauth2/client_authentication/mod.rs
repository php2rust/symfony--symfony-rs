//! OAuth2/ClientAuthentication/: how an OAuth 2.0 client authenticates itself
//! at the token endpoint.
//!
//! Upstream: none

pub mod abstract_client_assertion;
pub mod abstract_tls_client_auth;
pub mod client_authentication_interface;
pub mod client_secret_basic;
pub mod client_secret_jwt;
pub mod client_secret_post;
pub mod no_client_authentication;
pub mod private_key_jwt;
pub mod self_signed_tls_client_auth;
pub mod tls_client_auth;

pub use abstract_client_assertion::AbstractClientAssertion;
pub use client_authentication_interface::ClientAuthenticationInterface;
pub use client_secret_basic::ClientSecretBasic;
pub use client_secret_jwt::ClientSecretJwt;
pub use client_secret_post::ClientSecretPost;
pub use no_client_authentication::NoClientAuthentication;
pub use private_key_jwt::PrivateKeyJwt;
pub use self_signed_tls_client_auth::SelfSignedTlsClientAuth;
pub use tls_client_auth::TlsClientAuth;

/// The check of the constructors that take a client secret.
fn check_secret(client_secret: &str) -> Result<(), symfony_security_core::Error> {
    if client_secret.is_empty() {
        return Err(crate::oidc::invalid_argument(
            "The OAuth2 client secret cannot be empty. Use \"NoClientAuthentication\" to declare a public client, which holds no secret.",
        ));
    }

    Ok(())
}
