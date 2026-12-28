//! Port of Symfony\Bundle\SecurityBundle\DataCollector\SecurityDataCollector.php:
//! the token, roles, voters, decisions and firewall of a request, for the
//! profiler.
//!
//! The data is PHP's array (`$this->data`): the getters give the values
//! of that array, which `lateCollect()` turns into a `Data` (as
//! `cloneVar()` does). [`SecurityDataCollector::get_listeners`] and
//! [`SecurityDataCollector::get_authenticators`] give the Rust types, which
//! a collector read back from a storage does not have; the templates read
//! the array. There, a passport's badge has only its class and whether it
//! is resolved.
//!
//! The voters and the decision log have their final form in the data at
//! once: upstream keeps the voter objects until `lateCollect()`.
//!
//! The access decision manager is a [`TraceableAccessDecisions`] (the
//! `instanceof TraceableAccessDecisionManager` branch): pass `None` for a
//! manager that is not traceable. The firewall config is read only from
//! the bundle's [`FirewallMap`] (`instanceof FirewallMap`). PHP lets an
//! exception of the token storage or of the firewall map leave
//! `collect()`: the profiler's `try_collect_handle()` gives it back;
//! `collect()`, which cannot fail, stops collecting there.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DataCollector/SecurityDataCollector.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::url::parse_url;
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value, php_array};
use symfony_http_foundation::cookie::{Cookie, Options};
use symfony_http_foundation::header_bag::ClearCookie;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::data_collector::{
    DataCollector, DataCollectorInterface, LateDataCollectorInterface,
};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::ProfiledCollector;
use symfony_http_kernel::template_getters;
use symfony_http_kernel::throwable_object::throwable_value;
use symfony_routing::request_context::RequestContext;
use symfony_security_core::authentication::token::storage::token_storage::TokenStorageInterface;
use symfony_security_core::authentication::token::switch_user_token::SwitchUserToken;
use symfony_security_core::authentication::token::token_interface::token_value;
use symfony_security_core::authorization::TraceableAccessDecisionManager;
use symfony_security_core::authorization::traceable_access_decision_manager::DecisionLog;
use symfony_security_core::authorization::voter::voter_interface::VoterInterface;
use symfony_security_core::dumper::{MermaidDirection, MermaidDumper};
use symfony_security_core::role::RoleHierarchyInterface;
use symfony_security_core::user::user_interface::user_value;
use symfony_security_http::authenticator::debug::traceable_authenticator::TraceableAuthenticatorInfo;
use symfony_security_http::authenticator::passport::Passport;
use symfony_security_http::event::TokenDeauthenticatedEvent;
use symfony_security_http::impersonate::ImpersonateUrlGenerator;
use symfony_security_http::logout::LogoutUrlGenerator;
use symfony_security_http::util::UrlForm;
use symfony_var_dumper::Data;
use symfony_var_dumper::caster::class_stub;

use crate::debug::TraceableFirewallListener;
use crate::debug::wrapped_lazy_listener::ListenerInfo;
use crate::event_listener::firewall_listener::Map;
use crate::security::FirewallConfig;

/// `ResponseHeaderBag::class`.
const RESPONSE_HEADER_BAG: &str = "Symfony\\Component\\HttpFoundation\\ResponseHeaderBag";
/// `Passport::class`.
const PASSPORT: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Passport";
/// `SelfValidatingPassport::class`.
const SELF_VALIDATING_PASSPORT: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\SelfValidatingPassport";

/// What the collector reads of a `TraceableAccessDecisionManager`.
pub trait TraceableAccessDecisions: Send + Sync {
    /// `getStrategy()`.
    fn get_strategy(&self) -> String;

    /// `getVoters()`.
    fn get_voters(&self) -> Vec<Arc<dyn VoterInterface>>;

    /// `getDecisionLog()`.
    fn get_decision_log(&self) -> Vec<DecisionLog>;
}

impl TraceableAccessDecisions for TraceableAccessDecisionManager {
    fn get_strategy(&self) -> String {
        Self::get_strategy(self)
    }

    fn get_voters(&self) -> Vec<Arc<dyn VoterInterface>> {
        Self::get_voters(self)
    }

    fn get_decision_log(&self) -> Vec<DecisionLog> {
        Self::get_decision_log(self)
    }
}

/// `new ClassStub($class)`.
fn class_stub(class: &str) -> Value {
    class_stub::new(class).to_value()
}

/// `?float`.
fn seconds(value: Option<f64>) -> Value {
    value.map_or(Value::Null, Value::Float)
}

