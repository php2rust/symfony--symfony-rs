//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\MainConfiguration.php:
//! the `security` configuration tree.
//!
//! `required_badges` accepts the badge classes of symfony/security-http
//! (by their full or short name): PHP's `class_exists()` also accepts any
//! other loaded class, which a Rust build cannot look up.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/MainConfiguration.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_config::definition::builder::{ArrayNodeDefinition, ExprType, TreeBuilder};
use symfony_config::{Class, ConfigurationInterface, Error};
use symfony_deprecation_contracts::trigger_deprecation;
use symfony_security_http::authentication::ExposeSecurityLevel;
use symfony_security_http::authentication::expose_security_level::EXPOSE_SECURITY_LEVEL;

use super::security::factory::AuthenticatorFactoryInterface;
use super::security::user_provider::UserProviderFactoryInterface;
use crate::php::{isset, isset_in, split_commas_value};

/// `MainConfiguration::class`.
pub const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\MainConfiguration";

/// `AuthenticationEntryPointInterface::class`.
const AUTHENTICATION_ENTRY_POINT_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\EntryPoint\\AuthenticationEntryPointInterface";

/// `ReAuthenticationEntryPointInterface::class`.
const RE_AUTHENTICATION_ENTRY_POINT_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\EntryPoint\\ReAuthenticationEntryPointInterface";

/// The badge namespace `required_badges` completes short names with.
const BADGE_NAMESPACE: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\";

/// The badge classes of symfony/security-http.
const BADGES: &[&str] = &[
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\AuthenticationMethodBadge",
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\CsrfTokenBadge",
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\PasswordUpgradeBadge",
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\PreAuthenticatedUserBadge",
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\RememberMeBadge",
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\UserBadge",
];

/// The root node, `security`.
type Root = ArrayNodeDefinition<TreeBuilder>;

/// `class MainConfiguration implements ConfigurationInterface`.
#[derive(Debug, Clone)]
pub struct MainConfiguration {
    factories: Vec<Arc<dyn AuthenticatorFactoryInterface>>,
    user_provider_factories: Vec<Arc<dyn UserProviderFactoryInterface>>,
}

impl MainConfiguration {
    /// `MainConfiguration::STRATEGY_AFFIRMATIVE`.
    pub const STRATEGY_AFFIRMATIVE: &'static str = "affirmative";
    /// `MainConfiguration::STRATEGY_CONSENSUS`.
    pub const STRATEGY_CONSENSUS: &'static str = "consensus";
    /// `MainConfiguration::STRATEGY_UNANIMOUS`.
    pub const STRATEGY_UNANIMOUS: &'static str = "unanimous";
    /// `MainConfiguration::STRATEGY_PRIORITY`.
    pub const STRATEGY_PRIORITY: &'static str = "priority";

    /// `new MainConfiguration($factories, $userProviderFactories)`.
    pub fn new(
        factories: Vec<Arc<dyn AuthenticatorFactoryInterface>>,
        user_provider_factories: Vec<Arc<dyn UserProviderFactoryInterface>>,
    ) -> Self {
        Self {
            factories,
            user_provider_factories,
        }
    }

    fn get_access_decision_strategies() -> Vec<Value> {
        [
            Self::STRATEGY_AFFIRMATIVE,
            Self::STRATEGY_CONSENSUS,
            Self::STRATEGY_UNANIMOUS,
            Self::STRATEGY_PRIORITY,
        ]
        .into_iter()
        .map(Value::from)
        .collect()
    }
}

