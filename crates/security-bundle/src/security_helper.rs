//! Port of Symfony\Bundle\SecurityBundle\Security.php: the helper class for
//! commonly-needed security tasks (`security.helper`).
//!
//! The services come from the container as PHP values, as upstream reads
//! them: each one is read back as the Rust object it holds.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Security.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::serialize::serialize;
use psr_container::ContainerInterface;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_event_dispatcher::dependency_injection::dispatcher_of;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::services::arc_of;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::authentication::token::token_interface::token_value;
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::authorization::authorization_checker::authorization_checker_of;
use symfony_security_core::authorization::{
    AuthorizationChecker, AuthorizationCheckerInterface, GuestAuthorizationCheckerInterface,
    UserAuthorizationCheckerInterface,
};
use symfony_security_core::exception::Class;
use symfony_security_core::user::UserRef;
use symfony_security_core::user::user_checker_interface::UserCheckerInterface;
use symfony_security_csrf::CsrfToken;
use symfony_security_csrf::values::token_manager_of;
use symfony_security_http::authentication::authenticator_manager::{
    AuthenticatorInterface, AuthenticatorManagerInterface, AuthenticatorObject,
    UserAuthenticatorInterface,
};
use symfony_security_http::authenticator::passport::badge::BadgeRef;
use symfony_security_http::event::LogoutEvent;
use symfony_security_http::parameter_bag_utils;

use crate::security::firewall_config::FirewallConfig;
use crate::security::firewall_map::FirewallMap;
use crate::services::object::ServiceObject;
use crate::services::token_storage_of;

/// `AuthenticatorInterface::class`.
const AUTHENTICATOR_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\AuthenticatorInterface";

/// What a service of the container is, when it is not what the helper
/// needs.
fn not_a(id: &str, what: &str) -> Throwable {
    Arc::new(Error::php(
        "TypeError",
        format!("The \"{id}\" service is not a {what}."),
    ))
}

fn logic(message: impl Into<String>) -> Throwable {
    Arc::new(Error::new(Class::Logic, message))
}

fn security(e: Error) -> Throwable {
    Arc::new(e)
}

/// `security.user_authorization_checker`: a user authorization checker
/// service, or the authorization checker that is also one.
fn user_authorization_checker_of(value: &Value) -> Option<UserChecker> {
    if let Some(checker) = ServiceObject::<dyn UserAuthorizationCheckerInterface>::of(value) {
        return Some(UserChecker::User(checker));
    }
    ServiceObject::<dyn GuestAuthorizationCheckerInterface>::of(value)
        .or_else(|| {
            ServiceObject::<AuthorizationChecker>::of(value)
                .map(|checker| checker as Arc<dyn GuestAuthorizationCheckerInterface>)
        })
        .map(UserChecker::Guest)
}

/// What the `security.user_authorization_checker` service is.
enum UserChecker {
    /// It checks for a user only.
    User(Arc<dyn UserAuthorizationCheckerInterface>),
    /// It checks for a user or a guest.
    Guest(Arc<dyn GuestAuthorizationCheckerInterface>),
}

impl UserChecker {
    /// `isGrantedForUser($user, $attribute, $subject, $accessDecision)`.
    fn is_granted_for_user(
        &self,
        user: Option<&UserRef>,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        match (self, user) {
            (Self::Guest(checker), user) => {
                checker.is_granted_for_user_or_guest(user, attribute, subject, access_decision)
            }
            (Self::User(checker), Some(user)) => {
                checker.is_granted_for_user(user, attribute, subject, access_decision)
            }
            (Self::User(_), None) => Err(Error::php(
                "TypeError",
                "isGrantedForUser(): Argument #1 ($user) must be of type Symfony\\Component\\Security\\Core\\User\\UserInterface, null given",
            )),
        }
    }
}

/// A firewall's authenticator manager, as the user authenticator it is.
pub(crate) fn user_authenticator_of(value: &Value) -> Option<Arc<dyn UserAuthenticatorInterface>> {
    if let Some(authenticator) = ServiceObject::<dyn UserAuthenticatorInterface>::of(value) {
        return Some(authenticator);
    }
    ServiceObject::<dyn AuthenticatorManagerInterface>::of(value)
        .and_then(AuthenticatorManagerInterface::user_authenticator)
}