/// A `Response` as PHP's object.
fn response_object(response: &ResponseHandle) -> Value {
    response.with(|response| {
        let protected = |name: &str| Key::from_bytes(format!("\0*\0{name}").as_bytes());
        let string =
            |value: Option<&PhpString>| value.map_or(Value::Null, |v| Value::String(v.clone()));
        let headers = response
            .headers()
            .all()
            .iter()
            .map(|(name, values)| {
                let values = values
                    .iter()
                    .map(|value| value.clone().map_or(Value::Null, Value::String));
                (name.clone(), Value::Array(PhpArray::list(values)))
            })
            .collect::<PhpArray>();
        let mut bag = PhpArray::new();
        bag.insert(protected("headers"), Value::Array(headers));
        let mut properties = PhpArray::new();
        properties.insert(
            "headers",
            Value::new_object(GenericObject::new(RESPONSE_HEADER_BAG, bag)),
        );
        properties.insert(protected("content"), string(response.get_content()));
        properties.insert(
            protected("version"),
            string(Some(response.get_protocol_version())),
        );
        properties.insert(
            protected("statusCode"),
            Value::Int(response.get_status_code()),
        );
        properties.insert(
            protected("statusText"),
            string(Some(response.status_text())),
        );
        properties.insert(protected("charset"), string(response.get_charset()));
        Value::new_object(GenericObject::new(response.class(), properties))
    })
}

/// A `Passport` as PHP's object. A badge has its class and whether it is
/// resolved, never the credentials it checks.
fn passport_object(passport: &Passport) -> Value {
    let class = if passport.is_self_validating() {
        SELF_VALIDATING_PASSPORT
    } else {
        PASSPORT
    };
    let badges = passport
        .get_badges()
        .iter()
        .map(|(name, badge)| {
            let badge =
                GenericObject::new(badge.class(), php_array!["resolved" => badge.is_resolved()]);
            (Key::from(name.as_str()), Value::new_object(badge))
        })
        .collect::<PhpArray>();
    let mut properties = PhpArray::new();
    if let Some(user) = passport.loaded_user() {
        properties.insert(Key::from_bytes(b"\0*\0user"), user_value(user));
    }
    for (name, value) in [
        ("badges", badges),
        ("attributes", passport.get_attributes().clone()),
    ] {
        properties.insert(
            Key::from_bytes(format!("\0{PASSPORT}\0{name}").as_bytes()),
            Value::Array(value),
        );
    }
    Value::new_object(GenericObject::new(class, properties))
}

/// `WrappedLazyListener::getInfo()`.
fn listener_value(info: &ListenerInfo) -> Value {
    Value::Array(php_array![
        "response" => info.response.as_ref().map_or(Value::Null, response_object),
        "time" => seconds(info.time),
        "stub" => class_stub(&info.stub),
    ])
}

/// `TraceableAuthenticator::getInfo()`.
fn authenticator_value(info: &TraceableAuthenticatorInfo) -> Value {
    let badges = info.badges.iter().map(|(class, resolved)| {
        Value::Array(php_array![
            "stub" => class_stub(class),
            "resolved" => *resolved,
        ])
    });
    Value::Array(php_array![
        "supports" => info.supports.map_or(Value::Null, Value::Bool),
        "passport" => info.passport.as_ref().map_or(Value::Null, passport_object),
        "duration" => seconds(info.duration),
        "stub" => class_stub(&info.stub),
        "authenticated" => info.authenticated.map_or(Value::Null, Value::Bool),
        "badges" => PhpArray::list(badges),
        "exception" => info.exception.as_ref().map_or(Value::Null, |exception| {
            throwable_value(&(Arc::new(exception.clone()) as Throwable))
        }),
    ])
}

fn string_list(values: &[String]) -> Value {
    Value::Array(PhpArray::list(
        values.iter().map(|v| Value::from(v.as_str())),
    ))
}

fn optional(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Value::from)
}

