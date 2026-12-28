//! Port of Symfony\Component\Security\Http\Authenticator\AccessTokenAuthenticator.php:
//! authenticates the user of an access token (RFC 6750).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/AccessTokenAuthenticator.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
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
use super::debug::unsupported_reasons::UnsupportedReasons;
use super::passport::Passport;
use super::passport::badge::{UserBadge, user_badge};
use crate::access_token::{
    AccessTokenExtractorInterface, AccessTokenHandlerInterface, Challenge,
    SenderConstraintInterface,
};
use crate::authentication::authenticator_manager::AuthenticatorInterface;
use crate::authentication::{
    AuthenticationFailureHandlerInterface, AuthenticationSuccessHandlerInterface,
};
use crate::authorization::bearer_header::{challenge_header, resource_metadata};
use crate::authorization::oauth2_scope_voter::{is_space, strings, unique};
use crate::entry_point::AuthenticationEntryPointInterface;

/// `AccessTokenAuthenticator::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\AccessTokenAuthenticator";

/// `SCOPE_ATTRIBUTE`: the token attribute holding the scopes the access token
/// was granted, as a list of strings.
pub const SCOPE_ATTRIBUTE: &str = "oauth2_scope";

/// `SCOPE_CLAIMS`: the claims a scope is read from, in order of precedence:
/// `scope` is the one RFC 9068 section 2.2.3 and RFC 7662 section 2.2 define,
/// `scp` is the spelling some providers use instead.
const SCOPE_CLAIMS: [&str; 2] = ["scope", "scp"];

/// `class AccessTokenAuthenticator implements AuthenticatorInterface,
/// FallbackAuthenticationEntryPointInterface`.
pub struct AccessTokenAuthenticator {
    access_token_handler: Arc<dyn AccessTokenHandlerInterface>,
    access_token_extractor: Arc<dyn AccessTokenExtractorInterface>,
    user_provider: Option<Arc<dyn UserProviderInterface>>,
    success_handler: Option<Arc<dyn AuthenticationSuccessHandlerInterface>>,
    failure_handler: Option<Arc<dyn AuthenticationFailureHandlerInterface>>,
    realm: Option<String>,
    resource_metadata_uri: Option<String>,
    sender_constraint: Option<Arc<dyn SenderConstraintInterface>>,
    translator: Mutex<Option<Arc<dyn TranslatorInterface>>>,
}

fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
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
            resource_metadata_uri: None,
            sender_constraint: None,
            translator: Mutex::new(None),
        }
    }

    /// `$resourceMetadataUri`: the URL of the RFC 9728 protected resource
    /// metadata document to advertise in the `WWW-Authenticate` header; a
    /// path is resolved against the request.
    #[must_use]
    pub fn with_resource_metadata_uri(mut self, uri: Option<&str>) -> Self {
        self.resource_metadata_uri = uri.map(str::to_owned);
        self
    }

    /// `$senderConstraint`: what the request has to prove possession of,
    /// beyond holding the access token, for the token to be accepted (RFC
    /// 9449 for `DPoP`). `None` accepts a token from whoever presents it, which
    /// is what a bearer token is (RFC 6750, Section 1), except a DPoP-bound
    /// one (RFC 9449, Section 7.2).
    #[must_use]
    pub fn with_sender_constraint(
        mut self,
        sender_constraint: Option<Arc<dyn SenderConstraintInterface>>,
    ) -> Self {
        self.sender_constraint = sender_constraint;
        self
    }

    /// `setTranslator($translator)`.
    pub fn set_translator(&self, translator: Option<Arc<dyn TranslatorInterface>>) {
        *self
            .translator
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = translator;
    }

    /// `getAuthenticateHeader($request, $error, $errorDescription,
    /// $exception)`
    /// (<https://datatracker.ietf.org/doc/html/rfc6750#section-3>,
    /// <https://datatracker.ietf.org/doc/html/rfc9728#section-5.1>).
    fn get_authenticate_header(
        &self,
        request: &RequestHandle,
        error: Option<&str>,
        error_description: Option<PhpString>,
        exception: Option<&Error>,
    ) -> Result<PhpString, Throwable> {
        // the challenge of a firewall accepting sender-constrained tokens
        // names the scheme they are presented under, and the constraint adds
        // what a client needs to come back with one (RFC 9449, Section 7.1);
        // a bearer firewall keeps the scheme and the parameters of RFC 6750,
        // Section 3
        let challenge = Challenge::of(self.sender_constraint.as_deref(), exception);
        let data = [
            ("realm", self.realm.as_deref().map(PhpString::from)),
            ("error", error.map(PhpString::from)),
            ("error_description", error_description),
            (
                "resource_metadata",
                resource_metadata(request, self.resource_metadata_uri.as_deref()).map_err(boxed)?,
            ),
        ];

        Ok(challenge_header(
            &challenge.scheme,
            &data,
            &challenge.parameters,
        ))
    }

    /// `getErrorMessage($exception)`.
    fn get_error_message(&self, exception: &Error) -> Result<PhpString, Throwable> {
        let translator = self
            .translator
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let key = exception.message_key();
        let data = exception.message_data();
        match translator {
            Some(translator) => {
                translator.trans(Some(key.as_bytes()), &data, Some("security"), None)
            }
            None => strtr(key.as_bytes(), &data),
        }
        .map_err(|e| security(Error::thrown(e)))
    }
}