/// `class Security implements AuthorizationCheckerInterface,
/// GuestAuthorizationCheckerInterface`.
pub struct Security {
    container: Arc<dyn ContainerInterface>,
    authenticators: Vec<(String, Arc<ServiceLocator>)>,
}

impl std::fmt::Debug for Security {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Security")
            .field(
                "authenticators",
                &self
                    .authenticators
                    .iter()
                    .map(|(firewall, _)| firewall)
                    .collect::<Vec<_>>(),
            )
            .finish_non_exhaustive()
    }
}

impl Security {
    /// `new Security($container, $authenticators)`: the authenticators
    /// of each firewall, by firewall name.
    pub fn new(
        container: Arc<dyn ContainerInterface>,
        authenticators: Vec<(String, Arc<ServiceLocator>)>,
    ) -> Self {
        Self {
            container,
            authenticators,
        }
    }

    /// `$this->container->get($id)`.
    fn service(&self, id: &str) -> Result<Value, Throwable> {
        self.container.get(id.as_bytes())
    }

    /// A service locator of the container.
    fn locator(&self, id: &str) -> Result<Arc<ServiceLocator>, Throwable> {
        arc_of::<ServiceLocator>(&self.service(id)?).ok_or_else(|| not_a(id, "service locator"))
    }

    fn token_storage(&self) -> Result<Arc<dyn TokenStorageInterface>, Throwable> {
        let id = "security.token_storage";
        token_storage_of(&self.service(id)?).ok_or_else(|| not_a(id, "token storage"))
    }

    fn firewall_map(&self) -> Result<Arc<FirewallMap>, Throwable> {
        let id = "security.firewall.map";
        ServiceObject::<FirewallMap>::of(&self.service(id)?)
            .ok_or_else(|| not_a(id, "firewall map"))
    }

    /// `getUser()`.
    ///
    /// # Errors
    ///
    /// What the container or the token storage throws.
    pub fn get_user(&self) -> Result<Option<UserRef>, Throwable> {
        Ok(self.get_token()?.and_then(|token| token.get_user()))
    }

    /// `isGranted($attributes, $subject, $accessDecision)`: checks the
    /// attributes against the current authentication token and the
    /// subject.
    ///
    /// # Errors
    ///
    /// What the container or the authorization checker throws.
    pub fn is_granted_with(
        &self,
        attributes: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Throwable> {
        let id = "security.authorization_checker";
        let service = self.service(id)?;
        let checker = ServiceObject::<dyn AuthorizationCheckerInterface>::of(&service)
            .or_else(|| authorization_checker_of(&service))
            .ok_or_else(|| not_a(id, "authorization checker"))?;
        checker
            .is_granted(attributes, subject, access_decision)
            .map_err(security)
    }

    /// `getAccessDecision($attributes, $subject)`.
    ///
    /// # Errors
    ///
    /// What [`Self::is_granted_with`] throws.
    pub fn get_access_decision(
        &self,
        attributes: &Value,
        subject: &Value,
    ) -> Result<AccessDecision, Throwable> {
        let mut access_decision = AccessDecision::default();
        self.is_granted_with(attributes, subject, Some(&mut access_decision))?;

        Ok(access_decision)
    }

    /// `isGrantedForUser($user, $attribute, $subject, $accessDecision)`:
    /// checks the attribute against the user, logged in or not.
    ///
    /// # Errors
    ///
    /// What the container or the checker throws.
    pub fn is_granted_for_user_with<'a>(
        &self,
        user: impl Into<Option<&'a UserRef>>,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Throwable> {
        let id = "security.user_authorization_checker";
        let checker = user_authorization_checker_of(&self.service(id)?)
            .ok_or_else(|| not_a(id, "user authorization checker"))?;
        checker
            .is_granted_for_user(user.into(), attribute, subject, access_decision)
            .map_err(security)
    }

