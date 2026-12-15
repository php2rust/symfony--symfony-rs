//! Port of Symfony\Component\Security\Http\Firewall\SwitchUserListener.php:
//! allows a user to impersonate another one temporarily (like the Unix su
//! command).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Firewall/SwitchUserListener.php

use std::sync::Arc;

use php_value::{Handle, PhpString, Value};
use psr_log::{ContextValue, LoggerInterface};
use symfony_event_dispatcher::EventDispatcherInterface;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable, from_box};
use symfony_routing::url_generator::ReferenceType;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::authentication::token::{SwitchUserToken, TokenRef};
use symfony_security_core::authorization::AccessDecision;
use symfony_security_core::authorization::access_decision_manager::AccessDecisionManagerInterface;
use symfony_security_core::exception::{Class, Error};
use symfony_security_core::user::user_checker_interface::UserCheckerInterface;
use symfony_security_core::user::user_interface::user_value;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

use crate::event::SwitchUserEvent;
use crate::firewall::firewall_listener_interface::FirewallListenerInterface;
use crate::http_utils::UrlGenerator;
use crate::security_events::SWITCH_USER;

/// `SwitchUserListener::class`.
pub const SWITCH_USER_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\Firewall\\SwitchUserListener";

/// The request attribute `supports()` leaves for `authenticate()`.
const SWITCH_USER_USERNAME: &str = "_switch_user_username";

/// `class SwitchUserListener extends AbstractListener`.
pub struct SwitchUserListener {
    token_storage: Arc<dyn TokenStorageInterface>,
    provider: Arc<dyn UserProviderInterface>,
    user_checker: Arc<dyn UserCheckerInterface>,
    firewall_name: String,
    access_decision_manager: Arc<dyn AccessDecisionManagerInterface>,
    logger: Option<Arc<dyn LoggerInterface>>,
    username_parameter: String,
    role: String,
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    stateless: bool,
    url_generator: Option<Arc<dyn UrlGenerator>>,
    target_route: Option<String>,
}

/// A security-core error as the kernel's throwable.
fn security(e: Error) -> Throwable {
    Arc::new(e)
}

/// `$token instanceof SwitchUserToken ? $token->getOriginalToken() : null`.
fn get_original_token(token: &TokenRef) -> Option<TokenRef> {
    (&**token as &dyn php_value::PhpObject)
        .downcast_ref::<SwitchUserToken>()
        .map(|token| Arc::clone(token.get_original_token()))
}

/// `str_replace('/&', '/?', preg_replace('#[&?]'.$parameter.'=[^&]*#',
/// '', $uri))`: the URI without the switch parameter. The parameter is
/// matched literally.
fn without_parameter(uri: &[u8], parameter: &[u8]) -> Vec<u8> {
    let mut removed = Vec::with_capacity(uri.len());
    let mut i = 0;
    while i < uri.len() {
        let rest = &uri[i + 1..];
        if matches!(uri[i], b'&' | b'?')
            && rest.starts_with(parameter)
            && rest.get(parameter.len()) == Some(&b'=')
        {
            i += 1 + parameter.len() + 1;
            while i < uri.len() && uri[i] != b'&' {
                i += 1;
            }
            continue;
        }
        removed.push(uri[i]);
        i += 1;
    }

    let mut replaced = Vec::with_capacity(removed.len());
    let mut i = 0;
    while i < removed.len() {
        if removed[i..].starts_with(b"/&") {
            replaced.extend_from_slice(b"/?");
            i += 2;
        } else {
            replaced.push(removed[i]);
            i += 1;
        }
    }
    replaced
}

/// `'_'.hash('xxh128', random_bytes(8).$username)`.
fn non_existent_username(username: &str) -> Result<String, Throwable> {
    let mut data = [0_u8; 8].to_vec();
    getrandom::fill(&mut data).map_err(|e| {
        PhpException::new(
            PhpClass::Exception,
            format!("Could not gather sufficient random data: {e}"),
        )
        .throwable()
    })?;
    data.extend_from_slice(username.as_bytes());

    Ok(format!("_{:032x}", twox_hash::XxHash3_128::oneshot(&data)))
}

impl SwitchUserListener {
    /// `SwitchUserListener::EXIT_VALUE`.
    pub const EXIT_VALUE: &'static str = "_exit";

    /// `new SwitchUserListener($tokenStorage, $provider, $userChecker,
    /// $firewallName, $accessDecisionManager)`; the optional arguments
    /// have `with_*()` setters.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an empty firewall name.
    pub fn new(
        token_storage: Arc<dyn TokenStorageInterface>,
        provider: Arc<dyn UserProviderInterface>,
        user_checker: Arc<dyn UserCheckerInterface>,
        firewall_name: &str,
        access_decision_manager: Arc<dyn AccessDecisionManagerInterface>,
    ) -> Result<Self, Throwable> {
        if firewall_name.is_empty() {
            return Err(PhpException::new(
                PhpClass::InvalidArgumentException,
                "$firewallName must not be empty.",
            )
            .throwable());
        }

        Ok(Self {
            token_storage,
            provider,
            user_checker,
            firewall_name: firewall_name.to_owned(),
            access_decision_manager,
            logger: None,
            username_parameter: "_switch_user".to_owned(),
            role: "ROLE_ALLOWED_TO_SWITCH".to_owned(),
            dispatcher: None,
            stateless: false,
            url_generator: None,
            target_route: None,
        })
    }