/// `final class SecurityDataCollector extends DataCollector implements
/// LateDataCollectorInterface`.
#[derive(Clone)]
pub struct SecurityDataCollector {
    base: DataCollector,
    token_storage: Option<Arc<dyn TokenStorageInterface>>,
    role_hierarchy: Option<Arc<dyn RoleHierarchyInterface>>,
    logout_url_generator: Option<Arc<LogoutUrlGenerator>>,
    access_decision_manager: Option<Arc<dyn TraceableAccessDecisions>>,
    firewall_map: Option<Map>,
    firewall: Option<Arc<TraceableFirewallListener>>,
    /// `$this->data['listeners']`.
    listeners: Vec<ListenerInfo>,
    /// `$this->data['authenticators']`.
    authenticators: Vec<TraceableAuthenticatorInfo>,
    impersonate_url_generator: Option<Arc<ImpersonateUrlGenerator>>,
    mermaid_dumper: MermaidDumper,
    url_matcher: Option<Arc<dyn LinkMatcher>>,
    csrf_field_attr: PhpArray,
    /// `$this->deauthentication`.
    deauthentication: Option<PhpArray>,
}

/// What the collector uses of the `UrlMatcherInterface` (the router): the
/// request context, and whether a path has a route.
pub trait LinkMatcher: Send + Sync {
    /// `getContext()`: its current values.
    fn get_context(&self) -> RequestContext;

    /// `setContext($context)`.
    fn set_context(&self, context: RequestContext);

    /// `match($pathinfo)`: `false` for an exception of the Routing
    /// component.
    ///
    /// # Errors
    ///
    /// Any other exception that the matcher throws.
    fn match_path(&self, path_info: &[u8]) -> Result<bool, Throwable>;
}

impl std::fmt::Debug for SecurityDataCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecurityDataCollector")
            .field("data", &self.base.data)
            .finish_non_exhaustive()
    }
}

impl SecurityDataCollector {
    /// `SecurityDataCollector::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\SecurityBundle\\DataCollector\\SecurityDataCollector";

    /// `new SecurityDataCollector($tokenStorage, $roleHierarchy,
    /// $logoutUrlGenerator, $accessDecisionManager, $firewallMap,
    /// $firewall)`; the other parameters have a method each.
    pub fn new(
        token_storage: Option<Arc<dyn TokenStorageInterface>>,
        role_hierarchy: Option<Arc<dyn RoleHierarchyInterface>>,
        logout_url_generator: Option<Arc<LogoutUrlGenerator>>,
        access_decision_manager: Option<Arc<dyn TraceableAccessDecisions>>,
        firewall_map: Option<Map>,
        firewall: Option<Arc<TraceableFirewallListener>>,
    ) -> Self {
        Self {
            base: DataCollector::new(),
            token_storage,
            role_hierarchy,
            logout_url_generator,
            access_decision_manager,
            firewall_map,
            firewall,
            listeners: Vec::new(),
            authenticators: Vec::new(),
            impersonate_url_generator: None,
            mermaid_dumper: MermaidDumper::new(),
            url_matcher: None,
            csrf_field_attr: PhpArray::new(),
            deauthentication: None,
        }
    }

    /// `$impersonateUrlGenerator`.
    #[must_use]
    pub fn with_impersonate_url_generator(
        mut self,
        impersonate_url_generator: Option<Arc<ImpersonateUrlGenerator>>,
    ) -> Self {
        self.impersonate_url_generator = impersonate_url_generator;
        self
    }

    /// `$urlMatcher` and `$csrfFieldAttr`.
    #[must_use]
    pub fn with_url_matcher(
        mut self,
        url_matcher: Option<Arc<dyn LinkMatcher>>,
        csrf_field_attr: PhpArray,
    ) -> Self {
        self.url_matcher = url_matcher;
        self.csrf_field_attr = csrf_field_attr;
        self
    }

    /// `collectDeauthentication($event)`.
    pub fn collect_deauthentication(&mut self, event: &TokenDeauthenticatedEvent) {
        self.deauthentication = Some(php_array![
            "reason" => optional(event.get_reason()),
            "providers" => string_list(event.get_provider_classes()),
            "user" => Value::from(event.get_original_token().get_user_identifier()),
        ]);
    }

    /// A collector read back from a profile (`__unserialize($data)`): its
    /// data, without the services it collected from.
    #[must_use]
    pub fn unserialized(data: &PhpArray) -> Self {
        let mut collector = Self::new(None, None, None, None, None, None);
        collector.base.unserialize(data);
        collector
    }

    /// The data of a collector that has no token.
    fn without_token(&self, enabled: bool) -> PhpArray {
        let mut data = PhpArray::new();
        data.insert("enabled", Value::Bool(enabled));
        data.insert("authenticated", Value::Bool(false));
        data.insert("impersonated", Value::Bool(false));
        data.insert("impersonator_user", Value::Null);
        data.insert("impersonation_exit_path", Value::Null);
        data.insert("impersonation_exit_form", Value::Null);
        data.insert("token", Value::Null);
        data.insert("token_class", Value::Null);
        data.insert("logout_url", Value::Null);
        data.insert("logout_form", Value::Null);
        data.insert("user", Value::from(""));
        data.insert("roles", Value::Array(PhpArray::new()));
        data.insert("inherited_roles", Value::Array(PhpArray::new()));
        data.insert(
            "supports_role_hierarchy",
            Value::Bool(self.role_hierarchy.is_some()),
        );
        data
    }

