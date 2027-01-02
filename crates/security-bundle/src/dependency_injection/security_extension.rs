//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\SecurityExtension.php:
//! the `security` extension, which loads the service files and builds the
//! firewalls, user providers, password hashers and access control.
//!
//! What upstream asks PHP: `ContainerBuilder::willBeAvailable()` and
//! `class_exists()` look the class up in the container's class registry.
//! Libsodium and the `PASSWORD_ARGON2*` constants are available, as in
//! the oracle's PHP (and in symfony-password-hasher).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/SecurityExtension.php

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use symfony_config::definition::ConfigurationInterface;
use symfony_config::loader::LoaderInterface;
use symfony_config::{Class as ConfigClass, Error as ConfigError, FileLocator};
use symfony_dependency_injection::argument::{IteratorArgument, ServiceClosureArgument};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::compiler::ServiceLocatorTagPass;
use symfony_dependency_injection::container_builder::{EnvFormat, will_be_available};
use symfony_dependency_injection::extension::extension_trait::with_shared;
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};
use symfony_dependency_injection::loader::{
    PhpFileLoader, SharedContainer, from_config_error, lock,
};
use symfony_dependency_injection::{
    Alias, ContainerBuilder, Definition, Error, ErrorKind, Reference, Result,
};
use symfony_security_http::authentication::ExposeSecurityLevel;

use super::main_configuration::{self, MainConfiguration};
use super::security::access_token::oidc_token_handler_factory::JOSE_ALGORITHM;
use super::security::factory::AuthenticatorFactoryInterface;
use super::security::factory::authenticator_factory_interface::Authenticators;
use super::security::user_provider::UserProviderFactoryInterface;
use crate::resources::config::{CONFIG_DIR, php_files};
use crate::security::test_browser_access_token_authenticator::CLASS as TEST_BROWSER_AUTHENTICATOR;

/// `SecurityExtension::class`.
pub const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\SecurityExtension";

const LOGOUT_URL_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension";
const EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage";
const PASSWORD_HASHER_EXTENSION: &str =
    "Symfony\\Component\\Form\\Extension\\PasswordHasher\\PasswordHasherExtension";
const APPLICATION: &str = "Symfony\\Component\\Console\\Application";
const CONTAINER_LOADER: &str = "Symfony\\Component\\Routing\\Loader\\ContainerLoader";
const VOTER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\VoterInterface";
const USER_PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\UserProviderInterface";
const USER_CHECKER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\UserCheckerInterface";
const CHAIN_USER_PROVIDER: &str = "Symfony\\Component\\Security\\Core\\User\\ChainUserProvider";
const CHAIN_USER_CHECKER: &str = "Symfony\\Component\\Security\\Core\\User\\ChainUserChecker";
const EVENT_DISPATCHER: &str = "Symfony\\Component\\EventDispatcher\\EventDispatcher";
const LOGOUT_EVENT: &str = "Symfony\\Component\\Security\\Http\\Event\\LogoutEvent";
const TOKEN_DEAUTHENTICATED_EVENT: &str =
    "Symfony\\Component\\Security\\Http\\Event\\TokenDeauthenticatedEvent";
/// The authenticators that never create a remember-me cookie.
const AUTHENTICATORS_WITHOUT_REMEMBER_ME: &[&str] = &[
    "access_token",
    "http_basic",
    "http_basic_ldap",
    "login_throttling",
    "oidc_login",
    "remember_me",
    "remote_user",
    "x509",
];
const CHECK_REFRESHED_USER_EVENT: &str =
    "Symfony\\Component\\Security\\Http\\Event\\CheckRefreshedUserEvent";
const PASSWORD_AUTHENTICATED_USER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\PasswordAuthenticatedUserInterface";
const IN_MEMORY_USER: &str = "Symfony\\Component\\Security\\Core\\User\\InMemoryUser";
const IS_GRANTED: &str = "Symfony\\Component\\Security\\Http\\Attribute\\IsGranted";
const CHECK_PASSPORT_EVENT: &str = "Symfony\\Component\\Security\\Http\\Event\\CheckPassportEvent";
const TRACEABLE_AUTHENTICATOR_MANAGER_LISTENER: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\Debug\\TraceableAuthenticatorManagerListener";
const TRACEABLE_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Debug\\TraceableAuthenticator";
const PASSWORD_HASHER_INTERFACE: &str =
    "Symfony\\Component\\PasswordHasher\\PasswordHasherInterface";
const PLAINTEXT_PASSWORD_HASHER: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\PlaintextPasswordHasher";
const PBKDF2_PASSWORD_HASHER: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\Pbkdf2PasswordHasher";
const NATIVE_PASSWORD_HASHER: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\NativePasswordHasher";
const SODIUM_PASSWORD_HASHER: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\SodiumPasswordHasher";
const EXPRESSION: &str = "Symfony\\Component\\ExpressionLanguage\\Expression";
const CHAIN_REQUEST_MATCHER: &str = "Symfony\\Component\\HttpFoundation\\ChainRequestMatcher";
const METHOD_REQUEST_MATCHER: &str =
    "Symfony\\Component\\HttpFoundation\\RequestMatcher\\MethodRequestMatcher";
const PATH_REQUEST_MATCHER: &str =
    "Symfony\\Component\\HttpFoundation\\RequestMatcher\\PathRequestMatcher";
const HOST_REQUEST_MATCHER: &str =
    "Symfony\\Component\\HttpFoundation\\RequestMatcher\\HostRequestMatcher";
const IPS_REQUEST_MATCHER: &str =
    "Symfony\\Component\\HttpFoundation\\RequestMatcher\\IpsRequestMatcher";
const ATTRIBUTES_REQUEST_MATCHER: &str =
    "Symfony\\Component\\HttpFoundation\\RequestMatcher\\AttributesRequestMatcher";
const PORT_REQUEST_MATCHER: &str =
    "Symfony\\Component\\HttpFoundation\\RequestMatcher\\PortRequestMatcher";
const AFFIRMATIVE_STRATEGY: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Strategy\\AffirmativeStrategy";
const CONSENSUS_STRATEGY: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Strategy\\ConsensusStrategy";
const UNANIMOUS_STRATEGY: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Strategy\\UnanimousStrategy";
const PRIORITY_STRATEGY: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Strategy\\PriorityStrategy";

/// `PASSWORD_BCRYPT`, `PASSWORD_ARGON2I`.
const PASSWORD_BCRYPT: &str = "2y";
const PASSWORD_ARGON2I: &str = "argon2i";

/// The extension's state between calls (upstream's private properties).
#[derive(Debug, Default)]
struct State {
    request_matchers: Vec<(String, Reference)>,
    expressions: Vec<(String, Reference)>,
    context_listeners: Vec<(String, String)>,
    /// `[priority, factory]` in insertion order.
    factories: Vec<(i64, Arc<dyn AuthenticatorFactoryInterface>)>,
    user_provider_factories: Vec<Arc<dyn UserProviderFactoryInterface>>,
    /// Whether `framework.test` is on (set by `prepend()`).
    framework_test: bool,
}

/// `class SecurityExtension extends Extension implements PrependExtensionInterface`.
#[derive(Debug)]
pub struct SecurityExtension {
    base: Extension,
    state: Mutex<State>,
}

impl Default for SecurityExtension {
    fn default() -> Self {
        Self::new()
    }
}

/// `$array[$key] ?? null`.
pub(crate) fn get<'a>(array: &'a PhpArray, key: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    array.get(&Key::from(key)).unwrap_or(&NULL)
}

/// `$array[$key]` as an array (`[]` when missing or not an array).
fn array(array: &PhpArray, key: &str) -> PhpArray {
    get(array, key).as_array().cloned().unwrap_or_default()
}

/// `isset($array[$key])`.
fn isset(array: &PhpArray, key: &str) -> bool {
    !get(array, key).is_null()
}

/// A value as a string (PHP's string conversion of a scalar).
pub(crate) fn string(v: &Value) -> String {
    v.to_php_string().map_or_else(String::new, |s| {
        String::from_utf8_lossy(s.as_bytes()).into_owned()
    })
}

/// `str_replace('-', '_', $name)`.
fn underscore(name: &str) -> String {
    name.replace('-', "_")
}

pub(crate) fn invalid_configuration(message: impl Into<String>) -> Error {
    from_config_error(&ConfigError::new(
        ConfigClass::InvalidConfiguration,
        message.into(),
    ))
}

/// `new PhpFileLoader($container, new FileLocator(...Resources/config))`
/// then `$loader->load($file)`: what a factory does to load the service
/// file of its authenticator.
pub(crate) fn load_service_file(container: &mut ContainerBuilder, file: &str) -> Result<()> {
    with_shared(container, |shared| Ctx::new(shared).load(file))
}

pub(crate) fn ref_value(id: &str) -> Value {
    Value::from(Reference::new(id))
}

impl SecurityExtension {
    /// `$extension instanceof SecurityExtension`: the extension, when it
    /// is the security one (a bundle's `build()` adds its factories to
    /// `$container->getExtension('security')`).
    pub fn of(extension: &dyn ExtensionInterface) -> Option<&Self> {
        extension.as_any()?.downcast_ref()
    }

    /// `new SecurityExtension()`.
    pub fn new() -> Self {
        Self {
            base: Extension::new(CLASS),
            state: Mutex::new(State::default()),
        }
    }