impl ConfigurationInterface for MainConfiguration {
    /// `getConfigTreeBuilder()`.
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, Error> {
        let tb = TreeBuilder::new("security")?;
        let root_node = tb.get_root_node();

        let children = root_node
            .doc_url(
                "https://symfony.com/doc/{version:major}.{version:minor}/reference/configuration/security.html",
                Some("symfony/security-bundle"),
            )?
            .children();
        children
            .scalar_node("access_denied_url")?
            .default_null()?
            .example("/foo/error403")?
            .end()
            .integer_node("recent_authentication_lifetime")?
            .min(1)?
            .default_value(Value::Int(2 * 3600))?
            .info("Number of seconds an interactive authentication keeps granting IS_AUTHENTICATED_RECENTLY. Use it to make sensitive actions require the user to authenticate again.")
            .example("600")?
            .end()
            .integer_node("very_recent_authentication_lifetime")?
            .min(1)?
            .default_value(Value::Int(5 * 60))?
            .info("Number of seconds an interactive authentication keeps granting IS_AUTHENTICATED_VERY_RECENTLY, a stricter bar than IS_AUTHENTICATED_RECENTLY for the most sensitive actions.")
            .example("60")?
            .end()
            .enum_node("session_fixation_strategy")?
            .values(vec![
                Value::from("none"),
                Value::from("migrate"),
                Value::from("invalidate"),
            ])?
            .default_value(Value::from("migrate"))?
            .end()
            .enum_node("expose_security_errors")?
            .resolves_at_compile_time(true)
            .enum_fqcn(EXPOSE_SECURITY_LEVEL, &ExposeSecurityLevel::registry())?
            .cannot_be_empty()?
            .default_value(ExposeSecurityLevel::None.to_value())?
            .end()
            .boolean_node("erase_credentials")?
            .default_true()?
            .set_deprecated(
                "symfony/security-bundle",
                "8.1",
                "Setting the \"%path%.%node%\" configuration option is deprecated. It will be removed in Symfony 9.0, as the \"eraseCredentials()\" method was removed in Symfony 8.0.",
            )
            .end()
            .array_node("access_decision_manager", None)?
            .add_defaults_if_not_set()
            .children()
            .enum_node("strategy")?
            .resolves_at_compile_time(true)
            .values(Self::get_access_decision_strategies())?
            .end()
            .scalar_node("service")?
            .resolves_at_compile_time(true)
            .end()
            .scalar_node("strategy_service")?
            .resolves_at_compile_time(true)
            .end()
            .boolean_node("allow_if_all_abstain")?
            .resolves_at_compile_time(true)
            .default_false()?
            .end()
            .boolean_node("allow_if_equal_granted_denied")?
            .resolves_at_compile_time(true)
            .default_true()?
            .end()
            .end()
            .validate()
            .if_true_with(|v| isset_in(v, "strategy") && isset_in(v, "service"))
            .then_invalid("\"strategy\" and \"service\" cannot be used together.")
            .end()?
            .validate()
            .if_true_with(|v| isset_in(v, "strategy") && isset_in(v, "strategy_service"))
            .then_invalid("\"strategy\" and \"strategy_service\" cannot be used together.")
            .end()?
            .validate()
            .if_true_with(|v| isset_in(v, "service") && isset_in(v, "strategy_service"))
            .then_invalid("\"service\" and \"strategy_service\" cannot be used together.")
            .end()?
            .end()
            .end();

        add_password_hashers_section(&root_node)?;
        self.add_providers_section(&root_node)?;
        self.add_firewalls_section(&root_node)?;
        add_access_control_section(&root_node)?;
        add_role_hierarchy_section(&root_node)?;

        Ok(tb)
    }
}