    /// The data of the token; `lazy_firewall_pending` keeps it from being
    /// read.
    fn token_data(&self, lazy_firewall_pending: bool) -> Result<PhpArray, Throwable> {
        let Some(token_storage) = &self.token_storage else {
            return Ok(self.without_token(false));
        };
        if lazy_firewall_pending {
            return Ok(self.without_token(true));
        }
        let Some(token) = token_storage
            .get_token()
            .map_err(|e| Arc::new(e) as Throwable)?
        else {
            return Ok(self.without_token(true));
        };

        let mut inherited_roles: Vec<String> = Vec::new();
        let assigned_roles = token.get_role_names();

        let impersonator_user = (&*token as &dyn php2rs_compatibility_tools::value::PhpObject)
            .downcast_ref::<SwitchUserToken>()
            .map(|token| token.get_original_token().get_user_identifier());

        if let Some(role_hierarchy) = &self.role_hierarchy {
            for role in role_hierarchy.get_reachable_role_names(&assigned_roles) {
                // in_array() and array_unique()
                if !assigned_roles.contains(&role) && !inherited_roles.contains(&role) {
                    inherited_roles.push(role);
                }
            }
        }

        let mut logout_url = Value::Null;
        let mut logout_form = Value::Null;
        if let Some(generator) = &self.logout_url_generator
            && let Some(firewall_name) = token.firewall_name()
        {
            // fail silently when the logout URL cannot be generated
            if let Ok(url) = generator.get_logout_path(Some(&firewall_name)) {
                logout_url = Value::String(url.clone());
                if let Ok(form) = generator
                    .get_logout_form(Some(&firewall_name))
                    .and_then(|form| self.form_if_only_post_is_allowed(url.as_bytes(), &form))
                {
                    logout_form = form;
                }
            }
        }

        let mut data = PhpArray::new();
        data.insert("enabled", Value::Bool(true));
        data.insert("authenticated", Value::Bool(token.get_user().is_some()));
        data.insert("impersonated", Value::Bool(impersonator_user.is_some()));
        data.insert("impersonator_user", optional(impersonator_user.as_deref()));
        data.insert("impersonation_exit_path", Value::Null);
        data.insert("impersonation_exit_form", Value::Null);
        data.insert("token", token_value(&token));
        data.insert("token_class", Value::from(token.class()));
        data.insert("logout_url", logout_url);
        data.insert("logout_form", logout_form);
        data.insert("user", Value::from(token.get_user_identifier()));
        data.insert("roles", string_list(&assigned_roles));
        data.insert("inherited_roles", string_list(&inherited_roles));
        data.insert(
            "supports_role_hierarchy",
            Value::Bool(self.role_hierarchy.is_some()),
        );
        Ok(data)
    }

    fn decision_log_value(log: &DecisionLog) -> Value {
        let mut entry = PhpArray::new();
        entry.insert(
            "attributes",
            Value::Array(PhpArray::list(log.attributes.iter().cloned())),
        );
        entry.insert("object", log.object.clone());
        if let Some(result) = log.result {
            entry.insert("result", Value::Bool(result));
        }
        let details = log.voter_details.iter().map(|detail| {
            let mut voter = PhpArray::new();
            voter.insert("class", class_stub(&detail.voter.name()));
            // Only displayed for unanimous strategy
            voter.insert(
                "attributes",
                Value::Array(PhpArray::list(detail.attributes.iter().cloned())),
            );
            voter.insert("vote", Value::Int(i64::from(detail.vote)));
            voter.insert("reasons", string_list(&detail.reasons));
            Value::Array(voter)
        });
        entry.insert("voter_details", Value::Array(PhpArray::list(details)));
        Value::Array(entry)
    }