    /// `getAccessDecisionForUser($user, $attributes, $subject)`.
    ///
    /// # Errors
    ///
    /// What [`Self::is_granted_for_user_with`] throws.
    pub fn get_access_decision_for_user<'a>(
        &self,
        user: impl Into<Option<&'a UserRef>>,
        attributes: &Value,
        subject: &Value,
    ) -> Result<AccessDecision, Throwable> {
        let mut access_decision = AccessDecision::default();
        self.is_granted_for_user_with(user, attributes, subject, Some(&mut access_decision))?;

        Ok(access_decision)
    }

    /// `getToken()`.
    ///
    /// # Errors
    ///
    /// What the container or the token storage throws.
    pub fn get_token(&self) -> Result<Option<TokenRef>, Throwable> {
        self.token_storage()?.get_token().map_err(security)
    }

    /// `getFirewallConfig($request)`.
    ///
    /// # Errors
    ///
    /// What the container or the firewall map throws.
    pub fn get_firewall_config(
        &self,
        request: &RequestHandle,
    ) -> Result<Option<Arc<FirewallConfig>>, Throwable> {
        self.firewall_map()?.get_firewall_config(request)
    }

    /// `login($user, $authenticatorName, $firewallName, $badges,
    /// $attributes)`: authenticates the user with the authenticator (a
    /// name such as `form_login`, or a service id; required only when the
    /// firewall has several) of the firewall (required only when the
    /// current route is not behind one). Returns the authenticator's
    /// success response, if any.
    ///
    /// # Errors
    ///
    /// A `LogicException` without a request, a firewall or a single
    /// authenticator; what the user checker or the authenticator throws.
    pub fn login(
        &self,
        user: &UserRef,
        authenticator_name: Option<&str>,
        firewall_name: Option<&str>,
        badges: Vec<BadgeRef>,
        attributes: php2rs_compatibility_tools::value::PhpArray,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let request = RequestStackObject::stack(&self.service("request_stack")?)
            .and_then(|stack| stack.get_current_request())
            .ok_or_else(|| logic("Unable to login without a request context."))?;

        let current_firewall_config = self.get_firewall_config(&request)?;

        let firewall_name = match firewall_name.filter(|name| !name.is_empty() && *name != "0") {
            Some(name) => name.to_owned(),
            None => current_firewall_config
                .as_ref()
                .map(|config| config.get_name().to_owned())
                .filter(|name| !name.is_empty() && name != "0")
                .ok_or_else(|| {
                    logic("Unable to login as the current route is not covered by any firewall.")
                })?,
        };

        let authenticator = self.get_authenticator(authenticator_name, &firewall_name)?;

        let id = "security.user_checker_locator";
        let user_checker = ServiceObject::<dyn UserCheckerInterface>::of(
            &self
                .locator(id)?
                .get(&firewall_name)
                .map_err(|e| Arc::new(e) as Throwable)?,
        )
        .ok_or_else(|| not_a(id, "user checker locator"))?;
        user_checker.check_pre_auth(user).map_err(security)?;

        if let Some(current) = &current_firewall_config
            && firewall_name != current.get_name()
            && let Some(target) = self.get_named_firewall_config(&firewall_name)?
            && let Some(target_context) = target.get_context()
            && Some(target_context) != current.get_context()
        {
            // The current token was not read from the session of the target firewall, so it must not keep the login from migrating that session
            self.token_storage()?.set_token(None).map_err(security)?;
        }

        let id = "security.authenticator.managers_locator";
        let user_authenticator = user_authenticator_of(
            &self
                .locator(id)?
                .get(&firewall_name)
                .map_err(|e| Arc::new(e) as Throwable)?,
        )
        .ok_or_else(|| not_a(id, "user authenticator locator"))?;
        let response = user_authenticator.authenticate_user(
            Arc::clone(user),
            &authenticator,
            &request,
            badges,
            attributes,
        )?;

        if let Some(current) = &current_firewall_config
            && firewall_name != current.get_name()
        {
            self.persist_token_in_target_firewall(&request, &firewall_name)?;
        }

        Ok(response)
    }

    /// `persistTokenInTargetFirewall($request, $firewallName)`: stores the
    /// new token under the target firewall's session key, and keeps the
    /// current firewall's `ContextListener` from writing a token of
    /// another firewall in its own session key.
    fn persist_token_in_target_firewall(
        &self,
        request: &RequestHandle,
        firewall_name: &str,
    ) -> Result<(), Throwable> {
        let Some(token) = self.get_token()? else {
            return Ok(());
        };

        let Some(target_config) = self.get_named_firewall_config(firewall_name)? else {
            return Ok(());
        };
        if target_config.is_stateless() {
            return Ok(());
        }

        let Some(session) = get_session_for_write(request) else {
            return Ok(());
        };

        session
            .set(
                &format!(
                    "_security_{}",
                    target_config.get_context().unwrap_or_default()
                ),
                Value::String(serialize(&token_value(&token))),
            )
            .map_err(|e| Arc::new(e) as Throwable)?;

        request.with_mut(|r| r.attributes_mut().remove("_security_firewall_run"));

        Ok(())
    }

    /// `getNamedFirewallConfig($firewallName)`.
    fn get_named_firewall_config(
        &self,
        firewall_name: &str,
    ) -> Result<Option<Arc<FirewallConfig>>, Throwable> {
        let id = "security.firewall_config_locator";
        if !self.container.has(id.as_bytes()) {
            return Ok(None);
        }

        let locator = self.locator(id)?;

        if !locator.has(firewall_name) {
            return Ok(None);
        }
        let config = locator
            .get(firewall_name)
            .map_err(|e| Arc::new(e) as Throwable)?;
        ServiceObject::<FirewallConfig>::of(&config)
            .map(Some)
            .ok_or_else(|| not_a(id, "firewall config locator"))
    }

    /// `logout($validateCsrfToken)`: logs the current user out with a
    /// `LogoutEvent`, after checking the request's CSRF token as the
    /// firewall's `logout` listener would when asked to. Returns the
    /// event's response, if any.
    ///
    /// # Errors
    ///
    /// A `LogicException` without a request, a logged-in user, a firewall
    /// or (when asked to check it) CSRF protection; a `LogoutException`
    /// for an invalid CSRF token; what a listener throws.
    pub fn logout(&self, validate_csrf_token: bool) -> Result<Option<ResponseHandle>, Throwable> {
        let request = RequestStackObject::stack(&self.service("request_stack")?)
            .and_then(|stack| stack.get_main_request())
            .ok_or_else(|| logic("Unable to logout without a request context."))?;

        let token_storage = self.token_storage()?;

        let token = token_storage
            .get_token()
            .map_err(security)?
            .filter(|token| token.get_user().is_some())
            .ok_or_else(|| logic("Unable to logout as there is no logged-in user."))?;

        let firewall_config = self
            .firewall_map()?
            .get_firewall_config(&request)?
            .ok_or_else(|| logic("Unable to logout as the request is not behind a firewall."))?;

        if validate_csrf_token {
            self.check_csrf_token(&request, &firewall_config)?;
        }

        let mut logout_event = LogoutEvent::new(request, Some(token));
        let id = "security.firewall.event_dispatcher_locator";
        let dispatcher = dispatcher_of(
            &self
                .locator(id)?
                .get(firewall_config.get_name())
                .map_err(|e| Arc::new(e) as Throwable)?,
        )
        .ok_or_else(|| not_a(id, "event dispatcher locator"))?;
        dispatcher.dispatch(&mut logout_event, None)?;

        token_storage.set_token(None).map_err(security)?;

        Ok(logout_event.get_response().cloned())
    }

    /// The CSRF check of [`Self::logout`].
    fn check_csrf_token(
        &self,
        request: &RequestHandle,
        firewall_config: &FirewallConfig,
    ) -> Result<(), Throwable> {
        let id = "security.csrf.token_manager";
        let logout_config = firewall_config
            .get_logout()
            .filter(|config| !config.is_empty() && self.container.has(id.as_bytes()))
            .ok_or_else(|| {
                logic(format!(
                    "Unable to logout with CSRF token validation. Either make sure that CSRF protection is enabled and \"logout\" is configured on the \"{}\" firewall, or bypass CSRF token validation explicitly by passing false to the $validateCsrfToken argument of this method.",
                    firewall_config.get_name()
                ))
            })?;
        let config_string = |key: &str| {
            logout_config
                .get(&php2rs_compatibility_tools::value::Key::from(key))
                .and_then(Value::to_php_string)
                .map_or_default(|value| value.to_string_lossy().into_owned())
        };
        let csrf_parameter = config_string("csrf_parameter");
        let parameters = php2rs_compatibility_tools::value::PhpArray::new();
        let csrf_token = request.with_mut(|r| {
            parameter_bag_utils::get_request_parameter_value(r, &csrf_parameter, &parameters)
        })?;
        let valid = match &csrf_token {
            Value::String(value) => {
                let manager = token_manager_of(&self.service(id)?)
                    .ok_or_else(|| not_a(id, "CSRF token manager"))?;
                manager
                    .is_token_valid(&CsrfToken::new(
                        config_string("csrf_token_id"),
                        Some(&value.to_string_lossy()),
                    ))
                    .map_err(|e| Arc::new(e) as Throwable)?
            }
            _ => false,
        };
        if !valid {
            return Err(security(Error::new(Class::Logout, "Invalid CSRF token.")));
        }

        Ok(())
    }

    /// `getAuthenticator($authenticatorName, $firewallName)`.
    fn get_authenticator(
        &self,
        authenticator_name: Option<&str>,
        firewall_name: &str,
    ) -> Result<Arc<dyn AuthenticatorInterface>, Throwable> {
        let Some((_, firewall_authenticator_locator)) = self
            .authenticators
            .iter()
            .find(|(firewall, _)| firewall == firewall_name)
        else {
            return Err(logic(format!(
                "No authenticators found for firewall \"{firewall_name}\"."
            )));
        };

        let get = |id: &str| -> Result<Arc<dyn AuthenticatorInterface>, Throwable> {
            let value = firewall_authenticator_locator
                .get(id)
                .map_err(|e| Arc::new(e) as Throwable)?;
            AuthenticatorObject::of(&value).ok_or_else(|| {
                Arc::new(Error::php(
                    "TypeError",
                    format!("The \"{id}\" authenticator is not a {AUTHENTICATOR_INTERFACE}."),
                )) as Throwable
            })
        };

        let Some(authenticator_name) = authenticator_name.filter(|n| !n.is_empty() && *n != "0")
        else {
            let remember_me = format!("security.authenticator.remember_me.{firewall_name}");
            let authenticator_ids: Vec<String> = firewall_authenticator_locator
                .get_provided_services()
                .into_iter()
                .map(|(id, _)| id)
                .filter(|id| *id != remember_me)
                .collect();
            return match authenticator_ids.as_slice() {
                [] => Err(logic(format!(
                    "No authenticator was found for the firewall \"{firewall_name}\"."
                ))),
                [id] => get(id),
                _ => Err(logic(format!(
                    "Too many authenticators were found for the current firewall \"{firewall_name}\". You must provide an instance of \"{AUTHENTICATOR_INTERFACE}\" to login programmatically. The available authenticators for the firewall \"{firewall_name}\" are \"{}\".",
                    authenticator_ids.join("\" ,\"")
                ))),
            };
        };

        if firewall_authenticator_locator.has(authenticator_name) {
            return get(authenticator_name);
        }

        let authenticator_id =
            format!("security.authenticator.{authenticator_name}.{firewall_name}");

        if !firewall_authenticator_locator.has(&authenticator_id) {
            return Err(logic(format!(
                "Unable to find an authenticator named \"{authenticator_name}\" for the firewall \"{firewall_name}\". Available authenticators: \"{}\".",
                firewall_authenticator_locator
                    .get_provided_services()
                    .into_iter()
                    .map(|(id, _)| id)
                    .collect::<Vec<_>>()
                    .join("\", \"")
            )));
        }

        get(&authenticator_id)
    }
}

