//! Port of Symfony\Component\Security\Http\Firewall\SwitchUserListener.php:
//! allows a user to impersonate another one temporarily (like the Unix su
//! command).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Firewall/SwitchUserListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value};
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
use symfony_security_csrf::{CsrfToken, CsrfTokenManagerRef};

use crate::attribute::FirewallListenerOrder;
use crate::event::SwitchUserEvent;
use crate::firewall::authenticator_manager_listener::AUTHENTICATOR_MANAGER_LISTENER;
use crate::firewall::firewall_listener_interface::FirewallListenerInterface;
use crate::http_utils::{HttpUtils, UrlGenerator};
use crate::parameter_bag_utils;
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
    http_utils: Option<Arc<HttpUtils>>,
    path: Option<String>,
    csrf_token_manager: Option<CsrfTokenManagerRef>,
    csrf_parameter: String,
    csrf_token_id: String,
}

/// A security-core error as the kernel's throwable.
fn security(e: Error) -> Throwable {
    Arc::new(e)
}

/// `$token instanceof SwitchUserToken ? $token->getOriginalToken() : null`.
fn get_original_token(token: &TokenRef) -> Option<TokenRef> {
    (&**token as &dyn php2rs_compatibility_tools::value::PhpObject)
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
            http_utils: None,
            path: None,
            csrf_token_manager: None,
            csrf_parameter: "_csrf_token".to_owned(),
            csrf_token_id: "switch_user".to_owned(),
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

    /// `$httpUtils` and `$path`: a dedicated endpoint for the switch, a
    /// path or a route name.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for a path without an `HttpUtils`.
    pub fn with_path(
        mut self,
        http_utils: Option<Arc<HttpUtils>>,
        path: Option<&str>,
    ) -> Result<Self, Throwable> {
        if path.is_some() && http_utils.is_none() {
            return Err(PhpException::new(
                PhpClass::InvalidArgumentException,
                "A \"Symfony\\Component\\Security\\Http\\HttpUtils\" instance must be provided when the \"path\" option is set.",
            )
            .throwable());
        }

        self.http_utils = http_utils;
        self.path = path.map(str::to_owned);
        Ok(self)
    }

    /// `$csrfTokenManager`, `$csrfParameter` (`_csrf_token`) and
    /// `$csrfTokenId` (`switch_user`).
    #[must_use]
    pub fn with_csrf(
        mut self,
        csrf_token_manager: Option<CsrfTokenManagerRef>,
        csrf_parameter: &str,
        csrf_token_id: &str,
    ) -> Self {
        self.csrf_token_manager = csrf_token_manager;
        csrf_parameter.clone_into(&mut self.csrf_parameter);
        csrf_token_id.clone_into(&mut self.csrf_token_id);
        self
    }

    /// `$path` with its `$httpUtils`.
    fn dedicated_path(&self) -> Option<(&HttpUtils, &str)> {
        Some((self.http_utils.as_deref()?, self.path.as_deref()?))
    }

    /// The CSRF check of `authenticate()`.
    fn check_csrf_token(&self, request: &RequestHandle) -> Result<(), Throwable> {
        let Some(manager) = &self.csrf_token_manager else {
            return Ok(());
        };

        let csrf_token = request.with_mut(|r| {
            parameter_bag_utils::get_request_parameter_value(
                r,
                &self.csrf_parameter,
                &PhpArray::new(),
            )
        })?;
        let valid = match &csrf_token {
            Value::String(value) => manager
                .is_token_valid(&CsrfToken::new(
                    &self.csrf_token_id,
                    Some(&value.to_string_lossy()),
                ))
                .map_err(|e| security(Error::php("RuntimeException", e.to_string())))?,
            _ => false,
        };
        if !valid {
            return Err(security(Error::access_denied("Invalid CSRF token.")));
        }

        Ok(())
    }

    /// `$this->urlGenerator && $this->targetRoute && self::EXIT_VALUE !==
    /// $username ? $this->urlGenerator->generate($this->targetRoute) :
    /// null`.
    fn target_route_url(&self, is_exit: bool) -> Result<Option<PhpString>, Throwable> {
        match (&self.url_generator, &self.target_route) {
            (Some(generator), Some(route)) if !matches!(route.as_str(), "" | "0") && !is_exit => {
                generator
                    .generate(
                        route.as_bytes(),
                        PhpArray::new(),
                        ReferenceType::AbsolutePath,
                    )
                    .map(Some)
                    .map_err(boxed)
            }
            _ => Ok(None),
        }
    }

    /// The redirection after the switch.
    fn redirect(&self, request: &RequestHandle, is_exit: bool) -> Result<Response, Throwable> {
        if let Some((http_utils, _)) = self.dedicated_path() {
            // on a dedicated endpoint there is no "current page" to return
            // to, so resolve an explicit target: submitted path, then
            // target_route, then "/"
            let target_path = request.with_mut(|r| {
                parameter_bag_utils::get_request_parameter_value(
                    r,
                    "_target_path",
                    &PhpArray::new(),
                )
            })?;
            let target_url = match target_path {
                Value::String(url) if url.as_bytes().starts_with(b"/") => url,
                _ => self
                    .target_route_url(is_exit)?
                    .unwrap_or_else(|| PhpString::from("/")),
            };

            return request
                .with_mut(|r| {
                    let target_url = absolute_target_url(r, target_url)?;
                    http_utils.create_redirect_response(r, target_url.as_bytes(), 302)
                })
                .map(Response::from);
        }

        request
            .with_mut(|r| {
                r.query_mut().remove(&self.username_parameter);

                if self.csrf_token_manager.is_some() {
                    // keep the token out of the address bar, the history, the
                    // logs and the Referer of the landing page
                    r.query_mut().remove(&self.csrf_parameter);
                }

                let query =
                    php2rs_compatibility_tools::value::url::http_build_query(r.query().all(), b"&")
                        .unwrap_or_default();
                r.server_mut()
                    .set("QUERY_STRING", Value::String(PhpString::from(query)));

                match self.target_route_url(is_exit)? {
                    Some(url) => Ok(url),
                    None => r.get_uri().map_err(boxed),
                }
            })
            .and_then(|target| {
                RedirectResponse::new(target, 302, Vec::<(&str, &str)>::new()).map_err(boxed)
            })
            .map(Response::from)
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

    fn order(&self) -> FirewallListenerOrder {
        FirewallListenerOrder::after([AUTHENTICATOR_MANAGER_LISTENER])
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        request.with_mut(|r: &mut Request| {
            let parameter = self.username_parameter.as_str();
            if let Some((http_utils, path)) = self.dedicated_path() {
                // when scoped to a dedicated path, the parameter carries the
                // target identity but no longer triggers the listener on
                // every request
                if !http_utils.check_request_path(r, path.as_bytes())? {
                    return Ok(Some(false));
                }

                let username = parameter_bag_utils::get_request_parameter_value(
                    r,
                    parameter,
                    &PhpArray::new(),
                )?;
                if !matches!(&username, Value::String(name) if !name.as_bytes().is_empty()) {
                    return Ok(Some(false));
                }

                r.attributes_mut().set(SWITCH_USER_USERNAME, username);

                return Ok(Some(true));
            }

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

        self.check_csrf_token(&request)?;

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
            let response = self.redirect(&request, is_exit)?;
            event.set_response(Handle::new(response));
        }

        Ok(())
    }
}

/// The target URL with the scheme and the host when it starts with the base
/// URL: the URL generators already add the base URL, which `HttpUtils` adds
/// to paths.
fn absolute_target_url(
    request: &mut Request,
    target_url: PhpString,
) -> Result<PhpString, Throwable> {
    let base_url = request.get_base_url().map_err(boxed)?;
    let has_base_url = !base_url.is_empty()
        && target_url
            .as_bytes()
            .strip_prefix(base_url.as_bytes())
            .is_some_and(|rest| matches!(rest.first(), None | Some(b'/' | b'?' | b'#')));
    if !has_base_url {
        return Ok(target_url);
    }

    let host = request.get_scheme_and_http_host().map_err(boxed)?;
    Ok(PhpString::from(
        [host.as_bytes(), target_url.as_bytes()].concat(),
    ))
}