    fn collect_decisions(&self, data: &mut PhpArray) {
        // collect voters and access decision manager information
        if let Some(manager) = &self.access_decision_manager {
            data.insert("voter_strategy", Value::from(manager.get_strategy()));
            let voters = manager.get_voters().into_iter().map(|voter| {
                let voter = voter.decorated_voter().unwrap_or(&voter);
                class_stub(&voter.name())
            });
            data.insert("voters", Value::Array(PhpArray::list(voters)));

            // collect voter details
            let decision_log = manager
                .get_decision_log()
                .into_iter()
                .map(|log| Self::decision_log_value(&log));
            data.insert(
                "access_decision_log",
                Value::Array(PhpArray::list(decision_log)),
            );
        } else {
            data.insert("access_decision_log", Value::Array(PhpArray::new()));
            data.insert("voter_strategy", Value::from("unknown"));
            data.insert("voters", Value::Array(PhpArray::new()));
        }
    }

    fn collect_firewall(data: &mut PhpArray, config: &FirewallConfig) {
        let mut firewall = PhpArray::new();
        firewall.insert("name", Value::from(config.get_name()));
        firewall.insert("request_matcher", optional(config.get_request_matcher()));
        firewall.insert(
            "security_enabled",
            Value::Bool(config.is_security_enabled()),
        );
        firewall.insert("stateless", Value::Bool(config.is_stateless()));
        firewall.insert("provider", optional(config.get_provider()));
        firewall.insert("context", optional(config.get_context()));
        firewall.insert("entry_point", optional(config.get_entry_point()));
        firewall.insert(
            "access_denied_handler",
            optional(config.get_access_denied_handler()),
        );
        firewall.insert(
            "access_denied_url",
            optional(config.get_access_denied_url()),
        );
        firewall.insert("user_checker", Value::from(config.get_user_checker()));
        firewall.insert("authenticators", string_list(config.get_authenticators()));
        data.insert("firewall", Value::Array(firewall));
    }

    /// The path and the form that exit the impersonation: nothing when
    /// they cannot be generated.
    fn collect_impersonation_exit(&self, data: &mut PhpArray) {
        let Some(generator) = &self.impersonate_url_generator else {
            return;
        };
        let Ok(path) = generator.generate_exit_path(None) else {
            return;
        };
        data.insert("impersonation_exit_path", Value::String(path.clone()));
        if let Ok(form) = generator
            .generate_exit_form(None)
            .and_then(|form| self.form_if_only_post_is_allowed(&path, &form))
        {
            data.insert("impersonation_exit_form", form);
        }
    }

    /// `getFormIfOnlyPostIsAllowed($url, $form)`: keeps the form only when
    /// the router rejects a GET request to the link and accepts a POST
    /// request to the form action, so that the toolbar keeps using the
    /// link everywhere else.
    fn form_if_only_post_is_allowed(&self, url: &[u8], form: &UrlForm) -> Result<Value, Throwable> {
        let Some(matcher) = &self.url_matcher else {
            return Ok(Value::Null);
        };
        if form.action.is_empty()
            || Self::matches(&**matcher, url, "GET")?
            || !Self::matches(&**matcher, form.action.as_bytes(), "POST")?
        {
            return Ok(Value::Null);
        }
        let mut array = form.to_array();
        let attributes = if form.csrf_field.is_some() {
            self.csrf_field_attr.clone()
        } else {
            PhpArray::new()
        };
        array.insert("csrf_field_attr", Value::Array(attributes));
        Ok(Value::Array(array))
    }

    /// `matches($url, $method)`.
    fn matches(matcher: &dyn LinkMatcher, url: &[u8], method: &str) -> Result<bool, Throwable> {
        let original_context = matcher.get_context();
        let mut context = original_context.clone();
        context.set_method(method);

        // `false` has no parts, as PHP's `parse_url()` of a component
        let parts = parse_url(url).unwrap_or_default();
        // the generator returns an absolute or network path when the route
        // requires another host or scheme
        if let Some(host) = &parts.host {
            if let Some(scheme) = &parts.scheme {
                context.set_scheme(scheme);
            }
            context.set_host(host);
        }

        let mut path_info = parts
            .path
            .as_deref()
            .filter(|path| !path.is_empty() && *path != b"0")
            .unwrap_or(b"/");
        let base_url = context.base_url().clone();
        if !base_url.is_empty() {
            let Some(rest) = path_info
                .strip_prefix(base_url.as_bytes())
                .filter(|rest| rest.is_empty() || rest.starts_with(b"/"))
            else {
                return Ok(false);
            };
            path_info = if rest.is_empty() || rest == b"0" {
                b"/"
            } else {
                rest
            };
        }

        context
            .set_path_info(path_info)
            .set_query_string(Some(parts.query.as_deref().unwrap_or_default()));
        matcher.set_context(context);
        let is_match = matcher.match_path(path_info);
        matcher.set_context(original_context);
        is_match
    }