/// `getSessionForWrite($request)`: `None` without a session.
fn get_session_for_write(request: &RequestHandle) -> Option<Arc<dyn SessionInterface>> {
    request.with_mut(Request::get_session).ok()
}

impl AuthorizationCheckerInterface for Security {
    fn is_granted(
        &self,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        self.is_granted_with(attribute, subject, access_decision)
            .map_err(|e| Error::php("RuntimeException", e.to_string()))
    }

    fn as_user_checker(&self) -> Option<&dyn UserAuthorizationCheckerInterface> {
        Some(self)
    }

    fn as_guest_checker(&self) -> Option<&dyn GuestAuthorizationCheckerInterface> {
        Some(self)
    }

    fn debug_type(&self) -> &'static str {
        "Symfony\\Bundle\\SecurityBundle\\Security"
    }
}

impl UserAuthorizationCheckerInterface for Security {
    fn is_granted_for_user(
        &self,
        user: &UserRef,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        self.is_granted_for_user_with(user, attribute, subject, access_decision)
            .map_err(|e| Error::php("RuntimeException", e.to_string()))
    }
}

impl GuestAuthorizationCheckerInterface for Security {
    fn is_granted_for_user_or_guest(
        &self,
        user: Option<&UserRef>,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        self.is_granted_for_user_with(user, attribute, subject, access_decision)
            .map_err(|e| Error::php("RuntimeException", e.to_string()))
    }
}