fn add_role_hierarchy_section(root_node: &Root) -> Result<(), Error> {
    root_node
        .children()
        .array_node("role_hierarchy", Some("role"))?
        .normalize_keys(false)
        .use_attribute_as_key("id", true)
        .array_prototype()?
        .perform_no_deep_merging()
        .before_normalization()
        .if_string()
        .then(|v| Ok(split_commas_value(&v)))
        .end()?
        .prototype("scalar")?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

fn add_access_control_section(root_node: &Root) -> Result<(), Error> {
    let rule = root_node
        .children()
        .array_node("access_control", Some("rule"))?
        .cannot_be_overwritten(true)
        .array_prototype()?;
    rule.before_normalization()
        .if_array()
        .then(|v| {
            if isset_in(&v, "allow_if") && (isset_in(&v, "roles") || isset_in(&v, "role")) {
                trigger_deprecation(
                    b"symfony/security-bundle",
                    b"8.2",
                    b"Configuring both an access control rule \"allow_if\" and \"roles\" is deprecated, update \"allow_if\" instead.",
                );
            }

            Ok(v)
        })
        .end()?;
    rule.children()
        .scalar_node("request_matcher")?
        .resolves_at_compile_time(true)
        .default_null()?
        .end()
        .scalar_node("requires_channel")?
        .default_null()?
        .end()
        .scalar_node("path")?
        .default_null()?
        .info("Use the urldecoded format.")
        .example("^/path to resource/")?
        .end()
        .scalar_node("host")?
        .default_null()?
        .end()
        .integer_node("port")?
        .resolves_at_compile_time(true)
        .default_null()?
        .end()
        .array_node("ips", Some("ip"))?
        .accept_and_wrap(&[ExprType::String], None)?
        .prototype("scalar")?
        .end()
        .end()
        .array_node("attributes", Some("attribute"))?
        .normalize_keys(false)
        .use_attribute_as_key("key", true)
        .prototype("scalar")?
        .end()
        .end()
        .scalar_node("route")?
        .default_null()?
        .end()
        .array_node("methods", Some("method"))?
        .resolves_at_compile_time(true)
        .before_normalization()
        .if_string()
        .then(|v| Ok(split_commas_value(&v)))
        .end()?
        .prototype("scalar")?
        .end()
        .end()
        .scalar_node("allow_if")?
        .before_normalization()
        .if_true_with(|v| matches!(v, Value::Bool(_)))
        .then(|v| Ok(Value::from(if v.is_truthy() { "true" } else { "false" })))
        .end()?
        .default_null()?
        .end()
        .array_node("roles", Some("role"))?
        .before_normalization()
        .if_string()
        .then(|v| Ok(split_commas_value(&v)))
        .end()?
        .prototype("scalar")?
        .end()
        .validate()
        .if_true_with(|v| v.as_array().is_some_and(|v| v.len() > 1))
        .then(|v| {
            trigger_deprecation(
                b"symfony/security-bundle",
                b"8.2",
                b"Configuring an access control rule with many \"roles\" is deprecated, use \"allow_if\" or role hierarchy instead.",
            );

            Ok(v)
        })
        .end()?
        .end()
        .end();
    Ok(())
}

/// The `beforeNormalization()` of the logout and switch user configurations: a CSRF token
/// manager enables CSRF, and enabled CSRF gets the default manager.
fn normalize_csrf(v: Value) -> Value {
    let Value::Array(mut v) = v else {
        return v;
    };
    if isset(&v, "csrf_token_manager") {
        if !isset(&v, "enable_csrf") {
            v.insert("enable_csrf", Value::Bool(true));
        }
    } else if v
        .get(&Key::from("enable_csrf"))
        .is_some_and(Value::is_truthy)
    {
        v.insert(
            "csrf_token_manager",
            Value::from("security.csrf.token_manager"),
        );
    }
    Value::Array(v)
}

/// `$v ? array_map('trim', explode(',', $v)) : []`.
fn split_clear_site_data(v: Value) -> Value {
    if !v.is_truthy() {
        return Value::Array(PhpArray::new());
    }
    let Value::String(s) = &v else {
        return v;
    };
    Value::Array(PhpArray::list(s.as_bytes().split(|b| *b == b',').map(
        |part| {
            Value::String(PhpString::from(
                part.trim_ascii_start_php().trim_ascii_end_php(),
            ))
        },
    )))
}

/// PHP's `trim()` characters: `" \t\n\r\0\x0B"`.
trait PhpTrim {
    fn trim_ascii_start_php(&self) -> &[u8];
    fn trim_ascii_end_php(&self) -> &[u8];
}

const fn is_trim_char(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b)
}

impl PhpTrim for [u8] {
    fn trim_ascii_start_php(&self) -> &[u8] {
        let start = self
            .iter()
            .position(|b| !is_trim_char(*b))
            .unwrap_or(self.len());
        &self[start..]
    }

    fn trim_ascii_end_php(&self) -> &[u8] {
        let end = self
            .iter()
            .rposition(|b| !is_trim_char(*b))
            .map_or(0, |i| i + 1);
        &self[..end]
    }
}

