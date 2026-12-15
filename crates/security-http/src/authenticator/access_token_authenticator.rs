//! Port of Symfony\Component\Security\Http\Authenticator\AccessTokenAuthenticator.php:
//! authenticates the user of an access token (RFC 6750).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/AccessTokenAuthenticator.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::Handle;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::exception::Class;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;
use symfony_translation_contracts::{TranslatorInterface, strtr};

use super::abstract_authenticator;
use super::passport::Passport;
use crate::access_token::{AccessTokenExtractorInterface, AccessTokenHandlerInterface};
use crate::authentication::authenticator_manager::AuthenticatorInterface;
use crate::authentication::{
    AuthenticationFailureHandlerInterface, AuthenticationSuccessHandlerInterface,
};

/// `AccessTokenAuthenticator::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\AccessTokenAuthenticator";

/// `class AccessTokenAuthenticator implements AuthenticatorInterface`.
pub struct AccessTokenAuthenticator {
    access_token_handler: Arc<dyn AccessTokenHandlerInterface>,
    access_token_extractor: Arc<dyn AccessTokenExtractorInterface>,
    user_provider: Option<Arc<dyn UserProviderInterface>>,
    success_handler: Option<Arc<dyn AuthenticationSuccessHandlerInterface>>,
    failure_handler: Option<Arc<dyn AuthenticationFailureHandlerInterface>>,
    realm: Option<String>,
    translator: Mutex<Option<Arc<dyn TranslatorInterface>>>,
}

fn security(e: Error) -> Throwable {
    Arc::new(e)
}

impl AccessTokenAuthenticator {
    /// `new AccessTokenAuthenticator($accessTokenHandler,
    /// $accessTokenExtractor, $userProvider, $successHandler,
    /// $failureHandler, $realm)`.
    pub fn new(
        access_token_handler: Arc<dyn AccessTokenHandlerInterface>,
        access_token_extractor: Arc<dyn AccessTokenExtractorInterface>,
        user_provider: Option<Arc<dyn UserProviderInterface>>,
        success_handler: Option<Arc<dyn AuthenticationSuccessHandlerInterface>>,
        failure_handler: Option<Arc<dyn AuthenticationFailureHandlerInterface>>,
        realm: Option<&str>,
    ) -> Self {
        Self {
            access_token_handler,
            access_token_extractor,
            user_provider,
            success_handler,
            failure_handler,
            realm: realm.map(str::to_owned),
            translator: Mutex::new(None),
        }
    }

    /// `setTranslator($translator)`.
    pub fn set_translator(&self, translator: Option<Arc<dyn TranslatorInterface>>) {
        *self
            .translator
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = translator;
    }

    /// `getAuthenticateHeader($errorDescription)`
    /// (<https://datatracker.ietf.org/doc/html/rfc6750#section-3>).
    fn get_authenticate_header(&self, error_description: Option<&str>) -> String {
        let data = [
            ("realm", self.realm.as_deref()),
            ("error", Some("invalid_token")),
            ("error_description", error_description),
        ];
        let values: Vec<String> = data
            .iter()
            .filter_map(|(k, v)| v.filter(|v| !v.is_empty()).map(|v| format!("{k}=\"{v}\"")))
            .collect();

        format!("Bearer {}", values.join(","))
    }
}

impl AuthenticatorInterface for AccessTokenAuthenticator {
    fn class(&self) -> &str {
        CLASS
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        let access_token =
            request.with_mut(|r| self.access_token_extractor.extract_access_token(r))?;
        Ok(if access_token.is_none() {
            Some(false)
        } else {
            None
        })
    }

    fn authenticate(&self, request: &RequestHandle) -> Result<Passport, Throwable> {
        let access_token =
            request.with_mut(|r| self.access_token_extractor.extract_access_token(r))?;
        let Some(access_token) = access_token.filter(|t| !t.is_empty() && t != "0") else {
            return Err(security(Error::new(
                Class::BadCredentials,
                "Invalid credentials.",
            )));
        };

        let user_badge = self
            .access_token_handler
            .get_user_badge_from(&access_token)
            .map_err(security)?;
        if let Some(user_provider) = &self.user_provider
            && (user_badge.get_user_loader().is_none() || user_badge.has_fallback_user_loader())
        {
            user_badge.set_user_loader_provider(Arc::clone(user_provider));
        }

        Ok(Passport::self_validating(user_badge, Vec::new()))
    }

    fn create_token(
        &self,
        passport: &mut Passport,
        firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        abstract_authenticator::create_token(passport, firewall_name)
    }

    fn on_authentication_success(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
        _firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        match &self.success_handler {
            Some(handler) => handler.on_authentication_success(request, token),
            None => Ok(None),
        }
    }

    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        if let Some(handler) = &self.failure_handler {
            return handler
                .on_authentication_failure(request, exception)
                .map(Some);
        }

        let translator = self
            .translator
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let key = exception.message_key();
        let data = exception.message_data();
        let error_message = match translator {
            Some(translator) => {
                translator.trans(Some(key.as_bytes()), &data, Some("security"), None)
            }
            None => strtr(key.as_bytes(), &data),
        }
        .map_err(|e| security(Error::thrown(e)))?;

        let header = self.get_authenticate_header(Some(&error_message.to_string_lossy()));
        let headers = symfony_http_foundation::header_bag::ResponseHeaderBag::new([(
            "WWW-Authenticate",
            header.as_str(),
        )])
        .map_err(|e| -> Throwable { Arc::new(e) })?;
        let response = Response::new(None::<&str>, Response::HTTP_UNAUTHORIZED, headers)
            .map_err(|e| -> Throwable { Arc::new(e) })?;
        Ok(Some(Handle::new(response)))
    }
}