    /// The `Extension` base.
    pub const fn base(&self) -> &Extension {
        &self.base
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `addAuthenticatorFactory($factory)`.
    pub fn add_authenticator_factory(&self, factory: Arc<dyn AuthenticatorFactoryInterface>) {
        self.state()
            .factories
            .push((factory.get_priority(), factory));
    }

    /// `addUserProviderFactory($factory)`.
    pub fn add_user_provider_factory(&self, factory: Arc<dyn UserProviderFactoryInterface>) {
        self.state().user_provider_factories.push(factory);
    }

    /// `getSortedFactories()`: by priority, highest first, then in the
    /// order they were added.
    fn get_sorted_factories(&self) -> Vec<Arc<dyn AuthenticatorFactoryInterface>> {
        let mut factories: Vec<(i64, usize, Arc<dyn AuthenticatorFactoryInterface>)> = self
            .state()
            .factories
            .iter()
            .enumerate()
            .map(|(i, (priority, factory))| (*priority, i, Arc::clone(factory)))
            .collect();
        factories.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        factories.into_iter().map(|(_, _, f)| f).collect()
    }

    fn user_provider_factories(&self) -> Vec<Arc<dyn UserProviderFactoryInterface>> {
        self.state().user_provider_factories.clone()
    }

    /// `getConfiguration($config, $container)`.
    fn configuration(&self) -> MainConfiguration {
        MainConfiguration::new(self.get_sorted_factories(), self.user_provider_factories())
    }

    /// `prepend()`: the factories that prepend configuration, and whether
    /// `framework.test` is on.
    fn prepend_factories(&self, container: &mut ContainerBuilder) -> Result<()> {
        for factory in self.get_sorted_factories() {
            factory.prepend(container)?;
        }

        let mut test = Value::Bool(false);
        if container.has_extension("framework") {
            for config in container.get_extension_config("framework") {
                if let Some(value) = config.as_array().and_then(|c| c.get(&Key::from("test"))) {
                    // "test: ~" enables the option, like "test: true"
                    test = if value.is_null() {
                        Value::Bool(true)
                    } else {
                        value.clone()
                    };
                }
            }
        }

        // FrameworkBundle reports an error with the name of the option
        self.state().framework_test = container
            .resolve_env_placeholders(test, &EnvFormat::Resolve, None)
            .is_ok_and(|test| test == Value::Bool(true));
        Ok(())
    }

    /// `load()` on the shared container.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn load_shared(&self, configs: &[Value], shared: &SharedContainer) -> Result<()> {
        if !configs.iter().any(Value::is_truthy) {
            let hint = "Please define your settings for the \"security\" config section.";
            return Err(invalid_configuration(format!(
                "The SecurityBundle is enabled but is not configured. {hint}"
            )));
        }

        let config = self
            .base
            .process_configuration(&self.configuration(), configs)?;

        // load services
        let ctx = Ctx::new(shared);
        let classes = ctx.classes.clone();
        let available = |package: &str, class: &str| {
            will_be_available(&classes, package, class, &["symfony/security-bundle"])
        };

        ctx.load("security.php")?;
        ctx.load("password_hasher.php")?;
        ctx.load("security_listeners.php")?;
        ctx.load("security_authenticator.php")?;
        ctx.load("security_authenticator_access_token.php")?;

        if !available("web-token/jwt-library", JOSE_ALGORITHM) {
            let mut c = ctx.c();
            for kind in ["signature", "encryption"] {
                let tag = format!("security.access_token_handler.oidc.{kind}_algorithm");
                let ids: Vec<String> = c
                    .find_tagged_service_ids(&tag, false)?
                    .keys()
                    .map(ToString::to_string)
                    .collect();
                for id in ids {
                    c.remove_definition(&id);
                }
            }
        }

        if available("symfony/twig-bridge", LOGOUT_URL_EXTENSION) {
            ctx.load("templating_twig.php")?;
        }

        ctx.load("collectors.php")?;

        {
            let c = ctx.c();
            let debug =
                c.has_parameter("kernel.debug") && c.get_parameter("kernel.debug")?.is_truthy();
            drop(c);
            if debug {
                ctx.load("security_debug.php")?;
            }
        }

        {
            let mut c = ctx.c();
            if !available("symfony/expression-language", EXPRESSION_LANGUAGE) {
                c.remove_definition("security.expression_language");
                c.remove_definition("security.access.expression_voter");
                c.remove_definition("security.is_granted_attribute_expression_language");
                c.remove_definition("security.is_csrf_token_valid_attribute_expression_language");
            }

            if classes.class(PASSWORD_HASHER_EXTENSION).is_none() {
                c.remove_definition("form.listener.password_hasher");
                c.remove_definition("form.type_extension.password.password_hasher");
            }

            // set some global scalars
            c.set_parameter(
                "security.access.denied_url",
                get(&config, "access_denied_url").clone(),
            )?;
            for lifetime in [
                "recent_authentication_lifetime",
                "very_recent_authentication_lifetime",
            ] {
                c.set_parameter(
                    &format!("security.{lifetime}"),
                    get(&config, lifetime).clone(),
                )?;
            }
            c.set_parameter(
                "security.authentication.manager.erase_credentials",
                get(&config, "erase_credentials").clone(),
            )?;
            c.deprecate_parameter(
                "security.authentication.manager.erase_credentials",
                "symfony/security-bundle",
                "8.1",
                Some("The \"%s\" parameter is deprecated since Symfony 8.1. It will be removed in Symfony 9.0, as the \"eraseCredentials()\" method was removed in Symfony 8.0."),
            )?;
            c.set_parameter(
                "security.authentication.session_strategy.strategy",
                get(&config, "session_fixation_strategy").clone(),
            )?;

            let adm = array(&config, "access_decision_manager");
            if isset(&adm, "service") {
                c.set_alias(
                    "security.access.decision_manager",
                    string(get(&adm, "service")).as_str(),
                )?;
            } else if isset(&adm, "strategy_service") {
                c.get_definition("security.access.decision_manager")?
                    .add_argument(ref_value(&string(get(&adm, "strategy_service"))));
            } else {
                let strategy = match get(&adm, "strategy") {
                    Value::Null => MainConfiguration::STRATEGY_AFFIRMATIVE.to_owned(),
                    v => string(v),
                };
                let definition = create_strategy_definition(
                    &strategy,
                    get(&adm, "allow_if_all_abstain").is_truthy(),
                    get(&adm, "allow_if_equal_granted_denied").is_truthy(),
                )?;
                c.get_definition("security.access.decision_manager")?
                    .add_argument(Value::from(definition));
            }

            c.set_parameter(
                ".security.authentication.expose_security_errors",
                get(&config, "expose_security_errors").clone(),
            )?;
        }

        if classes.class(APPLICATION).is_some() {
            ctx.load("debug_console.php")?;
        }

        {
            let mut c = ctx.c();
            self.create_firewalls(&config, &mut c)?;

            if !c
                .get_definition("security.csrf_token_manager_locator")?
                .argument(0)?
                .is_truthy()
            {
                c.remove_definition("security.delegating_csrf_token_manager");
                c.remove_definition("security.csrf_token_manager_locator");
            }

            if available("symfony/routing", CONTAINER_LOADER) {
                create_logout_uris_parameter(&array(&config, "firewalls"), &mut c)?;
            } else {
                c.remove_definition("security.route_loader");
                c.remove_definition("security.route_loader.logout");
            }

            self.create_authorization(&config, &mut c)?;
            create_role_hierarchy(&config, &mut c)?;

            let hashers = array(&config, "password_hashers");
            if !hashers.is_empty() {
                let framework_test = self.state().framework_test;
                create_hashers(&hashers, &mut c, &classes, framework_test)?;
            }
        }

        if classes.class(APPLICATION).is_some() {
            ctx.load("console.php")?;

            let keys = PhpArray::list(array(&config, "password_hashers").keys().map(Key::to_value));
            ctx.c()
                .get_definition("security.command.user_password_hash")?
                .replace_argument(1, Value::Array(keys))?;
        }

        if ctx.c().has_definition("security.role_hierarchy") {
            ctx.load("security_role_hierarchy_dump_command.php")?;
        }

        ctx.c()
            .register_for_autoconfiguration(VOTER_INTERFACE)
            .add_tag("security.voter", PhpArray::new());
        Ok(())
    }