/// `required_badges`: each badge as a class name, a short name completed
/// with the badge namespace, or an `InvalidConfigurationException`.
fn validate_required_badges(v: Value) -> Result<Value, Error> {
    let Value::Array(badges) = v else {
        return Ok(v);
    };
    let mut resolved = PhpArray::new();
    for (key, badge) in badges.iter() {
        let name = badge.to_php_string().map_or_else(String::new, |s| {
            String::from_utf8_lossy(s.as_bytes()).into_owned()
        });
        let found = if class_exists(&name) {
            Some(name.clone())
        } else if !name.contains('\\') && class_exists(&format!("{BADGE_NAMESPACE}{name}")) {
            Some(format!("{BADGE_NAMESPACE}{name}"))
        } else {
            None
        };
        let Some(class) = found else {
            return Err(Error::new(
                Class::InvalidConfiguration,
                format!(
                    "Undefined security Badge class \"{name}\" set in \"security.firewall.required_badges\"."
                ),
            ));
        };
        // A found class keeps the value as given (class names are
        // case-insensitive in PHP).
        let value = if class == name {
            badge.clone()
        } else {
            Value::from(class)
        };
        resolved.insert(key.clone(), value);
    }
    Ok(Value::Array(resolved))
}

/// `class_exists($class)` among the badge classes.
fn class_exists(class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    BADGES.iter().any(|b| b.eq_ignore_ascii_case(class))
}

/// The check of unreachable check paths: a factory's `check_path` that
/// is a path must match the firewall's pattern.
fn check_check_paths(firewall: Value, abstract_factory_keys: &[String]) -> Result<Value, Error> {
    let Value::Array(config) = &firewall else {
        return Ok(firewall);
    };
    let pattern = config
        .get(&Key::from("pattern"))
        .and_then(Value::to_php_string)
        .unwrap_or_default();
    for k in abstract_factory_keys {
        let Some(check_path) = config
            .get(&Key::from(k.as_str()))
            .and_then(Value::as_array)
            .and_then(|f| f.get(&Key::from("check_path")))
            .filter(|p| !p.is_null())
            .and_then(Value::to_php_string)
        else {
            continue;
        };
        if !check_path.as_bytes().contains(&b'/') {
            continue;
        }
        let mut regex = b"#".to_vec();
        regex.extend_from_slice(pattern.as_bytes());
        regex.push(b'#');
        let matched = php2rs_compatibility_tools::regex::Pcre::new(&regex)
            .ok()
            .and_then(|r| r.is_match(check_path.as_bytes()).ok())
            .unwrap_or(false);
        if !matched {
            return Err(Error::new(
                Class::Other {
                    class: "LogicException".to_owned(),
                    exception: true,
                },
                format!(
                    "The check_path \"{}\" for login method \"{k}\" is not matched by the firewall pattern \"{}\".",
                    String::from_utf8_lossy(check_path.as_bytes()),
                    String::from_utf8_lossy(pattern.as_bytes()),
                ),
            ));
        }
    }
    Ok(firewall)
}