    /// `$logger`.
    #[must_use]
    pub fn with_logger(mut self, logger: Option<Arc<dyn LoggerInterface>>) -> Self {
        self.logger = logger;
        self
    }

    /// `$usernameParameter` (`_switch_user`).
    #[must_use]
    pub fn with_username_parameter(mut self, username_parameter: &str) -> Self {
        username_parameter.clone_into(&mut self.username_parameter);
        self
    }

    /// `$role` (`ROLE_ALLOWED_TO_SWITCH`).
    #[must_use]
    pub fn with_role(mut self, role: &str) -> Self {
        role.clone_into(&mut self.role);
        self
    }

    /// `$dispatcher`.
    #[must_use]
    pub fn with_dispatcher(
        mut self,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Self {
        self.dispatcher = dispatcher;
        self
    }

    /// `$stateless` (`false`).
    #[must_use]
    pub const fn with_stateless(mut self, stateless: bool) -> Self {
        self.stateless = stateless;
        self
    }

    /// `$urlGenerator` and `$targetRoute`.
    #[must_use]
    pub fn with_target_route(
        mut self,
        url_generator: Option<Arc<dyn UrlGenerator>>,
        target_route: Option<&str>,
    ) -> Self {
        self.url_generator = url_generator;
        self.target_route = target_route.map(str::to_owned);
        self
    }

    /// `attemptSwitchUser($request, $username)`: the new token.
    fn attempt_switch_user(
        &self,
        request: &RequestHandle,
        username: &str,
    ) -> Result<TokenRef, Throwable> {
        let Some(mut token) = self.token_storage.get_token().map_err(security)? else {
            return Err(security(Error::new(
                Class::AuthenticationCredentialsNotFound,
                "Could not find original Token object.",
            )));
        };
        if get_original_token(&token).is_some() {
            if token.get_user_identifier() == username {
                return Ok(token);
            }

            // User already switched, exit before seamlessly switching to
            // another user
            token = self.attempt_exit_user(request)?;
        }

        let current_username = token.get_user_identifier();
        let non_existent_username = non_existent_username(username)?;

        // To protect against user enumeration via timing measurements
        // we always load both successfully and unsuccessfully
        let user = match self.provider.load_user_by_identifier(username) {
            Ok(user) => {
                let _ = self
                    .provider
                    .load_user_by_identifier(&non_existent_username);
                user
            }
            Err(e) if e.is_authentication_exception() => {
                self.provider
                    .load_user_by_identifier(&current_username)
                    .map_err(security)?;
                return Err(security(e));
            }
            Err(e) => return Err(security(e)),
        };

        let mut access_decision = AccessDecision::default();
        let attributes = [Value::from(self.role.as_str())];
        let granted = self
            .access_decision_manager
            .decide(
                &token,
                &attributes,
                &user_value(&user),
                Some(&mut access_decision),
            )
            .map_err(security)?;
        access_decision.is_granted = granted;
        if !granted {
            let mut e = Error::access_denied(access_decision.get_message());
            if let Class::AccessDenied(denied) = &mut e.class {
                denied.attributes = attributes.to_vec();
                denied.access_decision = Some(access_decision);
            }
            return Err(security(e));
        }

        if let Some(logger) = &self.logger {
            logger.info(
                "Attempting to switch to user.",
                vec![(
                    "username".to_owned(),
                    ContextValue::String(username.to_owned()),
                )],
            );
        }

        self.user_checker
            .check_post_auth(&user, Some(&token))
            .map_err(security)?;

        let roles = user.get_roles();
        let request_uri = request
            .with_mut(Request::get_request_uri)
            .map_err(|e| PhpException::new(PhpClass::Exception, e.to_string()).throwable())?;
        let originated_from_uri = PhpString::from(without_parameter(
            request_uri.as_bytes(),
            self.username_parameter.as_bytes(),
        ));

        let mut token = SwitchUserToken::new(
            Arc::clone(&user),
            &self.firewall_name,
            roles,
            token,
            Some(&originated_from_uri.to_string_lossy()),
        )
        .map_err(security)?
        .into_ref();

        if let Some(dispatcher) = &self.dispatcher {
            let target = token.get_user().unwrap_or(user);
            let mut switch_event =
                SwitchUserEvent::new(request.clone(), target, Some(Arc::clone(&token)));
            dispatcher
                .dispatch(&mut switch_event, Some(SWITCH_USER))
                .map_err(from_box)?;
            // use the token from the event in case any listeners have
            // replaced it.
            if let Some(replaced) = switch_event.get_token() {
                token = Arc::clone(replaced);
            }
        }

        Ok(token)
    }

    /// `attemptExitUser($request)`: the original token, back in storage.
    fn attempt_exit_user(&self, request: &RequestHandle) -> Result<TokenRef, Throwable> {
        let original = self
            .token_storage
            .get_token()
            .map_err(security)?
            .and_then(|current| get_original_token(&current));
        let Some(mut original) = original else {
            return Err(security(Error::new(
                Class::AuthenticationCredentialsNotFound,
                "Could not find original Token object.",
            )));
        };

        if let Some(dispatcher) = &self.dispatcher
            && let Some(user) = original.get_user()
        {
            let user = self.provider.refresh_user(&user).map_err(security)?;
            original.set_user(Arc::clone(&user)).map_err(security)?;
            let mut switch_event =
                SwitchUserEvent::new(request.clone(), user, Some(Arc::clone(&original)));
            dispatcher
                .dispatch(&mut switch_event, Some(SWITCH_USER))
                .map_err(from_box)?;
            if let Some(token) = switch_event.get_token() {
                original = Arc::clone(token);
            }
        }

        self.token_storage
            .set_token(Some(Arc::clone(&original)))
            .map_err(security)?;

        Ok(original)
    }
}

/// `null === $username || '' === $username`.
fn is_empty(username: &Value) -> bool {
    username.is_null() || username.identical(&Value::from(""))
}

/// An http-foundation error as the kernel's throwable.
fn boxed(e: impl std::error::Error + Send + Sync + 'static) -> Throwable {
    Arc::new(e)
}

impl FirewallListenerInterface for SwitchUserListener {
    fn class(&self) -> &'static str {
        SWITCH_USER_LISTENER
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        request.with_mut(|r: &mut Request| {
            let parameter = self.username_parameter.as_str();
            // usernames can be falsy
            let mut username = r.query().get(parameter, Value::Null).map_err(boxed)?;
            if username.is_null() {
                let method = r.get_method().map_err(boxed)?;
                if !matches!(method.as_bytes(), b"GET" | b"HEAD") {
                    username = r.request().get(parameter, Value::Null).map_err(boxed)?;
                }
            }

            if is_empty(&username) {
                username = r
                    .headers()
                    .get(parameter, None)
                    .map_or(Value::Null, Value::String);
            }

            // if it's still "empty", nothing to do.
            if is_empty(&username) {
                return Ok(Some(false));
            }

            r.attributes_mut().set(SWITCH_USER_USERNAME, username);

            Ok(Some(true))
        })
    }