    fn create_authorization(
        &self,
        config: &PhpArray,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        for access in array(config, "access_control").values() {
            let access = access.as_array().cloned().unwrap_or_default();
            let matcher = if isset(&access, "request_matcher") {
                let others = [
                    "path",
                    "host",
                    "port",
                    "ips",
                    "methods",
                    "attributes",
                    "route",
                ];
                if others.iter().any(|k| get(&access, k).is_truthy()) {
                    return Err(invalid_configuration(
                        "The \"request_matcher\" option should not be specified alongside other options. Consider integrating your constraints inside your RequestMatcher directly.",
                    ));
                }
                Reference::new(string(get(&access, "request_matcher")))
            } else {
                let mut attributes = array(&access, "attributes");

                if get(&access, "route").is_truthy() {
                    if attributes.contains_key(&Key::from("_route")) {
                        return Err(invalid_configuration(
                            "The \"route\" option should not be specified alongside \"attributes._route\" option. Use just one of the options.",
                        ));
                    }
                    attributes.insert("_route", get(&access, "route").clone());
                }

                self.create_request_matcher(
                    container,
                    get(&access, "path"),
                    get(&access, "host"),
                    get(&access, "port"),
                    &array(&access, "methods"),
                    get(&access, "ips").as_array(),
                    &attributes,
                )?
            };

            let mut roles = array(&access, "roles");
            let allow_if = string(get(&access, "allow_if"));
            if !allow_if.is_empty() {
                let expression = self.create_expression(container, &allow_if)?;
                // A list from the configuration always has a next index.
                let _ = roles.push(Value::from(expression));
            }

            let empty_access = access.values().all(|v| !v.is_truthy());

            if empty_access {
                return Err(invalid_configuration(
                    "One or more access control items are empty. Did you accidentally add lines only containing a \"-\" under \"security.access_control\"?",
                ));
            }

            container
                .get_definition("security.access_map")?
                .add_method_call(
                    "add",
                    php_array![
                        Value::from(matcher),
                        Value::Array(roles),
                        get(&access, "requires_channel").clone()
                    ],
                    false,
                )?;
        }

        // compile the expressions of #[IsGranted] and of access_control rules when warming up the cache
        if container.has_definition("security.expression_language") {
            let mut expressions = Vec::new();
            for (id, _) in &self.state().expressions {
                expressions.push(container.get_definition(id)?.argument(0)?);
            }
            container
                .get_definition("security.expression_language")?
                .add_tag(
                    "expression_language.compiled",
                    php_array![
                        "attributes" => php_array![IS_GRANTED => php_array!["attribute"]],
                        "expressions" => PhpArray::list(expressions),
                        "variables" => php_array![
                            "token",
                            "user",
                            "object",
                            "subject",
                            "role_names",
                            "auth_checker",
                            "trust_resolver",
                            "request",
                        ],
                        "source" => "security.access_control",
                    ],
                );
        }
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn create_firewalls(&self, config: &PhpArray, container: &mut ContainerBuilder) -> Result<()> {
        let Some(firewalls) = get(config, "firewalls").as_array().cloned() else {
            return Ok(());
        };
        let provider_ids = self.create_user_providers(config, container)?;

        let providers = array(config, "providers");
        // `$userClasses`: normalized provider name => user class.
        let mut user_classes = PhpArray::new();
        for name in providers.keys() {
            let name = string(&name.to_value());
            let class = get_user_class(&providers, &name, &mut Vec::new());
            user_classes.insert(underscore(&name).as_str(), Value::from(class));
        }

        container.set_parameter(
            "security.firewalls",
            Value::Array(PhpArray::list(firewalls.keys().map(Key::to_value))),
        )?;

        // make the ContextListener aware of the configured user providers
        let context_listener_definition = container.get_definition("security.context_listener")?;
        let mut arguments = context_listener_definition.arguments();
        let user_providers: Vec<Value> = provider_ids.iter().map(|(_, id)| ref_value(id)).collect();
        let user_provider_iterators_argument =
            IteratorArgument::new(PhpArray::list(user_providers.iter().cloned()));
        arguments.insert(1, Value::from(user_provider_iterators_argument.clone()));
        context_listener_definition.set_arguments(arguments);
        let nb_user_providers = user_providers.len();

        if nb_user_providers > 1 {
            container.set_definition(
                "security.user_providers",
                Definition::new(
                    Some(CHAIN_USER_PROVIDER),
                    php_array![Value::from(user_provider_iterators_argument)],
                ),
            )?;
        } else if nb_user_providers == 0 {
            container.remove_definition("security.listener.user_provider");
        } else {
            let first = provider_ids[0].1.clone();
            container.set_alias("security.user_providers", Alias::new(first, false))?;
        }

        if provider_ids.len() == 1 {
            container.set_alias(USER_PROVIDER_INTERFACE, provider_ids[0].1.as_str())?;
        }

        let mut custom_user_checker = false;

        // load firewall map
        let map_def = container.get_definition("security.firewall.map")?;
        let mut map = PhpArray::new();
        let mut context_refs = PhpArray::new();
        let mut authenticators = PhpArray::new();
        let mut firewall_config_refs = PhpArray::new();
        let mut firewalls_by_context: Vec<(String, Vec<String>)> = Vec::new();
        for (name, firewall) in firewalls.iter() {
            let name = string(&name.to_value());
            let firewall = firewall.as_array().cloned().unwrap_or_default();
            if isset(&firewall, "user_checker")
                && string(get(&firewall, "user_checker")) != "security.user_checker"
            {
                custom_user_checker = true;
            }

            if get(&firewall, "security").is_truthy() && !get(&firewall, "stateless").is_truthy() {
                let context = match get(&firewall, "context") {
                    Value::Null => name.clone(),
                    context => string(context),
                };
                if let Some((_, names)) =
                    firewalls_by_context.iter_mut().find(|(c, _)| *c == context)
                {
                    names.push(name.clone());
                } else {
                    firewalls_by_context.push((context, vec![name.clone()]));
                }
            }

            let config_id = format!("security.firewall.map.config.{name}");

            let (matcher, listeners, exception_listener, logout_listener, firewall_authenticators) =
                self.create_firewall(
                    container,
                    &name,
                    &firewall,
                    &provider_ids,
                    &user_classes,
                    &config_id,
                )?;

            if firewall_authenticators.is_empty() {
                authenticators.insert(name.as_str(), Value::Null);
            } else {
                let mut refs = PhpArray::new();
                for (original, _) in &firewall_authenticators {
                    refs.insert(original.as_str(), ref_value(original));
                }
                let locator = ServiceLocatorTagPass::register(container, &refs, None)?;
                authenticators.insert(name.as_str(), Value::from(locator));
            }
            let context_id = format!("security.firewall.map.context.{name}");
            let is_lazy =
                !get(&firewall, "stateless").is_truthy() && get(&firewall, "lazy").is_truthy();
            let context = container.set_definition(
                &context_id,
                Definition::child(if is_lazy {
                    "security.firewall.lazy_context"
                } else {
                    "security.firewall.context"
                }),
            )?;
            context.replace_argument(
                0,
                Value::from(IteratorArgument::new(PhpArray::list(listeners))),
            )?;
            context.replace_argument(1, exception_listener.map_or(Value::Null, Value::from))?;
            context.replace_argument(2, logout_listener.map_or(Value::Null, Value::from))?;
            context.replace_argument(3, ref_value(&config_id))?;

            context_refs.insert(context_id.as_str(), ref_value(&context_id));
            map.insert(
                context_id.as_str(),
                matcher.map_or(Value::Null, Value::from),
            );
            firewall_config_refs.insert(name.as_str(), ref_value(&config_id));
        }
        container
            .get_definition("security.helper")?
            .replace_argument(1, Value::Array(authenticators))?;

        clear_remember_me_cookies_of_contexts(container, &firewalls_by_context)?;

        let context_locator = ServiceLocatorTagPass::register(container, &context_refs, None)?;
        container.set_alias("security.firewall.context_locator", context_locator.id())?;
        let config_locator =
            ServiceLocatorTagPass::register(container, &firewall_config_refs, None)?;
        container.set_alias("security.firewall_config_locator", config_locator.id())?;

        map_def.replace_argument(0, ref_value("security.firewall.context_locator"))?;
        map_def.replace_argument(1, Value::from(IteratorArgument::new(map)))?;

        // register an autowire alias for the UserCheckerInterface if no custom user checker service is configured
        if !custom_user_checker {
            container.set_alias(
                USER_CHECKER_INTERFACE,
                Alias::new("security.user_checker", false),
            )?;
        }
        Ok(())
    }

    /// `createFirewall()`: the matcher, listeners, exception listener,
    /// logout listener and authenticators of one firewall.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    #[expect(clippy::type_complexity, reason = "upstream's array of five values")]
    fn create_firewall(
        &self,
        container: &mut ContainerBuilder,
        id: &str,
        firewall: &PhpArray,
        provider_ids: &[(String, String)],
        user_classes: &PhpArray,
        config_id: &str,
    ) -> Result<(
        Option<Reference>,
        Vec<Value>,
        Option<Reference>,
        Option<Reference>,
        Vec<(String, String)>,
    )> {
        let config =
            container.set_definition(config_id, Definition::child("security.firewall.config"))?;
        config.replace_argument(0, Value::from(id))?;
        config.replace_argument(1, get(firewall, "user_checker").clone())?;

        // Matcher
        let mut matcher = None;
        if isset(firewall, "request_matcher") {
            matcher = Some(Reference::new(string(get(firewall, "request_matcher"))));
        } else if isset(firewall, "pattern")
            || isset(firewall, "host")
            || get(firewall, "methods").is_truthy()
        {
            let methods = array(firewall, "methods");
            matcher = Some(self.create_request_matcher(
                container,
                get(firewall, "pattern"),
                get(firewall, "host"),
                &Value::Null,
                &methods,
                None,
                &PhpArray::new(),
            )?);
        }

        config.replace_argument(
            2,
            matcher
                .as_ref()
                .map_or(Value::Null, |m| Value::from(m.id())),
        )?;
        config.replace_argument(3, get(firewall, "security").clone())?;

        // Security disabled?
        if !get(firewall, "security").is_truthy() {
            return Ok((matcher, vec![], None, None, vec![]));
        }

        let stateless = get(firewall, "stateless").is_truthy();
        config.replace_argument(4, get(firewall, "stateless").clone())?;

        let firewall_event_dispatcher_id = format!("security.event_dispatcher.{id}");

        container
            .set_definition(
                &format!("security.listener.authentication_proofs.{id}"),
                Definition::child("security.listener.authentication_proofs"),
            )?
            .add_tag(
                "kernel.event_subscriber",
                php_array!["dispatcher" => firewall_event_dispatcher_id.as_str()],
            );

        // Provider id (must be configured explicitly per firewall/authenticator if more than one provider is set)
        let mut default_provider: Option<String> = None;
        let mut user_class = PASSWORD_AUTHENTICATED_USER_INTERFACE.to_owned();
        if isset(firewall, "provider") {
            let provider = string(get(firewall, "provider"));
            let normalized_name = underscore(&provider);
            let Some((_, found)) = provider_ids.iter().find(|(n, _)| *n == normalized_name) else {
                return Err(invalid_configuration(format!(
                    "Invalid firewall \"{id}\": user provider \"{provider}\" not found."
                )));
            };
            default_provider = Some(found.clone());
            user_class = string(get(user_classes, &normalized_name));

            container
                .set_definition(
                    &format!("security.listener.{id}.user_provider"),
                    Definition::child("security.listener.user_provider.abstract"),
                )?
                .add_tag(
                    "kernel.event_listener",
                    php_array![
                        "dispatcher" => firewall_event_dispatcher_id.as_str(),
                        "event" => CHECK_PASSPORT_EVENT,
                        "priority" => 2048,
                        "method" => "checkPassport",
                    ],
                )
                .replace_argument(0, ref_value(found))?;
        } else if provider_ids.len() == 1 {
            default_provider = Some(provider_ids[0].1.clone());
            user_class = user_classes.values().next().map_or(user_class, string);
        }

        config.replace_argument(
            5,
            default_provider.as_deref().map_or(Value::Null, Value::from),
        )?;

        // Register Firewall-specific event dispatcher
        container
            .register(&firewall_event_dispatcher_id, Some(EVENT_DISPATCHER))?
            .add_tag(
                "event_dispatcher.dispatcher",
                php_array!["name" => firewall_event_dispatcher_id.as_str()],
            );

        let event_dispatcher_locator =
            container.get_definition("security.firewall.event_dispatcher_locator")?;
        let mut locators = event_dispatcher_locator
            .argument(0)?
            .as_array()
            .cloned()
            .unwrap_or_default();
        locators.insert(
            id,
            ServiceClosureArgument::new(ref_value(&firewall_event_dispatcher_id)).to_value(),
        );
        event_dispatcher_locator.replace_argument(0, Value::Array(locators))?;

        // Register Firewall-specific chained user checker
        container
            .register(
                &format!("security.user_checker.chain.{id}"),
                Some(CHAIN_USER_CHECKER),
            )?
            .add_argument(Value::from(IteratorArgument::tagged(
                &format!("security.user_checker.{id}"),
                None,
                false,
                Vec::new(),
                true,
            )));

        // Register listeners
        let mut listeners: Vec<Value> = Vec::new();
        let mut listener_keys: Vec<Value> = Vec::new();

        // Channel listener
        listeners.push(ref_value("security.channel_listener"));

        let mut context_key: Option<String> = None;
        // Context serializer listener
        let session_strategy_id = if stateless {
            "security.authentication.session_strategy_noop"
        } else {
            let key = if isset(firewall, "context") {
                string(get(firewall, "context"))
            } else {
                id.to_owned()
            };
            let listener_id =
                self.create_context_listener(container, &key, Some(&firewall_event_dispatcher_id))?;
            listeners.push(ref_value(&listener_id));
            context_key = Some(key);

            container
                .set_definition(
                    &format!("security.listener.session.{id}"),
                    Definition::child("security.listener.session"),
                )?
                .add_tag(
                    "kernel.event_subscriber",
                    php_array!["dispatcher" => firewall_event_dispatcher_id.as_str()],
                );
            "security.authentication.session_strategy"
        };
        container.set_alias(
            &format!("security.authentication.session_strategy.{id}"),
            Alias::new(session_strategy_id, false),
        )?;

        config.replace_argument(6, context_key.as_deref().map_or(Value::Null, Value::from))?;

        // Logout listener
        let logout_listener_id = if isset(firewall, "logout") {
            let logout = array(firewall, "logout");
            let listener_id = format!("security.logout_listener.{id}");
            let logout_listener = container
                .set_definition(&listener_id, Definition::child("security.logout_listener"))?;
            logout_listener.replace_argument(2, ref_value(&firewall_event_dispatcher_id))?;
            logout_listener.replace_argument(
                3,
                php_array![
                    "csrf_parameter" => get(&logout, "csrf_parameter").clone(),
                    "csrf_token_id" => get(&logout, "csrf_token_id").clone(),
                    "logout_path" => get(&logout, "path").clone(),
                ],
            )?;

            let target = get(&logout, "target");
            if !target.is_null() {
                container
                    .set_definition(
                        &format!("security.logout.listener.default.{id}"),
                        Definition::child("security.logout.listener.default"),
                    )?
                    .replace_argument(1, target.clone())?
                    .add_tag(
                        "kernel.event_subscriber",
                        php_array!["dispatcher" => firewall_event_dispatcher_id.as_str()],
                    );
            }

            // add CSRF provider
            if get(&logout, "enable_csrf").is_truthy() {
                logout_listener
                    .add_argument(ref_value(&string(get(&logout, "csrf_token_manager"))));
            }

            // add session logout listener
            if get(&logout, "invalidate_session").is_truthy() && !stateless {
                container
                    .set_definition(
                        &format!("security.logout.listener.session.{id}"),
                        Definition::child("security.logout.listener.session"),
                    )?
                    .add_tag(
                        "kernel.event_subscriber",
                        php_array!["dispatcher" => firewall_event_dispatcher_id.as_str()],
                    );
            } else if get(firewall, "stateless").identical(&Value::Bool(false)) {
                let listener = Definition::child("security.logout.listener.session");
                listener.add_argument(false);
                container
                    .set_definition(&format!("security.logout.listener.session.{id}"), listener)?
                    .add_tag(
                        "kernel.event_subscriber",
                        php_array!["dispatcher" => firewall_event_dispatcher_id.as_str()],
                    );
            }

            // add cookie logout listener
            if get(&logout, "delete_cookies").is_truthy() {
                let listener = container
                    .set_definition(
                        &format!("security.logout.listener.cookie_clearing.{id}"),
                        Definition::child("security.logout.listener.cookie_clearing"),
                    )?
                    .add_argument(get(&logout, "delete_cookies").clone())
                    .add_tag(
                        "kernel.event_subscriber",
                        php_array!["dispatcher" => firewall_event_dispatcher_id.as_str()],
                    )
                    .clone();

                if target.is_null() {
                    listener.add_tag(
                        "kernel.event_listener",
                        php_array!["event" => "kernel.response", "method" => "onKernelResponse"],
                    );
                }
            }

            // add clear site data listener
            if get(&logout, "clear_site_data").is_truthy() {
                let listener = container
                    .set_definition(
                        &format!("security.logout.listener.clear_site_data.{id}"),
                        Definition::child("security.logout.listener.clear_site_data"),
                    )?
                    .add_argument(get(&logout, "clear_site_data").clone())
                    .add_tag(
                        "kernel.event_subscriber",
                        php_array!["dispatcher" => firewall_event_dispatcher_id.as_str()],
                    )
                    .clone();

                if target.is_null() {
                    listener.add_tag(
                        "kernel.event_listener",
                        php_array!["event" => "kernel.response", "method" => "onKernelResponse"],
                    );
                }
            }

            // register with LogoutUrlGenerator
            let csrf_token_manager = if isset(&logout, "csrf_token_manager") {
                ref_value(&string(get(&logout, "csrf_token_manager")))
            } else {
                Value::Null
            };
            let context = if !stateless && isset(firewall, "context") {
                get(firewall, "context").clone()
            } else {
                Value::Null
            };
            container
                .get_definition("security.logout_url_generator")?
                .add_method_call(
                    "registerListener",
                    php_array![
                        id,
                        get(&logout, "path").clone(),
                        get(&logout, "csrf_token_id").clone(),
                        get(&logout, "csrf_parameter").clone(),
                        csrf_token_manager,
                        context,
                    ],
                    false,
                )?;

            if isset(&logout, "csrf_token_manager") {
                register_csrf_token_manager(
                    container,
                    id,
                    &string(get(&logout, "csrf_token_id")),
                    &string(get(&logout, "csrf_token_manager")),
                )?;
            }

            config.replace_argument(12, Value::Array(logout))?;
            Some(listener_id)
        } else {
            None
        };

        // Determine default entry point
        let configured_entry_point = if isset(firewall, "entry_point_path") {
            let entry_point = format!("security.authentication.redirect_entry_point.{id}");
            container
                .set_definition(
                    &entry_point,
                    Definition::child("security.authentication.redirect_entry_point"),
                )?
                .replace_argument(1, get(firewall, "entry_point_path").clone())?;
            Value::from(entry_point)
        } else {
            get(firewall, "entry_point").clone()
        };

        // Authentication listeners
        // `$authenticationProviders`: original id => manager id.
        let mut firewall_authentication_providers: Vec<(String, String)> = Vec::new();
        let (auth_listeners, default_entry_point) = self.create_authentication_listeners(
            container,
            id,
            firewall,
            &mut firewall_authentication_providers,
            default_provider.as_deref(),
            provider_ids,
            &configured_entry_point,
        )?;

        let login_throttling_listener_id = format!("security.listener.login_throttling.{id}");
        if container.has_definition(&login_throttling_listener_id) {
            container
                .get_definition(&login_throttling_listener_id)?
                .replace_argument(3, get(firewall, "stateless").clone())?;
        }

        // $configuredEntryPoint is resolved into a service ID and stored in $defaultEntryPoint
        let configured_entry_point = default_entry_point.clone();

        // authenticator manager
        let authenticators = PhpArray::list(
            firewall_authentication_providers
                .iter()
                .map(|(_, id)| ref_value(id)),
        );
        let manager_id = format!("security.authenticator.manager.{id}");
        container
            .set_definition(
                &manager_id,
                Definition::child("security.authenticator.manager"),
            )?
            .replace_argument(0, Value::Array(authenticators.clone()))?
            .replace_argument(2, ref_value(&firewall_event_dispatcher_id))?
            .replace_argument(3, Value::from(id))?
            .replace_argument(
                6,
                match get(firewall, "required_badges") {
                    Value::Null => Value::Array(PhpArray::new()),
                    v => v.clone(),
                },
            )?
            .add_tag("monolog.logger", php_array!["channel" => "security"]);

        let manager_locator =
            container.get_definition("security.authenticator.managers_locator")?;
        let mut managers = manager_locator
            .argument(0)?
            .as_array()
            .cloned()
            .unwrap_or_default();
        managers.insert(
            id,
            ServiceClosureArgument::new(ref_value(&manager_id)).to_value(),
        );
        manager_locator.replace_argument(0, Value::Array(managers))?;

        // authenticator manager listener
        container
            .set_definition(
                &format!("security.firewall.authenticator.{id}"),
                Definition::child("security.firewall.authenticator"),
            )?
            .replace_argument(0, ref_value(&manager_id))?;

        if container.has_definition("debug.security.firewall") {
            container
                .register(
                    &format!("debug.security.firewall.authenticator.{id}"),
                    Some(TRACEABLE_AUTHENTICATOR_MANAGER_LISTENER),
                )?
                .set_decorated_service(
                    Some(&format!("security.firewall.authenticator.{id}")),
                    None,
                    0,
                    symfony_dependency_injection::InvalidBehavior::Exception,
                )?
                .set_arguments(php_array![ref_value(&format!(
                    "debug.security.firewall.authenticator.{id}.inner"
                ))])
                .add_tag("kernel.reset", php_array!["method" => "reset"]);
        }

        let hash_ldap_passwords = self.hash_ldap_passwords(container, id, firewall, &user_class)?;
        create_user_checker_listeners(
            container,
            id,
            firewall,
            &firewall_event_dispatcher_id,
            &user_class,
            hash_ldap_passwords,
        )?;

        listeners.push(ref_value(&format!("security.firewall.authenticator.{id}")));

        // Add authenticators to the debug:firewall command
        if container.has_definition("security.command.debug_firewall") {
            let debug_command = container.get_definition("security.command.debug_firewall")?;
            let mut by_firewall = debug_command
                .argument(3)?
                .as_array()
                .cloned()
                .unwrap_or_default();
            by_firewall.insert(id, Value::Array(authenticators));
            debug_command.replace_argument(3, Value::Array(by_firewall))?;
        }

        config.replace_argument(
            7,
            configured_entry_point
                .clone()
                .or_else(|| default_entry_point.clone())
                .map_or(Value::Null, Value::from),
        )?;

        listeners.extend(auth_listeners);

        // Switch user listener
        if isset(firewall, "switch_user") {
            listener_keys.push(Value::from("switch_user"));
            let listener_id = create_switch_user_listener(
                container,
                id,
                &array(firewall, "switch_user"),
                default_provider.as_deref(),
                stateless,
            )?;
            listeners.push(ref_value(&listener_id));
        }

        // Access listener
        listeners.push(ref_value("security.access_listener"));

        // Exception listener
        let exception_listener = Reference::new(create_exception_listener(
            container,
            firewall,
            id,
            configured_entry_point.or(default_entry_point).as_deref(),
            stateless,
        )?);

        config.replace_argument(8, get(firewall, "access_denied_handler").clone())?;
        config.replace_argument(9, get(firewall, "access_denied_url").clone())?;

        container.set_alias(
            &format!("security.user_checker.{id}"),
            Alias::new(string(get(firewall, "user_checker")), false),
        )?;

        let user_checker_locator = container.get_definition("security.user_checker_locator")?;
        let mut checkers = user_checker_locator
            .argument(0)?
            .as_array()
            .cloned()
            .unwrap_or_default();
        checkers.insert(
            id,
            ServiceClosureArgument::new(ref_value(&format!("security.user_checker.{id}")))
                .to_value(),
        );
        user_checker_locator.replace_argument(0, Value::Array(checkers))?;

        for factory in self.get_sorted_factories() {
            let key = underscore(factory.get_key());
            if key != "custom_authenticators" && firewall.contains_key(&Key::from(key.as_str())) {
                listener_keys.push(Value::from(key));
            }
        }

        if get(firewall, "custom_authenticators").is_truthy() {
            for custom in array(firewall, "custom_authenticators").values() {
                listener_keys.push(custom.clone());
            }
        }

        config.replace_argument(10, Value::Array(PhpArray::list(listener_keys)))?;
        config.replace_argument(11, get(firewall, "switch_user").clone())?;

        Ok((
            matcher,
            listeners,
            Some(exception_listener),
            logout_listener_id.map(Reference::new),
            firewall_authentication_providers,
        ))
    }

    /// `createContextListener()`: one listener per context key writes the
    /// token on the response.
    fn create_context_listener(
        &self,
        container: &mut ContainerBuilder,
        context_key: &str,
        firewall_event_dispatcher_id: Option<&str>,
    ) -> Result<String> {
        let mut state = self.state();
        let listener_id = format!(
            "security.context_listener.{}",
            state.context_listeners.len()
        );
        let listener = container
            .set_definition(&listener_id, Definition::child("security.context_listener"))?;
        listener.replace_argument(2, Value::from(context_key))?;

        // the firewalls sharing a context share its session key, so one listener per context is enough to write it
        if !state
            .context_listeners
            .iter()
            .any(|(_, k)| k == context_key)
        {
            listener.add_tag(
                "kernel.event_listener",
                php_array!["event" => "kernel.response", "method" => "onKernelResponse"],
            );
        }

        if let Some(dispatcher_id) = firewall_event_dispatcher_id {
            listener.replace_argument(4, ref_value(dispatcher_id))?;
        }

        state
            .context_listeners
            .push((listener_id.clone(), context_key.to_owned()));
        Ok(listener_id)
    }

    /// With `ldap_users_only`, the password hasher checks the users of the
    /// other providers, so LDAP logins have to hash the password too for
    /// all users to take as long to reject. Any LDAP listener of the
    /// firewall can check the passports of all its LDAP authenticators.
    fn hash_ldap_passwords(
        &self,
        container: &ContainerBuilder,
        id: &str,
        firewall: &PhpArray,
        user_class: &str,
    ) -> Result<bool> {
        let mut hash_ldap_passwords = false;
        let mut ldap_listener_ids = Vec::new();
        for factory in self.get_sorted_factories() {
            let key = underscore(factory.get_key());
            let factory_config = array(firewall, &key);
            let ldap_listener_id = format!("security.listener.{key}.{id}");

            if isset(&factory_config, "ldap_users_only")
                && container.has_definition(&ldap_listener_id)
            {
                hash_ldap_passwords |= get(&factory_config, "ldap_users_only").is_truthy();
                ldap_listener_ids.push(ldap_listener_id);
            }
        }

        if hash_ldap_passwords {
            for ldap_listener_id in ldap_listener_ids {
                container
                    .get_definition(&ldap_listener_id)?
                    .add_argument(ref_value("security.password_hasher_factory"))
                    .add_argument(Value::from(user_class));
            }
        }
        Ok(hash_ldap_passwords)
    }

    #[expect(clippy::too_many_arguments, reason = "upstream's signature")]
    fn create_authentication_listeners(
        &self,
        container: &mut ContainerBuilder,
        id: &str,
        firewall: &PhpArray,
        authentication_providers: &mut Vec<(String, String)>,
        default_provider: Option<&str>,
        provider_ids: &[(String, String)],
        default_entry_point: &Value,
    ) -> Result<(Vec<Value>, Option<String>)> {
        let mut listeners = Vec::new();
        let mut entry_points = PhpArray::new();

        for factory in self.get_sorted_factories() {
            let key = underscore(factory.get_key());

            if isset(firewall, &key) {
                let mut user_provider = self.get_user_provider(
                    container,
                    id,
                    firewall,
                    &key,
                    default_provider,
                    provider_ids,
                )?;

                if user_provider.is_none() && !factory.is_stateless() {
                    user_provider = Some(create_missing_user_provider(container, id, &key)?);
                }

                let factory_config = array(firewall, &key);
                let authenticators = factory.create_authenticator(
                    container,
                    id,
                    &factory_config,
                    user_provider.as_deref(),
                )?;

                // a stateless firewall doesn't read the session, so the test client sends its token with each request instead
                // this decorator is removed when there is no test client, that is outside test mode
                if key == "access_token"
                    && get(firewall, "stateless").is_truthy()
                    && let Authenticators::One(authenticator) = &authenticators
                {
                    let test_browser_id =
                        format!("security.authenticator.access_token.test_browser.{id}");
                    container
                        .register(&test_browser_id, Some(TEST_BROWSER_AUTHENTICATOR))?
                        .set_decorated_service(
                            Some(authenticator),
                            None,
                            0,
                            symfony_dependency_injection::InvalidBehavior::Exception,
                        )?
                        .set_arguments(php_array![
                            ref_value(&format!("{test_browser_id}.inner")),
                            id,
                            user_provider.as_deref().map_or(Value::Null, ref_value),
                        ])
                        .add_tag(
                            "container.remove_if_missing",
                            php_array!["service" => "test.client"],
                        );
                }

                match authenticators {
                    Authenticators::Many(ids) => {
                        for authenticator in ids {
                            add_authentication_provider(authentication_providers, &authenticator);
                            let _ = entry_points.push(Value::from(authenticator));
                        }
                    }
                    Authenticators::One(authenticator) => {
                        add_authentication_provider(authentication_providers, &authenticator);
                        entry_points.insert(key.as_str(), Value::from(authenticator));
                    }
                }

                if let Some(ids) = factory.create_listeners(container, id, &factory_config) {
                    for firewall_listener_id in ids? {
                        listeners.push(ref_value(&firewall_listener_id));
                    }
                }
            }
        }

        if container.has_definition("debug.security.firewall") {
            for (_, authenticator_id) in authentication_providers.iter_mut() {
                let traceable_id = format!("debug.{authenticator_id}");
                container
                    .register(&traceable_id, Some(TRACEABLE_AUTHENTICATOR))?
                    .set_arguments(php_array![ref_value(authenticator_id)]);
                *authenticator_id = traceable_id;
            }
        }

        // the actual entry point is configured by the RegisterEntryPointPass
        container.set_parameter(
            &format!("security.{id}._indexed_authenticators"),
            Value::Array(entry_points),
        )?;

        Ok((
            listeners,
            (!default_entry_point.is_null()).then(|| string(default_entry_point)),
        ))
    }

    /// `getUserProvider()`.
    fn get_user_provider(
        &self,
        container: &mut ContainerBuilder,
        id: &str,
        firewall: &PhpArray,
        factory_key: &str,
        default_provider: Option<&str>,
        provider_ids: &[(String, String)],
    ) -> Result<Option<String>> {
        let factory_config = array(firewall, factory_key);
        if isset(&factory_config, "provider") {
            let provider = string(get(&factory_config, "provider"));
            let normalized_name = underscore(&provider);
            let Some((_, found)) = provider_ids.iter().find(|(n, _)| *n == normalized_name) else {
                return Err(invalid_configuration(format!(
                    "Invalid firewall \"{id}\": user provider \"{provider}\" not found."
                )));
            };

            return Ok(Some(found.clone()));
        }

        if factory_key == "remember_me"
            && !provider_ids.is_empty()
            && !isset(&factory_config, "service")
            && let Some(user_provider) =
                self.get_remember_me_user_provider(id, firewall, default_provider, provider_ids)?
        {
            return Ok(Some(user_provider));
        }

        if let Some(provider) = default_provider {
            return Ok(Some(provider.to_owned()));
        }

        if provider_ids.is_empty() {
            if get(firewall, "stateless").is_truthy() {
                return Ok(None);
            }

            return create_missing_user_provider(container, id, factory_key).map(Some);
        }

        if factory_key == "remember_me" {
            return Ok(Some("security.user_providers".to_owned()));
        }

        Err(invalid_configuration(format!(
            "Not configuring explicitly the provider for the \"{factory_key}\" authenticator on \"{id}\" firewall is ambiguous as there is more than one registered provider. Set the \"provider\" key to one of the configured providers, even if your custom authenticators don't use it."
        )))
    }

    /// `getRememberMeUserProvider()`: the user provider of the authenticators
    /// that can create a remember-me cookie.
    fn get_remember_me_user_provider(
        &self,
        id: &str,
        firewall: &PhpArray,
        default_provider: Option<&str>,
        provider_ids: &[(String, String)],
    ) -> Result<Option<String>> {
        let mut providers: Vec<(String, String)> = Vec::new();
        for factory in self.get_sorted_factories() {
            let key = underscore(factory.get_key());
            if !isset(firewall, &key) || AUTHENTICATORS_WITHOUT_REMEMBER_ME.contains(&key.as_str())
            {
                continue;
            }

            let factory_config = array(firewall, &key);
            let provider = if isset(&factory_config, "provider") {
                let name = underscore(&string(get(&factory_config, "provider")));
                provider_ids
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, id)| id.as_str())
            } else {
                // custom authenticators load their users from all the providers when the firewall has none
                default_provider.or_else(|| {
                    (key == "custom_authenticators").then_some("security.user_providers")
                })
            };
            if let Some(provider) = provider {
                providers.push((key, provider.to_owned()));
            }
        }