    /// The profile token cookies of a stateful firewall.
    fn collect_profile_tokens(
        data: &mut PhpArray,
        request: &RequestHandle,
        response: &mut Response,
    ) {
        let Some(Value::Array(firewall)) = data.get(&Key::from("firewall")) else {
            return;
        };
        let stateful = firewall
            .get(&Key::from("stateless"))
            .is_some_and(|stateless| !stateless.is_truthy());
        if !stateful {
            return;
        }
        let name = firewall
            .get(&Key::from("name"))
            .and_then(|v| php2rs_compatibility_tools::value::ops::to_string(v).ok())
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let auth_cookie_name = format!("{name}_auth_profile_token");
        let deauth_cookie_name = format!("{name}_deauth_profile_token");
        let profile_token = response.headers().get("X-Debug-Token", None);

        let (auth, deauth) = request.with(|r| {
            (
                r.cookies()
                    .get(&auth_cookie_name, Value::Null)
                    .unwrap_or(Value::Null),
                r.cookies()
                    .get(&deauth_cookie_name, Value::Null)
                    .unwrap_or(Value::Null),
            )
        });
        let auth_set = auth.is_truthy();
        let deauth_set = deauth.is_truthy();
        data.insert("auth_profile_token", auth);
        data.insert("deauth_profile_token", deauth);

        let authenticated = data
            .get(&Key::from("authenticated"))
            .is_some_and(Value::is_truthy);
        let cookie = |cookie_name: &str| {
            Cookie::new(
                cookie_name,
                Options {
                    value: profile_token.clone(),
                    ..Options::default()
                },
            )
        };
        if authenticated && !auth_set {
            if let Ok(cookie) = cookie(&auth_cookie_name) {
                response.headers_mut().set_cookie(cookie);
            }
            data.insert("deauth_profile_token", Value::Null);
            let _ = response.headers_mut().clear_cookie(
                &deauth_cookie_name,
                Some("/"),
                None,
                ClearCookie::default(),
            );
        } else if !authenticated && !deauth_set {
            if let Ok(cookie) = cookie(&deauth_cookie_name) {
                response.headers_mut().set_cookie(cookie);
            }
            data.insert("auth_profile_token", Value::Null);
            let _ = response.headers_mut().clear_cookie(
                &auth_cookie_name,
                Some("/"),
                None,
                ClearCookie::default(),
            );
        }
    }

    /// `collect($request, $response, $exception)`.
    fn collect_request(
        &mut self,
        request: &RequestHandle,
        response: &mut Response,
    ) -> Result<(), Throwable> {
        let firewall_config = match &self.firewall_map {
            Some(Map::Bundle(map)) => map.get_firewall_config(request)?,
            _ => None,
        };

        // triggering a lazy firewall can use the session, which a stateless request forbids
        let lazy_firewall_pending = firewall_config
            .as_ref()
            .is_some_and(|config| config.is_security_enabled() && !config.is_stateless())
            && request.with(|r| {
                r.attributes()
                    .get_boolean("_stateless", false)
                    .is_ok_and(|stateless| stateless)
                    && !r.attributes().has("_security_firewall_run")
            });

        let mut data = self.token_data(lazy_firewall_pending)?;
        self.collect_decisions(&mut data);

        // collect firewall context information
        data.insert("firewall", Value::Null);
        if let Some(config) = &firewall_config {
            Self::collect_firewall(&mut data, config);
            let impersonated = data
                .get(&Key::from("impersonated"))
                .is_some_and(Value::is_truthy);
            if impersonated && config.get_switch_user().is_some() {
                self.collect_impersonation_exit(&mut data);
            }
        }

        // collect firewall listeners information
        self.listeners = self
            .firewall
            .as_ref()
            .map_or_default(|firewall| firewall.get_wrapped_listeners());
        self.authenticators = self
            .firewall
            .as_ref()
            .map_or_default(|firewall| firewall.get_authenticators_info());

        data.insert(
            "listeners",
            Value::Array(PhpArray::list(self.listeners.iter().map(listener_value))),
        );
        data.insert(
            "authenticators",
            Value::Array(PhpArray::list(
                self.authenticators.iter().map(authenticator_value),
            )),
        );

        // kept until reset(), which runs before the next main request: sub-requests of the
        // same request must report it too, the main profile is not always collected first
        data.insert(
            "deauthentication",
            self.deauthentication
                .clone()
                .map_or(Value::Null, Value::Array),
        );

        if !self.listeners.is_empty() && !lazy_firewall_pending {
            Self::collect_profile_tokens(&mut data, request, response);
        }

        self.base.data = Value::Array(data);
        Ok(())
    }