impl MainConfiguration {
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn add_firewalls_section(&self, root_node: &Root) -> Result<(), Error> {
        let firewall = root_node
            .children()
            .array_node("firewalls", Some("firewall"))?
            .is_required()?
            .requires_at_least_one_element()
            .disallow_new_keys_in_subsequent_configs()
            .normalize_keys(false)
            .use_attribute_as_key("name", true)
            .array_prototype()?;
        let firewall_node_builder = firewall.children();

        firewall_node_builder
            .scalar_node("pattern")?
            .resolves_at_compile_time(true)
            .before_normalization()
            .if_array()
            .then(|v| {
                let parts: Vec<Vec<u8>> = v
                    .as_array()
                    .map_or_else(Vec::new, |a| {
                        a.values()
                            .map(|p| p.to_php_string().unwrap_or_default().as_bytes().to_vec())
                            .collect()
                    });
                let mut pattern = b"(?:".to_vec();
                pattern.extend_from_slice(&parts.join(&b"|"[..]));
                pattern.push(b')');
                Ok(Value::String(PhpString::from(pattern)))
            })
            .end()?
            .end()
            .scalar_node("host")?
            .end()
            .array_node("methods", None)?
            .resolves_at_compile_time(true)
            .before_normalization()
            .if_string()
            .then(|v| Ok(split_commas_value(&v)))
            .end()?
            .prototype("scalar")?
            .end()
            .end()
            .boolean_node("security")?
            .resolves_at_compile_time(true)
            .default_true()?
            .end()
            .scalar_node("user_checker")?
            .resolves_at_compile_time(true)
            .default_value(Value::from("security.user_checker"))?
            .treat_null_like(Value::from("security.user_checker"))
            .info("The UserChecker to use when authenticating users in this firewall.")
            .end()
            .boolean_node("user_checker_on_refresh")?
            .resolves_at_compile_time(true)
            .default_false()?
            .info("Whether to run this firewall's UserChecker again when the user is refreshed from the session, so that an account disabled during the session is rejected on the next request. It then runs on every request of this firewall, so enable it only if that checker is safe to call that often.")
            .end()
            .scalar_node("request_matcher")?
            .resolves_at_compile_time(true)
            .end()
            .scalar_node("access_denied_url")?
            .end()
            .scalar_node("access_denied_handler")?
            .resolves_at_compile_time(true)
            .end()
            .scalar_node("entry_point")?
            .resolves_at_compile_time(true)
            .info(format!(
                "An enabled authenticator name or a service id that implements \"{AUTHENTICATION_ENTRY_POINT_INTERFACE}\"."
            ))
            .end()
            .scalar_node("entry_point_path")?
            .info("A path, an absolute URL or a route name to redirect anonymous users to when they need to authenticate.")
            .end()
            .scalar_node("re_authentication_entry_point")?
            .resolves_at_compile_time(true)
            .info(format!(
                "An enabled authenticator name or a service id implementing \"{RE_AUTHENTICATION_ENTRY_POINT_INTERFACE}\", started when the vote denying access asks for a re-authentication. Defaults to the firewall entry point when it implements this interface."
            ))
            .end()
            .scalar_node("provider")?
            .resolves_at_compile_time(true)
            .end()
            .boolean_node("stateless")?
            .resolves_at_compile_time(true)
            .default_false()?
            .end()
            .boolean_node("lazy")?
            .resolves_at_compile_time(true)
            .default_false()?
            .end()
            .scalar_node("context")?
            .resolves_at_compile_time(true)
            .cannot_be_empty()?
            .end();

        let logout = firewall_node_builder
            .array_node("logout", None)?
            .treat_true_like(Value::Array(PhpArray::new()))
            .can_be_unset(true)
            .before_normalization()
            .if_array()
            .then(|v| Ok(normalize_csrf(v)))
            .end()?;
        logout
            .children()
            .boolean_node("enable_csrf")?
            .resolves_at_compile_time(true)
            .default_null()?
            .end()
            .scalar_node("csrf_token_id")?
            .default_value(Value::from("logout"))?
            .end()
            .scalar_node("csrf_parameter")?
            .default_value(Value::from("_csrf_token"))?
            .end()
            .scalar_node("csrf_token_manager")?
            .resolves_at_compile_time(true)
            .end()
            .scalar_node("path")?
            .resolves_at_compile_time(true)
            .default_value(Value::from("/logout"))?
            .end()
            .scalar_node("target")?
            .default_value(Value::from("/"))?
            .end()
            .boolean_node("invalidate_session")?
            .resolves_at_compile_time(true)
            .default_true()?
            .end()
            .array_node("clear_site_data", None)?
            .perform_no_deep_merging()
            .before_normalization()
            .if_string()
            .then(|v| Ok(split_clear_site_data(v)))
            .end()?
            .enum_prototype()?
            .values(
                [
                    "*",
                    "cache",
                    "cookies",
                    "storage",
                    "clientHints",
                    "executionContexts",
                    "prefetchCache",
                    "prerenderCache",
                ]
                .into_iter()
                .map(Value::from)
                .collect(),
            )?
            .end()
            .end()
            .end();
        logout
            .children()
            .array_node("delete_cookies", Some("delete_cookie"))?
            .normalize_keys(false)
            .accept_and_wrap(&[ExprType::String], None)?
            .before_normalization()
            .if_array()
            .then(|v| {
                let Value::Array(cookies) = v else {
                    return Ok(v);
                };
                let mut out = PhpArray::new();
                for (key, cookie) in cookies.iter() {
                    let cookie = if let Value::String(name) = cookie {
                        let mut named = PhpArray::new();
                        named.insert("name", Value::String(name.clone()));
                        Value::Array(named)
                    } else {
                        cookie.clone()
                    };
                    out.insert(key.clone(), cookie);
                }
                Ok(Value::Array(out))
            })
            .end()?
            .use_attribute_as_key("name", true)
            .array_prototype()?
            .children()
            .scalar_node("path")?
            .default_null()?
            .end()
            .scalar_node("domain")?
            .default_null()?
            .end()
            .scalar_node("secure")?
            .default_false()?
            .end()
            .scalar_node("samesite")?
            .default_null()?
            .end()
            .scalar_node("partitioned")?
            .default_false()?
            .end()
            .end()
            .end()
            .end()
            .end();

        firewall_node_builder
            .array_node("switch_user", None)?
            .can_be_unset(true)
            .before_normalization()
            .if_array()
            .then(|v| Ok(normalize_csrf(v)))
            .end()?
            .children()
            .scalar_node("provider")?
            .resolves_at_compile_time(true)
            .end()
            .scalar_node("parameter")?
            .default_value(Value::from("_switch_user"))?
            .end()
            .scalar_node("role")?
            .default_value(Value::from("ROLE_ALLOWED_TO_SWITCH"))?
            .end()
            .scalar_node("target_route")?
            .default_value(Value::Null)?
            .end()
            .scalar_node("path")?
            .default_null()?
            .cannot_be_empty()?
            .info("Restrict user switching to this path (a path or route name). Declaring the route POST-only is up to the application. The parameter is no longer read from the request headers in this mode.")
            .end()
            .boolean_node("enable_csrf")?
            .resolves_at_compile_time(true)
            .default_null()?
            .end()
            .scalar_node("csrf_token_id")?
            .default_value(Value::from("switch_user"))?
            .end()
            .scalar_node("csrf_parameter")?
            .default_value(Value::from("_csrf_token"))?
            .end()
            .scalar_node("csrf_token_manager")?
            .resolves_at_compile_time(true)
            .end()
            .end()
            .end()
            .array_node("required_badges", Some("required_badge"))?
            .info("A list of badges that must be present on the authenticated passport.")
            .validate()
            .always()
            .then(validate_required_badges)
            .end()?
            .prototype("scalar")?
            .end()
            .end();

        let mut abstract_factory_keys = Vec::new();
        for factory in &self.factories {
            let name = factory.get_key().replace('-', "_");
            let factory_node = firewall_node_builder
                .array_node(&name, None)?
                .can_be_unset(true);

            if factory.is_abstract_factory() {
                abstract_factory_keys.push(name);
            }

            factory.configure_firewall(&firewall.detached())?;
            factory.add_configuration(&factory_node.detached())?;
        }

        // check for unreachable check paths
        firewall
            .validate()
            .if_true_with(|v| {
                v.as_array().is_some_and(|f| {
                    f.get(&Key::from("security")).is_some_and(Value::is_truthy)
                        && isset(f, "pattern")
                        && !isset(f, "request_matcher")
                })
            })
            .then(move |firewall| check_check_paths(firewall, &abstract_factory_keys))
            .end()?
            .validate()
            .if_true_with(|v| isset_in(v, "entry_point") && isset_in(v, "entry_point_path"))
            .then_invalid("\"entry_point\" and \"entry_point_path\" cannot be used together.")
            .end()?;
        Ok(())
    }