/// The 401 response with its challenge.
fn unauthorized(content: Option<&PhpString>, header: &PhpString) -> Result<Response, Throwable> {
    let headers = ResponseHeaderBag::new([
        ("Content-Type", "text/plain"),
        ("WWW-Authenticate", &*header.to_string_lossy()),
    ])
    .map_err(boxed)?;
    Response::new(
        content.map(PhpString::as_bytes),
        Response::HTTP_UNAUTHORIZED,
        headers,
    )
    .map_err(boxed)
}

/// `extractScopes($claims)`
/// (<https://datatracker.ietf.org/doc/html/rfc6749#section-3.3>).
fn extract_scopes(claims: &PhpArray) -> Vec<String> {
    for claim in SCOPE_CLAIMS {
        let scope = match claims.get(&Key::from(claim)) {
            Some(Value::Array(scopes)) => strings(scopes).join(" "),
            Some(Value::String(scope)) => scope.to_string_lossy().into_owned(),
            _ => continue,
        };
        // trim()
        let scope = scope.trim_matches(|c| matches!(c, ' ' | '\n' | '\r' | '\t' | '\x0b' | '\0'));
        if scope.is_empty() {
            continue;
        }

        // preg_split('/\s+/'): only the ends can be empty
        let mut scopes: Vec<String> = Vec::new();
        let last = scope.len();
        let mut at = 0;
        for part in scope.split(is_space) {
            if !part.is_empty() || at == 0 || at == last {
                scopes.push(part.to_owned());
            }
            at += part.len() + 1;
        }
        return unique(scopes);
    }

    Vec::new()
}

impl AuthenticationEntryPointInterface for AccessTokenAuthenticator {
    fn start(
        &self,
        request: &RequestHandle,
        auth_exception: Option<&Error>,
    ) -> Result<Response, Throwable> {
        // RFC 6750, Section 3: the challenge of a request that carries no
        // access token at all holds no error code, as an error code describes
        // a token the client did send. This is the request an RFC 9728 client
        // makes to discover where to get a token from.
        let message = auth_exception
            .map(|e| self.get_error_message(e))
            .transpose()?;
        let header = self.get_authenticate_header(request, None, None, auth_exception)?;
        unauthorized(message.as_ref(), &header)
    }

    fn is_fallback(&self) -> bool {
        true
    }
}

impl AuthenticatorInterface for AccessTokenAuthenticator {
    fn class(&self) -> &str {
        CLASS
    }

    fn as_entry_point(&self) -> Option<&dyn AuthenticationEntryPointInterface> {
        Some(self)
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        let access_token =
            request.with_mut(|r| self.access_token_extractor.extract_access_token(r))?;
        if access_token.is_none() {
            request.with(|r| {
                UnsupportedReasons::add_to(r, || {
                    format!(
                        "the \"{}\" extractor found no access token in the request",
                        self.access_token_extractor.class()
                    )
                });
            });

            return Ok(Some(false));
        }

        Ok(None)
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
        let claims = user_badge.get_attributes().cloned().unwrap_or_default();

        // the token says what it is bound to, the request has to prove
        // possession of it before anything is loaded on its behalf
        if let Some(sender_constraint) = &self.sender_constraint {
            sender_constraint.check(request, &access_token, &claims)?;
        } else if let Some(Value::Array(cnf)) = claims.get(&Key::from("cnf"))
            && cnf.get(&Key::from("jkt")).is_some_and(|jkt| !jkt.is_null())
        {
            return Err(security(Error::new(
                Class::BadCredentials,
                "The access token is bound to a DPoP key and cannot be used as a bearer token (RFC 9449, Section 7.2).",
            )));
        }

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
        let token = abstract_authenticator::create_token(passport, firewall_name)?;
        let scopes = passport
            .badge::<UserBadge>(user_badge::CLASS)
            .and_then(|badge| badge.get_attributes().map(extract_scopes))
            .unwrap_or_default();
        token
            .set_attribute(
                SCOPE_ATTRIBUTE,
                Value::Array(PhpArray::list(scopes.into_iter().map(Value::from))),
            )
            .map_err(security)?;

        Ok(token)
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

        let error_message = self.get_error_message(exception)?;
        let header = self.get_authenticate_header(
            request,
            Some("invalid_token"),
            Some(error_message.clone()),
            Some(exception),
        )?;
        let response = unauthorized(Some(&error_message), &header)?;
        Ok(Some(Handle::new(response)))
    }
}