    /// Handles the switch to another user: a `\LogicException` if
    /// switching to a user failed.
    fn authenticate(&self, event: &mut RequestEvent) -> Result<(), Throwable> {
        let request = event.get_request().clone();
        let username = request.with_mut(|r: &mut Request| {
            let username = r.attributes().get(SWITCH_USER_USERNAME, Value::Null);
            r.attributes_mut().remove(SWITCH_USER_USERNAME);
            username
        });

        if self.token_storage.get_token().map_err(security)?.is_none() {
            return Err(security(Error::new(
                Class::AuthenticationCredentialsNotFound,
                "Could not find original Token object.",
            )));
        }

        let is_exit = username.identical(&Value::from(Self::EXIT_VALUE));
        if is_exit {
            self.attempt_exit_user(&request)?;
        } else {
            let username = username
                .to_php_string()
                .map_or_default(|username| username.to_string_lossy().into_owned());
            match self.attempt_switch_user(&request, &username) {
                Ok(token) => self
                    .token_storage
                    .set_token(Some(token))
                    .map_err(security)?,
                Err(e) => {
                    // Generate 403 in any conditions to prevent user
                    // enumeration vulnerabilities
                    if let Some(e) = e.downcast_ref::<Error>()
                        && e.is_authentication_exception()
                    {
                        return Err(security(
                            Error::access_denied(format!("Switch User failed: {}", e.message))
                                .with_previous(e.clone()),
                        ));
                    }
                    return Err(e);
                }
            }
        }

        if !self.stateless {
            let target = request.with_mut(|r: &mut Request| -> Result<PhpString, Throwable> {
                r.query_mut().remove(&self.username_parameter);
                let query =
                    php_value::url::http_build_query(r.query().all(), b"&").unwrap_or_default();
                r.server_mut()
                    .set("QUERY_STRING", Value::String(PhpString::from(query)));

                match (&self.url_generator, &self.target_route) {
                    (Some(generator), Some(route)) if !route.is_empty() && !is_exit => generator
                        .generate(
                            route.as_bytes(),
                            php_value::PhpArray::new(),
                            ReferenceType::AbsolutePath,
                        )
                        .map_err(boxed),
                    _ => r.get_uri().map_err(boxed),
                }
            })?;

            let response =
                RedirectResponse::new(target, 302, Vec::<(&str, &str)>::new()).map_err(boxed)?;
            let response: Response = response.into();
            event.set_response(Handle::new(response));
        }

        Ok(())
    }
}