    fn add_providers_section(&self, root_node: &Root) -> Result<(), Error> {
        let example = example_providers();
        let provider_node_builder = root_node
            .children()
            .array_node("providers", Some("provider"))?
            .example(example)?
            .requires_at_least_one_element()
            .normalize_keys(false)
            .use_attribute_as_key("name", true)
            .array_prototype()?;

        provider_node_builder
            .children()
            .scalar_node("id")?
            .resolves_at_compile_time(true)
            .end()
            .array_node("chain", None)?
            .children()
            .array_node("providers", Some("provider"))?
            .resolves_at_compile_time(true)
            .before_normalization()
            .if_string()
            .then(|v| Ok(split_commas_value(&v)))
            .end()?
            .prototype("scalar")?
            .end()
            .end()
            .end()
            .end()
            .end();

        for factory in &self.user_provider_factories {
            let name = factory.get_key().replace('-', "_");
            let factory_node = provider_node_builder
                .children()
                .array_node(&name, None)?
                .can_be_unset(true);

            factory.add_configuration(&factory_node.detached())?;
        }

        provider_node_builder
            .validate()
            .if_true_with(|v| v.as_array().is_some_and(|a| a.len() > 1))
            .then_invalid("You cannot set multiple provider types for the same provider")
            .end()?
            .validate()
            .if_true_with(|v| !v.is_truthy())
            .then_invalid("You must set a provider definition for the provider.")
            .end()?;
        Ok(())
    }
}