        let Some((_, first)) = providers.first() else {
            return Ok(None);
        };
        if providers.iter().any(|(_, provider)| provider != first) {
            let keys: Vec<&str> = providers.iter().map(|(key, _)| key.as_str()).collect();
            return Err(invalid_configuration(format!(
                "Remember-me on firewall \"{id}\" needs the \"{}\" authenticators to use the same user provider.",
                keys.join("\", \"")
            )));
        }

        Ok(Some(first.clone()))
    }

    /// `createUserProviders()`: `[normalized name, service id]` of each
    /// provider.
    fn create_user_providers(
        &self,
        config: &PhpArray,
        container: &mut ContainerBuilder,
    ) -> Result<Vec<(String, String)>> {
        let mut provider_ids = Vec::new();
        for (name, provider) in array(config, "providers").iter() {
            let name = string(&name.to_value());
            let provider = provider.as_array().cloned().unwrap_or_default();
            let id = self.create_user_dao_provider(&name, &provider, container)?;
            let normalized = underscore(&name);
            if let Some(entry) = provider_ids
                .iter_mut()
                .find(|(n, _): &&mut (String, String)| *n == normalized)
            {
                entry.1 = id;
            } else {
                provider_ids.push((normalized, id));
            }
        }
        Ok(provider_ids)
    }

    fn create_user_dao_provider(
        &self,
        name: &str,
        provider: &PhpArray,
        container: &mut ContainerBuilder,
    ) -> Result<String> {
        let name = get_user_provider_id(name);

        // Doctrine Entity and In-memory DAO provider are managed by factories
        for factory in self.user_provider_factories() {
            let key = underscore(factory.get_key());

            if provider.contains_key(&Key::from(key.as_str())) {
                factory.create(container, &name, &array(provider, &key))?;

                return Ok(name);
            }
        }

        // Existing DAO service provider
        if isset(provider, "id") {
            let id = string(get(provider, "id"));
            container.set_alias(&name, Alias::new(id.clone(), false))?;

            return Ok(id);
        }

        // Chain provider
        if isset(provider, "chain") {
            let providers = PhpArray::list(
                array(&array(provider, "chain"), "providers")
                    .values()
                    .map(|p| ref_value(&get_user_provider_id(&string(p)))),
            );

            container
                .set_definition(&name, Definition::child("security.user.provider.chain"))?
                .add_argument(Value::from(IteratorArgument::new(providers)));

            return Ok(name);
        }

        Err(invalid_configuration(format!(
            "Unable to create definition for \"{name}\" user provider."
        )))
    }

    /// `createExpression()`: one `Expression` service per expression.
    fn create_expression(
        &self,
        container: &mut ContainerBuilder,
        expression: &str,
    ) -> Result<Reference> {
        let id = format!(
            ".security.expression.{}",
            ContainerBuilder::hash(&Value::from(expression))
        );
        if let Some((_, r)) = self.state().expressions.iter().find(|(i, _)| *i == id) {
            return Ok(r.clone());
        }

        let classes = container.class_registry();
        if !will_be_available(
            &classes,
            "symfony/expression-language",
            EXPRESSION_LANGUAGE,
            &["symfony/security-bundle"],
        ) {
            return Err(Error::new(
                ErrorKind::Other("RuntimeException".to_owned()),
                "Unable to use expressions as the Symfony ExpressionLanguage component is not installed. Try running \"composer require symfony/expression-language\".",
            ));
        }

        container
            .register(&id, Some(EXPRESSION))?
            .add_argument(Value::from(expression));

        let reference = Reference::new(id.clone());
        self.state().expressions.push((id, reference.clone()));
        Ok(reference)
    }

    /// `createRequestMatcher()`: a `ChainRequestMatcher` of the given
    /// constraints, each matcher registered once.
    #[expect(clippy::too_many_arguments, reason = "upstream's signature")]
    fn create_request_matcher(
        &self,
        container: &mut ContainerBuilder,
        path: &Value,
        host: &Value,
        port: &Value,
        methods: &PhpArray,
        ips: Option<&PhpArray>,
        attributes: &PhpArray,
    ) -> Result<Reference> {
        let methods =
            PhpArray::list(methods.values().map(|m| {
                Value::String(PhpString::from(string(m).to_ascii_uppercase().as_bytes()))
            }));

        if let Some(ips) = ips.filter(|i| !i.is_empty()) {
            for ip in ips.values() {
                let mut used_envs = Vec::new();
                container.resolve_env_placeholders(
                    ip.clone(),
                    &EnvFormat::Placeholder,
                    Some(&mut used_envs),
                )?;

                if used_envs.is_empty() && !is_valid_ips(&string(ip)) {
                    return Err(Error::new(
                        ErrorKind::Other("LogicException".to_owned()),
                        format!(
                            "The given value \"{}\" in the \"security.access_control\" config option is not a valid IP address.",
                            string(ip)
                        ),
                    ));
                }
            }
        }

        let ips_value = ips.map_or(Value::Null, |i| Value::Array(i.clone()));
        let id = format!(
            ".security.request_matcher.{}",
            ContainerBuilder::hash(&Value::Array(php_array![
                CHAIN_REQUEST_MATCHER,
                path.clone(),
                host.clone(),
                port.clone(),
                Value::Array(methods.clone()),
                ips_value.clone(),
                Value::Array(attributes.clone()),
            ]))
        );

        if let Some((_, r)) = self.state().request_matchers.iter().find(|(i, _)| *i == id) {
            return Ok(r.clone());
        }

        let mut arguments = PhpArray::new();
        let mut add =
            |container: &mut ContainerBuilder, class: &str, argument: Value| -> Result<()> {
                let lid = format!(
                    ".security.request_matcher.{}",
                    ContainerBuilder::hash(&Value::Array(php_array![class, argument.clone()]))
                );
                if !container.has_definition(&lid) {
                    container
                        .register(&lid, Some(class))?
                        .set_arguments(php_array![argument]);
                }
                let _ = arguments.push(ref_value(&lid));
                Ok(())
            };
        if !methods.is_empty() {
            add(container, METHOD_REQUEST_MATCHER, Value::Array(methods))?;
        }
        if path.is_truthy() {
            add(container, PATH_REQUEST_MATCHER, path.clone())?;
        }
        if host.is_truthy() {
            add(container, HOST_REQUEST_MATCHER, host.clone())?;
        }
        if ips.is_some_and(|i| !i.is_empty()) {
            add(container, IPS_REQUEST_MATCHER, ips_value)?;
        }
        if !attributes.is_empty() {
            add(
                container,
                ATTRIBUTES_REQUEST_MATCHER,
                Value::Array(attributes.clone()),
            )?;
        }
        if port.is_truthy() {
            add(container, PORT_REQUEST_MATCHER, port.clone())?;
        }

        container
            .register(&id, Some(CHAIN_REQUEST_MATCHER))?
            .set_arguments(php_array![Value::Array(arguments)]);

        let reference = Reference::new(id.clone());
        self.state().request_matchers.push((id, reference.clone()));
        Ok(reference)
    }
}

