//! Port of Symfony\Component\Security\Http\Authenticator\AbstractPreAuthenticatedAuthenticator.php:
//! the base of authenticators for users that a server already
//! authenticated (client certificates, `REMOTE_USER`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/AbstractPreAuthenticatedAuthenticator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_log::{ContextValue, LoggerInterface};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::authentication::token::{PreAuthenticatedToken, TokenRef};
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

use super::debug::UnsupportedReasons;
use super::passport::Passport;
use super::passport::badge::{PreAuthenticatedUserBadge, UserBadge};

/// The request attribute that keeps the extracted username.
const PRE_AUTHENTICATED_USERNAME: &str = "_pre_authenticated_username";
/// The request attribute set when `supports()` asked to be called again.
const PRE_AUTHENTICATED_DEFERRED: &str = "_pre_authenticated_deferred";

/// `abstract class AbstractPreAuthenticatedAuthenticator implements
/// InteractiveAuthenticatorInterface`: the shared part, which the
/// authenticators hold. Each gives its `extractUsername()`.
pub struct AbstractPreAuthenticatedAuthenticator {
    user_provider: Arc<dyn UserProviderInterface>,
    token_storage: Arc<dyn TokenStorageInterface>,
    firewall_name: String,
    logger: Option<Arc<dyn LoggerInterface>>,
    /// `static::class`.
    class: &'static str,
}

fn security(e: Error) -> Throwable {
    Arc::new(e)
}

fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

impl AbstractPreAuthenticatedAuthenticator {
    /// `parent::__construct($userProvider, $tokenStorage, $firewallName,
    /// $logger)` for the authenticator class `class`.
    pub fn new(
        class: &'static str,
        user_provider: Arc<dyn UserProviderInterface>,
        token_storage: Arc<dyn TokenStorageInterface>,
        firewall_name: &str,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            user_provider,
            token_storage,
            firewall_name: firewall_name.to_owned(),
            logger,
            class,
        }
    }

    fn debug(&self, message: &str, exception: Option<&Error>) {
        if let Some(logger) = &self.logger {
            let mut context = Vec::new();
            if let Some(exception) = exception {
                context.push((
                    "exception".to_owned(),
                    ContextValue::Exception(Arc::new(exception.clone())),
                ));
            }
            context.push((
                "authenticator".to_owned(),
                ContextValue::String(self.class.to_owned()),
            ));
            logger.debug(message, context);
        }
    }

    /// The stored token, when it is a `PreAuthenticatedToken` of this
    /// firewall.
    fn own_token(&self) -> Result<Option<TokenRef>, Error> {
        Ok(self.token_storage.get_token()?.filter(|token| {
            token.class() == symfony_security_core::authentication::token::pre_authenticated_token::PRE_AUTHENTICATED_TOKEN
                && token.firewall_name().as_deref() == Some(self.firewall_name.as_str())
        }))
    }

    /// `supports($request)` with the authenticator's
    /// `extractUsername($request)`.
    ///
    /// # Errors
    ///
    /// What `extract_username` throws, a `BadCredentialsException` aside,
    /// and what the token storage throws.
    pub fn supports(
        &self,
        request: &RequestHandle,
        extract_username: impl FnOnce(&mut Request) -> Result<Option<String>, Error>,
    ) -> Result<Option<bool>, Throwable> {
        let username = match request.with_mut(extract_username) {
            Ok(username) => username,
            Err(e) if e.is_a("BadCredentialsException") => {
                request.with(|r| UnsupportedReasons::add_to(r, || e.message.clone()));
                self.clear_token(&e).map_err(security)?;

                self.debug(
                    "Skipping pre-authenticated authenticator as a BadCredentialsException is thrown.",
                    Some(&e),
                );

                // lazy firewalls call this method before loading the token
                // from the session, so ask to be called again after that
                let deferred = request.with_mut(|r| {
                    let deferred = r.has_previous_session()?
                        && !r.attributes().has(PRE_AUTHENTICATED_USERNAME)
                        && !r.attributes().has(PRE_AUTHENTICATED_DEFERRED);
                    if deferred {
                        r.attributes_mut()
                            .set(PRE_AUTHENTICATED_DEFERRED, Value::Bool(true));
                    }
                    Ok(deferred)
                });
                if deferred.map_err(boxed)? {
                    return Ok(None);
                }

                return Ok(Some(false));
            }
            Err(e) => return Err(security(e)),
        };

        let Some(username) = username else {
            request.with(|r| {
                UnsupportedReasons::add_to(r, || {
                    "no user identifier was found in the request".to_owned()
                });
            });
            self.debug(
                "Skipping pre-authenticated authenticator no username could be extracted.",
                None,
            );

            return Ok(Some(false));
        };

        // do not overwrite already stored tokens from the same user (i.e.
        // from the session)
        if self
            .own_token()
            .map_err(security)?
            .is_some_and(|token| token.get_user_identifier() == username)
        {
            request.with(|r| {
                UnsupportedReasons::add_to(r, || {
                    format!(
                        "the user \"{username}\" already has a pre-authenticated token for this firewall"
                    )
                });
            });
            self.debug(
                "Skipping pre-authenticated authenticator as the user already has an existing session.",
                None,
            );

            return Ok(Some(false));
        }

        request.with_mut(|r| {
            r.attributes_mut()
                .set(PRE_AUTHENTICATED_USERNAME, Value::from(username));
        });

        Ok(Some(true))
    }

    /// `authenticate($request)`.
    ///
    /// # Errors
    ///
    /// The `TypeError` PHP throws without an extracted username.
    pub fn authenticate(&self, request: &RequestHandle) -> Result<Passport, Throwable> {
        let username =
            request.with(|r| r.attributes().get(PRE_AUTHENTICATED_USERNAME, Value::Null));
        let Some(username) = username.to_php_string() else {
            return Err(security(Error::php(
                "TypeError",
                format!(
                    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\UserBadge::__construct(): Argument #1 ($userIdentifier) must be of type string, {} given",
                    username.debug_type()
                ),
            )));
        };
        let user_provider = Arc::clone(&self.user_provider);
        let user_badge =
            UserBadge::with_loader(&username.to_string_lossy(), move |identifier, _| {
                user_provider.load_user_by_identifier(identifier).map(Some)
            })
            .map_err(security)?;

        Ok(Passport::self_validating(
            user_badge,
            vec![Arc::new(PreAuthenticatedUserBadge)],
        ))
    }

    /// `createToken($passport, $firewallName)`.
    ///
    /// # Errors
    ///
    /// What loading the user throws.
    pub fn create_token(
        passport: &mut Passport,
        firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        let user = passport.get_user().map_err(security)?;
        let roles = user.get_roles();
        Ok(PreAuthenticatedToken::new(user, firewall_name, roles)
            .map_err(security)?
            .into_ref())
    }

    /// `onAuthenticationFailure($request, $exception)`.
    ///
    /// # Errors
    ///
    /// What the token storage throws.
    pub fn on_authentication_failure(&self, exception: &Error) -> Result<(), Throwable> {
        self.clear_token(exception).map_err(security)
    }

    /// `clearToken($exception)`.
    fn clear_token(&self, exception: &Error) -> Result<(), Error> {
        if self.own_token()?.is_some() {
            self.token_storage.set_token(None)?;

            if let Some(logger) = &self.logger {
                logger.info(
                    "Cleared pre-authenticated token due to an exception.",
                    vec![(
                        "exception".to_owned(),
                        ContextValue::Exception(Arc::new(exception.clone())),
                    )],
                );
            }
        }

        Ok(())
    }
}