/// The `providers` node's example.
fn example_providers() -> Value {
    let user = |password: &str, roles: &str| {
        let mut u = PhpArray::new();
        u.insert("password", Value::from(password));
        u.insert("roles", Value::from(roles));
        Value::Array(u)
    };
    let mut users = PhpArray::new();
    users.insert("foo", user("foo", "ROLE_USER"));
    users.insert("bar", user("bar", "[ROLE_USER, ROLE_ADMIN]"));
    let mut memory_users = PhpArray::new();
    memory_users.insert("users", Value::Array(users));
    let mut memory = PhpArray::new();
    memory.insert("memory", Value::Array(memory_users));

    let mut entity_config = PhpArray::new();
    entity_config.insert("class", Value::from("SecurityBundle:User"));
    entity_config.insert("property", Value::from("username"));
    let mut entity = PhpArray::new();
    entity.insert("entity", Value::Array(entity_config));

    let mut example = PhpArray::new();
    example.insert("my_memory_provider", Value::Array(memory));
    example.insert("my_entity_provider", Value::Array(entity));
    Value::Array(example)
}

fn add_password_hashers_section(root_node: &Root) -> Result<(), Error> {
    let mut user2 = PhpArray::new();
    user2.insert("algorithm", Value::from("auto"));
    user2.insert("time_cost", Value::Int(8));
    user2.insert("cost", Value::Int(13));
    let mut example = PhpArray::new();
    example.insert("App\\Entity\\User1", Value::from("auto"));
    example.insert("App\\Entity\\User2", Value::Array(user2));

    root_node
        .children()
        .array_node("password_hashers", Some("password_hasher"))?
        .example(Value::Array(example))?
        .requires_at_least_one_element()
        .normalize_keys(false)
        .use_attribute_as_key("class", true)
        .array_prototype()?
        .can_be_unset(true)
        .perform_no_deep_merging()
        .accept_and_wrap(&[ExprType::String], Some(b"algorithm"))?
        .children()
        .scalar_node("algorithm")?
        .resolves_at_compile_time(true)
        .cannot_be_empty()?
        .validate()
        .if_true_with(|v| !matches!(v, Value::String(_)))
        .then_invalid("You must provide a string value.")
        .end()?
        .end()
        .array_node("migrate_from", None)?
        .resolves_at_compile_time(true)
        .accept_and_wrap(&[ExprType::String], None)?
        .prototype("scalar")?
        .end()
        .end()
        .scalar_node("hash_algorithm")?
        .info("Name of hashing algorithm for PBKDF2 (i.e. sha256, sha512, etc..) See hash_algos() for a list of supported algorithms.")
        .default_value(Value::from("sha512"))?
        .end()
        .scalar_node("key_length")?
        .default_value(Value::Int(40))?
        .end()
        .boolean_node("ignore_case")?
        .default_false()?
        .end()
        .boolean_node("encode_as_base64")?
        .default_true()?
        .end()
        .scalar_node("iterations")?
        .default_value(Value::Int(5000))?
        .end()
        .integer_node("cost")?
        .info("Defaults to the lowest value bcrypt accepts when \"framework.test\" is enabled.")
        .min(4)?
        .max(31)?
        .default_null()?
        .end()
        .scalar_node("memory_cost")?
        .resolves_at_compile_time(true)
        .info("Defaults to the lowest value argon2 accepts when \"framework.test\" is enabled.")
        .default_null()?
        .end()
        .scalar_node("time_cost")?
        .info("Defaults to the lowest value argon2 accepts when \"framework.test\" is enabled.")
        .default_null()?
        .end()
        .scalar_node("id")?
        .resolves_at_compile_time(true)
        .end()
        .end()
        .end()
        .end()
        .end();
    Ok(())
}