/// `createStrategyDefinition()`.
#[expect(clippy::fn_params_excessive_bools, reason = "upstream's signature")]
fn create_strategy_definition(
    strategy: &str,
    allow_if_all_abstain_decisions: bool,
    allow_if_equal_granted_denied_decisions: bool,
) -> Result<Definition> {
    let all = Value::Bool(allow_if_all_abstain_decisions);
    Ok(match strategy {
        MainConfiguration::STRATEGY_AFFIRMATIVE => {
            Definition::new(Some(AFFIRMATIVE_STRATEGY), php_array![all])
        }
        MainConfiguration::STRATEGY_CONSENSUS => Definition::new(
            Some(CONSENSUS_STRATEGY),
            php_array![all, Value::Bool(allow_if_equal_granted_denied_decisions)],
        ),
        MainConfiguration::STRATEGY_UNANIMOUS => {
            Definition::new(Some(UNANIMOUS_STRATEGY), php_array![all])
        }
        MainConfiguration::STRATEGY_PRIORITY => {
            Definition::new(Some(PRIORITY_STRATEGY), php_array![all])
        }
        _ => {
            return Err(invalid_configuration(format!(
                "The strategy \"{strategy}\" is not supported."
            )));
        }
    })
}

/// `createRoleHierarchy()`.
fn create_role_hierarchy(config: &PhpArray, container: &mut ContainerBuilder) -> Result<()> {
    let hierarchy = get(config, "role_hierarchy");
    if !hierarchy.is_truthy() {
        container.remove_definition("security.access.role_hierarchy_voter");

        return Ok(());
    }

    container.set_parameter("security.role_hierarchy.roles", hierarchy.clone())?;
    container.remove_definition("security.access.simple_role_voter");
    Ok(())
}