    /// `$this->data[$name]`, of the array or of its `Data`.
    fn field(&self, name: &str) -> Value {
        let key = Key::from(name);
        match &self.base.data {
            Value::Array(data) => data.get(&key).cloned().unwrap_or(Value::Null),
            value => Data::from_value(value).map_or(Value::Null, |data| data.get(&key)),
        }
    }

    fn flag(&self, name: &str) -> bool {
        self.field(name).is_truthy()
    }

    fn optional_string(&self, name: &str) -> Option<String> {
        match self.field(name) {
            Value::Null => None,
            value => php2rs_compatibility_tools::value::ops::to_string(&value)
                .ok()
                .map(|s| s.to_string_lossy().into_owned()),
        }
    }

    /// `isEnabled()`.
    pub fn is_enabled(&self) -> bool {
        self.flag("enabled")
    }

    /// `getUser()`.
    pub fn get_user(&self) -> String {
        self.optional_string("user").unwrap_or_default()
    }

    /// `getRoles()`: an array, or its `Data` after `lateCollect()`.
    pub fn get_roles(&self) -> Value {
        self.field("roles")
    }

    /// `getInheritedRoles()`.
    pub fn get_inherited_roles(&self) -> Value {
        self.field("inherited_roles")
    }

    /// `supportsRoleHierarchy()`.
    pub fn supports_role_hierarchy(&self) -> bool {
        self.flag("supports_role_hierarchy")
    }

    /// `isAuthenticated()`.
    pub fn is_authenticated(&self) -> bool {
        self.flag("authenticated")
    }

    /// `isImpersonated()`.
    pub fn is_impersonated(&self) -> bool {
        self.flag("impersonated")
    }

    /// `getImpersonatorUser()`.
    pub fn get_impersonator_user(&self) -> Option<String> {
        self.optional_string("impersonator_user")
    }

    /// `getImpersonationExitPath()`.
    pub fn get_impersonation_exit_path(&self) -> Option<String> {
        self.optional_string("impersonation_exit_path")
    }

    /// `getImpersonationExitForm()`: the form exiting the impersonation
    /// when its path accepts POST but not GET requests.
    pub fn get_impersonation_exit_form(&self) -> Option<PhpArray> {
        self.get_form("impersonation_exit_form")
    }

    /// `getTokenClass()`: the class, its `Data` after `lateCollect()`, or
    /// `null`.
    pub fn get_token_class(&self) -> Value {
        self.field("token_class")
    }

    /// `getToken()`.
    pub fn get_token(&self) -> Value {
        self.field("token")
    }

    /// `getLogoutUrl()`.
    pub fn get_logout_url(&self) -> Option<String> {
        self.optional_string("logout_url")
    }

    /// `getLogoutForm()`: the logout form when the logout path accepts
    /// POST but not GET requests.
    pub fn get_logout_form(&self) -> Option<PhpArray> {
        self.get_form("logout_form")
    }

    /// `getForm($key)`: the profile stores the form as a `Data` object;
    /// the template gets scalar attribute values.
    fn get_form(&self, key: &str) -> Option<PhpArray> {
        let form = self.field(key);
        let form = match Data::from_value(&form) {
            Some(data) => data.get_value(true),
            None => form,
        };
        match form {
            Value::Array(form) => Some(form),
            _ => None,
        }
    }

    /// `getDeauthentication()`: why the user was deauthenticated, if
    /// applicable.
    pub fn get_deauthentication(&self) -> Value {
        self.field("deauthentication")
    }

    /// `getRolesDiagram()`.
    pub fn get_roles_diagram(&self) -> Option<String> {
        self.optional_string("roles_diagram")
    }

    /// `getVoters()`: the `ClassStub` of each voter, or their `Data`.
    pub fn get_voters(&self) -> Value {
        self.field("voters")
    }

    /// `getVoterStrategy()`.
    pub fn get_voter_strategy(&self) -> String {
        self.optional_string("voter_strategy").unwrap_or_default()
    }

    /// `getAccessDecisionLog()`.
    pub fn get_access_decision_log(&self) -> Value {
        self.field("access_decision_log")
    }

    /// `getFirewall()`.
    pub fn get_firewall(&self) -> Value {
        self.field("firewall")
    }

