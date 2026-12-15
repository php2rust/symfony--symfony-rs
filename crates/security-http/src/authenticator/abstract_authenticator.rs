//! Port of Symfony\Component\Security\Http\Authenticator\AbstractAuthenticator.php:
//! an optional base class that creates the necessary tokens for you.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/AbstractAuthenticator.php
//!
//! PHP's abstract class is a function here: an authenticator's
//! `create_token` calls it.

use std::sync::Arc;

use symfony_http_kernel::exception::Throwable;
use symfony_security_core::authentication::token::TokenRef;

use super::passport::Passport;
use super::token::PostAuthenticationToken;

/// `createToken($passport, $firewallName)`: a shortcut to create a
/// `PostAuthenticationToken` for you, if you don't really care about which
/// authenticated token you're using.
///
/// # Errors
///
/// What loading the user or making the token throws.
pub fn create_token(passport: &mut Passport, firewall_name: &str) -> Result<TokenRef, Throwable> {
    let user = passport
        .get_user()
        .map_err(|e| -> Throwable { Arc::new(e) })?;
    let roles = user.get_roles();
    let token = PostAuthenticationToken::new(user, firewall_name, roles)
        .map_err(|e| -> Throwable { Arc::new(e) })?;
    Ok(Arc::new(token))
}