/// The firewalls of a context use the same token, so ending it on any of
/// them clears all the remember-me cookies of the context.
fn clear_remember_me_cookies_of_contexts(
    container: &ContainerBuilder,
    firewalls_by_context: &[(String, Vec<String>)],
) -> Result<()> {
    for (_, names) in firewalls_by_context {
        for name in names {
            let listener_id = format!("security.listener.remember_me.{name}");
            if !container.has_definition(&listener_id) {
                continue;
            }
            let listener = container.get_definition(&listener_id)?;
            for other_name in names.iter().filter(|other| *other != name) {
                for event in [LOGOUT_EVENT, TOKEN_DEAUTHENTICATED_EVENT] {
                    listener.add_tag(
                        "kernel.event_listener",
                        php_array![
                            "dispatcher" => format!("security.event_dispatcher.{other_name}"),
                            "event" => event,
                            "method" => "clearCookie",
                        ],
                    );
                }
            }
        }
    }
    Ok(())
}

/// `createMissingUserProvider()`.
fn create_missing_user_provider(
    container: &mut ContainerBuilder,
    id: &str,
    factory_key: &str,
) -> Result<String> {
    let user_provider = format!("security.user.provider.missing.{factory_key}");
    let definition = Definition::child("security.user.provider.missing");
    definition.replace_argument(0, Value::from(id))?;
    container.set_definition(&user_provider, definition)?;

    Ok(user_provider)
}