    /// `getListeners()`.
    pub fn get_listeners(&self) -> &[ListenerInfo] {
        &self.listeners
    }

    /// `getAuthenticators()`.
    pub fn get_authenticators(&self) -> &[TraceableAuthenticatorInfo] {
        &self.authenticators
    }

    /// `getAuthProfileToken()`.
    pub fn get_auth_profile_token(&self) -> Value {
        self.field("auth_profile_token")
    }

    /// `getDeauthProfileToken()`.
    pub fn get_deauth_profile_token(&self) -> Value {
        self.field("deauth_profile_token")
    }
}

impl DataCollectorInterface for SecurityDataCollector {
    fn collect(&mut self, request: &Request, response: &Response, _exception: Option<&Throwable>) {
        let mut response = response.clone();
        let _ = self.collect_request(&Handle::new(request.clone()), &mut response);
    }

    fn collect_response(
        &mut self,
        request: &Request,
        response: &mut Response,
        _exception: Option<&Throwable>,
    ) {
        let _ = self.collect_request(&Handle::new(request.clone()), response);
    }

    fn collect_handle(
        &mut self,
        request: &RequestHandle,
        response: &mut Response,
        _exception: Option<&Throwable>,
    ) {
        let _ = self.collect_request(request, response);
    }

    fn try_collect_handle(
        &mut self,
        request: &RequestHandle,
        response: &mut Response,
        _exception: Option<&Throwable>,
    ) -> Result<(), Throwable> {
        self.collect_request(request, response)
    }

    fn get_name(&self) -> String {
        "security".to_owned()
    }

    fn reset(&mut self) {
        self.base.data = Value::Array(PhpArray::new());
        self.listeners.clear();
        self.authenticators.clear();
        self.deauthentication = None;
    }
}

impl LateDataCollectorInterface for SecurityDataCollector {
    fn late_collect(&mut self) {
        let Value::Array(mut data) = self.base.data.clone() else {
            return;
        };
        if let Some(Value::String(class)) = data.get(&Key::from("token_class")).cloned() {
            data.insert("token_class", class_stub(&class.to_string_lossy()));
        }
        if !data.contains_key(&Key::from("voters")) {
            data.insert("voters", Value::Array(PhpArray::new()));
        }
        if let Some(role_hierarchy) = &self.role_hierarchy {
            let diagram = self
                .mermaid_dumper
                .dump(&**role_hierarchy, MermaidDirection::default());
            data.insert("roles_diagram", Value::from(diagram));
        }
        let data = Value::Array(data);
        self.base.data = self.base.clone_var(&data).to_value();
    }
}

impl ProfiledCollector for SecurityDataCollector {
    fn class(&self) -> &str {
        Self::CLASS
    }

    template_getters! { self, _arguments;
        "isEnabled" => Value::Bool(self.is_enabled()),
        "getUser" => Value::from(self.get_user()),
        "getRoles" => self.get_roles(),
        "getInheritedRoles" => self.get_inherited_roles(),
        "supportsRoleHierarchy" => Value::Bool(self.supports_role_hierarchy()),
        "isAuthenticated" => Value::Bool(self.is_authenticated()),
        "isImpersonated" => Value::Bool(self.is_impersonated()),
        "getImpersonatorUser" => optional(self.get_impersonator_user().as_deref()),
        "getImpersonationExitPath" => optional(self.get_impersonation_exit_path().as_deref()),
        "getImpersonationExitForm" => self.get_impersonation_exit_form().map_or(Value::Null, Value::Array),
        "getLogoutForm" => self.get_logout_form().map_or(Value::Null, Value::Array),
        "getDeauthentication" => self.get_deauthentication(),
        "getRolesDiagram" => optional(self.get_roles_diagram().as_deref()),
        "getTokenClass" => self.get_token_class(),
        "getToken" => self.get_token(),
        "getLogoutUrl" => optional(self.get_logout_url().as_deref()),
        "getVoters" => self.get_voters(),
        "getVoterStrategy" => Value::from(self.get_voter_strategy()),
        "getAccessDecisionLog" => self.get_access_decision_log(),
        "getFirewall" => self.get_firewall(),
        "getListeners" => self.field("listeners"),
        "getAuthenticators" => self.field("authenticators"),
        "getAuthProfileToken" => self.get_auth_profile_token(),
        "getDeauthProfileToken" => self.get_deauth_profile_token(),
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn late_collect(&mut self) -> bool {
        LateDataCollectorInterface::late_collect(self);
        true
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