/// The `AuthenticatorInterface` methods of a pre-authenticated
/// authenticator that holds the shared part in `parent` and has an
/// `extract_username(&self, &mut Request)` method.
macro_rules! pre_authenticated_authenticator {
    ($type:ty) => {
        impl $crate::authentication::authenticator_manager::AuthenticatorInterface for $type {
            fn class(&self) -> &str {
                CLASS
            }

            fn supports(
                &self,
                request: &symfony_http_foundation::request_stack::RequestHandle,
            ) -> Result<Option<bool>, symfony_http_kernel::exception::Throwable> {
                self.parent
                    .supports(request, |request| self.extract_username(request))
            }

            fn authenticate(
                &self,
                request: &symfony_http_foundation::request_stack::RequestHandle,
            ) -> Result<
                $crate::authenticator::passport::Passport,
                symfony_http_kernel::exception::Throwable,
            > {
                self.parent.authenticate(request)
            }

            fn create_token(
                &self,
                passport: &mut $crate::authenticator::passport::Passport,
                firewall_name: &str,
            ) -> Result<
                symfony_security_core::authentication::token::TokenRef,
                symfony_http_kernel::exception::Throwable,
            > {
                $crate::authenticator::abstract_pre_authenticated_authenticator::AbstractPreAuthenticatedAuthenticator::create_token(passport, firewall_name)
            }

            fn on_authentication_success(
                &self,
                _request: &symfony_http_foundation::request_stack::RequestHandle,
                _token: &symfony_security_core::authentication::token::TokenRef,
                _firewall_name: &str,
            ) -> Result<
                Option<symfony_http_kernel::controller::ResponseHandle>,
                symfony_http_kernel::exception::Throwable,
            > {
                // let the original request continue
                Ok(None)
            }

            fn on_authentication_failure(
                &self,
                _request: &symfony_http_foundation::request_stack::RequestHandle,
                exception: &symfony_security_core::Error,
            ) -> Result<
                Option<symfony_http_kernel::controller::ResponseHandle>,
                symfony_http_kernel::exception::Throwable,
            > {
                self.parent.on_authentication_failure(exception)?;
                Ok(None)
            }

            fn is_interactive(&self) -> bool {
                true
            }
        }
    };
}

pub(crate) use pre_authenticated_authenticator;