/// The user checker listeners of `createFirewall()`, and its checks of the
/// options that need a stateless or a stateful firewall.
fn create_user_checker_listeners(
    container: &mut ContainerBuilder,
    id: &str,
    firewall: &PhpArray,
    firewall_event_dispatcher_id: &str,
    user_class: &str,
    hash_ldap_passwords: bool,
) -> Result<()> {
    let user_checker = ref_value(&format!("security.user_checker.{id}"));
    let stateless = get(firewall, "stateless").is_truthy();
    let expose_security_errors = ExposeSecurityLevel::from_value(
        &container.get_parameter(".security.authentication.expose_security_errors")?,
    );
    let user_checker_listener = container.set_definition(
        &format!("security.listener.user_checker.{id}"),
        Definition::child("security.listener.user_checker"),
    )?;
    user_checker_listener.replace_argument(0, user_checker.clone())?;
    user_checker_listener.add_tag(
        "kernel.event_subscriber",
        php_array!["dispatcher" => firewall_event_dispatcher_id],
    );

    // when account status errors are exposed, the response already tells why the user was rejected
    if expose_security_errors == Some(ExposeSecurityLevel::None) {
        user_checker_listener.replace_argument(1, ref_value("security.password_hasher_factory"))?;
        user_checker_listener.replace_argument(2, Value::Bool(hash_ldap_passwords))?;
    }

    // when all security errors are exposed, the response already tells whether the user exists
    if expose_security_errors != Some(ExposeSecurityLevel::All) {
        container
            .set_definition(
                &format!("security.listener.user_not_found_password_check.{id}"),
                Definition::child("security.listener.user_not_found_password_check"),
            )?
            .replace_argument(1, Value::from(user_class))?
            .replace_argument(2, Value::Bool(hash_ldap_passwords))?
            .add_tag(
                "kernel.event_subscriber",
                php_array!["dispatcher" => firewall_event_dispatcher_id],
            );
    }

    let enabled = |authenticator: &str, option: &str| {
        get(&array(&array(firewall, authenticator), option), "enabled").is_truthy()
    };
    if enabled("access_token", "dpop") && !stateless {
        return Err(invalid_configuration(format!(
            "The \"dpop\" option of the \"access_token\" authenticator requires the \"{id}\" firewall to be stateless, as a stateful one stores the authenticated token in the session: the session cookie alone would then be accepted for an access token bound to a key, which is what the binding is there to prevent."
        )));
    }

    if stateless && enabled("oidc_login", "backchannel_logout") {
        return Err(invalid_configuration(format!(
            "The OIDC \"backchannel_logout\" option of the \"{id}\" firewall requires a stateful firewall, as a stateless one restores no token from a session and would record the end of a provider session without ever refusing a login for it."
        )));
    }

    if get(firewall, "user_checker_on_refresh").is_truthy() {
        if stateless {
            return Err(invalid_configuration(format!(
                "The \"user_checker_on_refresh\" option of the \"{id}\" firewall requires a stateful firewall, as a stateless one never refreshes the user from a session."
            )));
        }

        container
            .set_definition(
                &format!("security.listener.user_checker_on_refresh.{id}"),
                Definition::child("security.listener.user_checker_on_refresh"),
            )?
            .replace_argument(0, user_checker)?
            .add_tag(
                "kernel.event_listener",
                php_array![
                    "dispatcher" => firewall_event_dispatcher_id,
                    "event" => CHECK_REFRESHED_USER_EVENT,
                ],
            );
    }
    Ok(())
}

/// `getUserClass()`: the class of the users of a provider, or of the first
/// provider of a chain whose class is known.
fn get_user_class(providers: &PhpArray, name: &str, visited: &mut Vec<String>) -> String {
    let provider = match get(providers, name) {
        Value::Null => array(providers, &underscore(name)),
        provider => provider.as_array().cloned().unwrap_or_default(),
    };

    if isset(&provider, "memory") {
        return IN_MEMORY_USER.to_owned();
    }

    let entity = array(&provider, "entity");
    if isset(&entity, "class") {
        return string(get(&entity, "class"));
    }

    visited.push(name.to_owned());
    for member in array(&array(&provider, "chain"), "providers").values() {
        let member = string(member);
        if !visited.contains(&member) {
            // `$visited` is passed by value: a member does not see its siblings
            let class = get_user_class(providers, &member, &mut visited.clone());
            if class != PASSWORD_AUTHENTICATED_USER_INTERFACE {
                return class;
            }
        }
    }

    PASSWORD_AUTHENTICATED_USER_INTERFACE.to_owned()
}

/// `registerCsrfTokenManager()`.
fn register_csrf_token_manager(
    container: &ContainerBuilder,
    firewall_name: &str,
    token_id: &str,
    token_manager_id: &str,
) -> Result<()> {
    if token_manager_id == "security.csrf.token_manager" {
        // the decorated manager already handles the token ids that have no dedicated manager
        return Ok(());
    }

    let locator = container.get_definition("security.csrf_token_manager_locator")?;
    let mut token_managers = locator.argument(0)?.as_array().cloned().unwrap_or_default();

    if isset(&token_managers, token_id) {
        let configured = ServiceClosureArgument::from_value(get(&token_managers, token_id))
            .and_then(|closure| {
                let value = closure.value();
                Reference::from_value(&value).cloned()
            });
        if configured.is_none_or(|reference| reference.id() != token_manager_id) {
            return Err(invalid_configuration(format!(
                "The \"{firewall_name}\" firewall configures a \"csrf_token_manager\" for the \"{token_id}\" token id, but another firewall already configured a different one. Give them distinct \"csrf_token_id\" values."
            )));
        }
    } else {
        token_managers.insert(
            token_id,
            ServiceClosureArgument::new(ref_value(token_manager_id)).to_value(),
        );
    }

    locator.replace_argument(0, Value::Array(token_managers))?;
    Ok(())
}

/// `createHashers()`.
fn create_hashers(
    hashers: &PhpArray,
    container: &mut ContainerBuilder,
    classes: &ClassRegistry,
    framework_test: bool,
) -> Result<()> {
    let mut hasher_map = PhpArray::new();
    for (class, hasher) in hashers.iter() {
        let mut hasher = hasher.as_array().cloned().unwrap_or_default();
        if framework_test {
            // the lowest values that bcrypt and argon2 accept
            for (option, cost) in [("cost", 4), ("time_cost", 3), ("memory_cost", 10)] {
                if !isset(&hasher, option) {
                    hasher.insert(option, Value::Int(cost));
                }
            }
        }

        hasher_map.insert(class.clone(), create_hasher(hasher)?);
        // The key is not a class, so we register an alias for argument to
        // ease getting the hasher
        let class = string(&class.to_value());
        if classes.class(&class).is_none() {
            let id = format!("security.password_hasher.{class}");
            container
                .register(&id, Some(PASSWORD_HASHER_INTERFACE))?
                .set_factory(Value::Array(php_array![
                    ref_value("security.password_hasher_factory"),
                    "getPasswordHasher"
                ]))
                .set_argument(0, Value::from(class.as_str()));
            container.register_alias_for_argument(
                &id,
                PASSWORD_HASHER_INTERFACE,
                Some(&class),
                None,
            )?;
        }
    }

    container
        .get_definition("security.password_hasher_factory")?
        .set_arguments(php_array![Value::Array(hasher_map)]);
    Ok(())
}

/// `createHasher()`: a hasher service reference or its configuration.
fn create_hasher(mut config: PhpArray) -> Result<Value> {
    // a custom hasher service
    if isset(&config, "id") {
        let reference = ref_value(&string(get(&config, "id")));
        return Ok(if get(&config, "migrate_from").is_truthy() {
            Value::Array(php_array![
                "instance" => reference,
                "migrate_from" => get(&config, "migrate_from").clone(),
            ])
        } else {
            reference
        });
    }

    if get(&config, "migrate_from").is_truthy() {
        return Ok(Value::Array(config));
    }

    let algorithm = string(get(&config, "algorithm"));
    match algorithm.as_str() {
        // plaintext hasher
        "plaintext" => Ok(Value::Array(php_array![
            "class" => PLAINTEXT_PASSWORD_HASHER,
            "arguments" => php_array![get(&config, "ignore_case").clone()],
        ])),
        // pbkdf2 hasher
        "pbkdf2" => Ok(Value::Array(php_array![
            "class" => PBKDF2_PASSWORD_HASHER,
            "arguments" => php_array![
                get(&config, "hash_algorithm").clone(),
                get(&config, "encode_as_base64").clone(),
                get(&config, "iterations").clone(),
                get(&config, "key_length").clone(),
            ],
        ])),
        // bcrypt hasher
        "bcrypt" => {
            config.insert("algorithm", Value::from("native"));
            config.insert("native_algorithm", Value::from(PASSWORD_BCRYPT));
            create_hasher(config)
        }
        // Argon2i hasher: libsodium has Argon2id, so PASSWORD_ARGON2I
        "argon2i" => {
            config.insert("algorithm", Value::from("native"));
            config.insert("native_algorithm", Value::from(PASSWORD_ARGON2I));
            create_hasher(config)
        }
        "argon2id" => {
            config.insert("algorithm", Value::from("sodium"));
            create_hasher(config)
        }
        "native" => {
            let mut arguments = php_array![
                get(&config, "time_cost").clone(),
                memory_cost(&config),
                get(&config, "cost").clone(),
            ];
            if isset(&config, "native_algorithm") {
                arguments.insert(3, get(&config, "native_algorithm").clone());
            }
            Ok(Value::Array(php_array![
                "class" => NATIVE_PASSWORD_HASHER,
                "arguments" => arguments,
            ]))
        }
        "sodium" => Ok(Value::Array(php_array![
            "class" => SODIUM_PASSWORD_HASHER,
            "arguments" => php_array![get(&config, "time_cost").clone(), memory_cost(&config)],
        ])),
        // run-time configured hasher
        _ => Ok(Value::Array(config)),
    }
}

/// `(($config['memory_cost'] ?? 0) << 10) ?: null`.
fn memory_cost(config: &PhpArray) -> Value {
    let cost = match get(config, "memory_cost") {
        Value::Int(i) => *i,
        Value::Null => 0,
        v => string(v).trim().parse::<i64>().unwrap_or(0),
    };
    let shifted = cost.wrapping_shl(10);
    if shifted == 0 {
        Value::Null
    } else {
        Value::Int(shifted)
    }
}

/// `getUserProviderId()`.
fn get_user_provider_id(name: &str) -> String {
    format!("security.user.provider.concrete.{}", name.to_lowercase())
}

/// `createExceptionListener()`.
///
/// When neither the firewall nor the application configures an access
/// denied handler or an access denied URL, the listener falls back on the
/// `security.fallback_access_denied_handler.<firewall>` handler an
/// authenticator factory of that firewall may have registered, as
/// `AccessTokenFactory` does to answer the RFC 6750 §3.1 challenge. That
/// handler hands back every denial no scope took part in, so an
/// application-wide handler keeps answering those, and an application-wide
/// URL keeps being rendered.
fn create_exception_listener(
    container: &mut ContainerBuilder,
    config: &PhpArray,
    id: &str,
    default_entry_point: Option<&str>,
    stateless: bool,
) -> Result<String> {
    let exception_listener_id = format!("security.exception_listener.{id}");
    let listener = container.set_definition(
        &exception_listener_id,
        Definition::child("security.exception_listener"),
    )?;
    listener.replace_argument(3, Value::from(id))?;
    listener.replace_argument(4, default_entry_point.map_or(Value::Null, ref_value))?;
    listener.replace_argument(8, Value::Bool(stateless))?;

    if isset(config, "re_authentication_entry_point") {
        if stateless {
            return Err(invalid_configuration(format!(
                "The \"re_authentication_entry_point\" option cannot be used on the stateless firewall \"{id}\": it has no session to record when the user authenticated, so IS_AUTHENTICATED_RECENTLY is always denied and re-authentication would loop."
            )));
        }

        // allow it to be configured by authenticator key (e.g. "form_login"), as the entry point
        let entry_point = string(get(config, "re_authentication_entry_point"));
        let indexed = container.get_parameter(&format!("security.{id}._indexed_authenticators"))?;
        let entry_point = indexed
            .as_array()
            .filter(|indexed| isset(indexed, &entry_point))
            .map_or_else(
                || entry_point.clone(),
                |indexed| string(get(indexed, &entry_point)),
            );
        listener.replace_argument(9, ref_value(&entry_point))?;
    }

    let fallback_handler_id = format!("security.fallback_access_denied_handler.{id}");
    // access denied handler setup
    if isset(config, "access_denied_handler") {
        listener.replace_argument(6, ref_value(&string(get(config, "access_denied_handler"))))?;
    } else if isset(config, "access_denied_url") {
        listener.replace_argument(5, get(config, "access_denied_url").clone())?;
    } else if !container
        .get_parameter("security.access.denied_url")?
        .is_truthy()
        && container.has_definition(&fallback_handler_id)
    {
        listener.replace_argument(6, ref_value(&fallback_handler_id))?;
    }

    Ok(exception_listener_id)
}

/// `createSwitchUserListener()`.
fn create_switch_user_listener(
    container: &mut ContainerBuilder,
    id: &str,
    config: &PhpArray,
    default_provider: Option<&str>,
    stateless: bool,
) -> Result<String> {
    let user_provider = if isset(config, "provider") {
        Some(get_user_provider_id(&string(get(config, "provider"))))
    } else {
        default_provider.map(str::to_owned)
    };

    let Some(user_provider) = user_provider.filter(|p| !p.is_empty()) else {
        return Err(invalid_configuration(format!(
            "Not configuring explicitly the provider for the \"switch_user\" listener on \"{id}\" firewall is ambiguous as there is more than one registered provider."
        )));
    };
    if stateless && !get(config, "target_route").is_null() {
        return Err(invalid_configuration(format!(
            "Cannot set a \"target_route\" for the \"switch_user\" listener on the \"{id}\" firewall as it is stateless."
        )));
    }

    let switch_user_listener_id = format!("security.authentication.switchuser_listener.{id}");
    let listener = container.set_definition(
        &switch_user_listener_id,
        Definition::child("security.authentication.switchuser_listener"),
    )?;
    listener.replace_argument(1, ref_value(&user_provider))?;
    listener.replace_argument(2, ref_value(&format!("security.user_checker.{id}")))?;
    listener.replace_argument(3, Value::from(id))?;
    listener.replace_argument(6, get(config, "parameter").clone())?;
    listener.replace_argument(7, get(config, "role").clone())?;
    listener.replace_argument(9, Value::Bool(stateless))?;
    listener.replace_argument(11, get(config, "target_route").clone())?;
    listener.replace_argument(13, get(config, "path").clone())?;

    if get(config, "enable_csrf").is_truthy() {
        let token_manager = string(get(config, "csrf_token_manager"));
        listener.replace_argument(14, ref_value(&token_manager))?;
        listener.replace_argument(15, get(config, "csrf_parameter").clone())?;
        listener.replace_argument(16, get(config, "csrf_token_id").clone())?;

        register_csrf_token_manager(
            container,
            id,
            &string(get(config, "csrf_token_id")),
            &token_manager,
        )?;
    }

    Ok(switch_user_listener_id)
}

/// `isValidIps()`.
fn is_valid_ips(ips: &str) -> bool {
    let ips_list: Vec<String> = crate::php::split_commas(ips.as_bytes())
        .into_iter()
        .map(|s| String::from_utf8_lossy(s.as_bytes()).into_owned())
        .collect();

    if ips_list.is_empty() {
        return false;
    }

    ips_list.iter().all(|cidr| is_valid_ip(cidr))
}

/// `isValidIp()`: an IP address, or one with a netmask in range.
fn is_valid_ip(cidr: &str) -> bool {
    let cidr_parts: Vec<&str> = cidr.split('/').collect();

    if cidr_parts.len() == 1 {
        return cidr_parts[0].parse::<IpAddr>().is_ok();
    }

    let ip = cidr_parts[0];
    let netmask = cidr_parts[1];

    if netmask.is_empty() || !netmask.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let netmask: u128 = netmask.parse().unwrap_or(u128::MAX);

    if ip.parse::<Ipv4Addr>().is_ok() {
        return netmask <= 32;
    }

    if ip.parse::<Ipv6Addr>().is_ok() {
        return netmask <= 128;
    }

    false
}

/// `createLogoutUrisParameter()`.
fn create_logout_uris_parameter(
    firewalls_config: &PhpArray,
    container: &mut ContainerBuilder,
) -> Result<()> {
    let mut logout_uris = PhpArray::new();
    for (name, config) in firewalls_config.iter() {
        let path = config
            .as_array()
            .map(|c| array(c, "logout"))
            .map_or(Value::Null, |l| get(&l, "path").clone());
        if !path.is_truthy() {
            continue;
        }

        if string(&path).starts_with('/') {
            logout_uris.insert(name.clone(), path);
        }
    }

    container.set_parameter("security.logout_uris", Value::Array(logout_uris))
}

/// The loader of the service files, over the shared container.
struct Ctx {
    shared: SharedContainer,
    classes: Arc<ClassRegistry>,
    loader: Arc<PhpFileLoader>,
}

impl Ctx {
    /// `new PhpFileLoader($container, new FileLocator(\dirname(__DIR__).'/Resources/config'))`.
    fn new(shared: &SharedContainer) -> Self {
        let classes = lock(shared).class_registry();
        let dir = format!("vendor://{CONFIG_DIR}");
        let loader = PhpFileLoader::new(
            shared.clone(),
            Arc::new(FileLocator::new([dir.as_bytes()])),
            None,
            false,
        );
        for (path, php) in php_files() {
            loader.register(&path, php);
        }
        Self {
            shared: shared.clone(),
            classes,
            loader,
        }
    }

    fn c(&self) -> MutexGuard<'_, ContainerBuilder> {
        lock(&self.shared)
    }

    /// `$loader->load($file)`.
    fn load(&self, file: &str) -> Result<()> {
        self.loader
            .load(&Value::from(file), None)
            .map(|_| ())
            .map_err(|e| from_config_error(&e))
    }
}

impl ExtensionInterface for SecurityExtension {
    fn class(&self) -> &str {
        CLASS
    }

    /// `load($configs, $container)`.
    fn load(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        with_shared(container, |shared| self.load_shared(configs, shared))
    }

    /// `getAlias()`: "security", by the naming convention.
    fn get_alias(&self) -> String {
        "security".to_owned()
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    /// `prepend()`: the factories that prepend configuration.
    fn prepend(&self, container: &mut ContainerBuilder) -> Option<Result<()>> {
        Some(self.prepend_factories(container))
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_processed_configs(&self) -> Option<Vec<PhpArray>> {
        Some(self.base.get_processed_configs())
    }

    fn get_configuration_class(
        &self,
        _config: &[Value],
        _container: &mut ContainerBuilder,
    ) -> Option<String> {
        Some(main_configuration::CLASS.to_owned())
    }

    /// `getConfiguration($config, $container)`: a [`MainConfiguration`]
    /// of the factories.
    fn get_configuration(
        &self,
        _config: &[Value],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(self.configuration()))
    }
}

/// `$authenticationProviders[$authenticator] = $authenticator`.
fn add_authentication_provider(providers: &mut Vec<(String, String)>, authenticator: &str) {
    if !providers
        .iter()
        .any(|(original, _)| original == authenticator)
    {
        providers.push((authenticator.to_owned(), authenticator.to_owned()));
    }
}
