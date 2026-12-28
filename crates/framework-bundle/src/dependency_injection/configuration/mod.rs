//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Configuration.php:
//! the `framework` configuration tree.
//!
//! What upstream asks PHP at run time comes from the build here:
//! `class_exists()`, `interface_exists()` and
//! `ContainerBuilder::willBeAvailable()` look the class up in a
//! [`ClassRegistry`] (a class there is an installed package's).
//!
//! PHP's warnings (`Undefined array key`) are not reported; the errors
//! that follow them are.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Configuration.php

use std::sync::Arc;

use php::{assoc, isset, strings, text};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::definition::builder::{ArrayNodeDefinition, ExprType, TreeBuilder};
use symfony_config::{ConfigurationInterface, Error};
use symfony_dependency_injection::bundle_support::tree as php;
use symfony_dependency_injection::class_metadata::{ClassKind, ClassRegistry};
use symfony_dependency_injection::container_builder::will_be_available;
use symfony_deprecation_contracts::trigger_deprecation;
use symfony_http_foundation::cookie::SameSite;

/// `Psr\Log\LogLevel`'s constants, in declaration order.
const LOG_LEVELS: [&str; 8] = [
    "emergency",
    "alert",
    "critical",
    "error",
    "warning",
    "notice",
    "info",
    "debug",
];

/// The root node, `framework`.
type Root = ArrayNodeDefinition<TreeBuilder>;

/// What the PHP runtime reports to the extension.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Platform {
    /// The loaded PHP extensions (`extension_loaded()`), which
    /// `FrameworkExtension` asks about (`session`, `intl`).
    pub extensions: Vec<String>,
}

/// What the tree's closures look up while they run.
#[derive(Debug, Clone)]
struct Env {
    classes: Arc<ClassRegistry>,
}

impl Env {
    /// `class_exists($class)`.
    fn class_exists(&self, class: &str) -> bool {
        self.classes
            .class(class)
            .is_some_and(|c| matches!(c.kind, ClassKind::Class | ClassKind::Enum))
    }

    /// `$willBeAvailable($package, $class)`:
    /// `ContainerBuilder::willBeAvailable($package, $class,
    /// ['symfony/framework-bundle'])`.
    fn will_be_available(&self, package: &str, class: &str) -> bool {
        will_be_available(&self.classes, package, class, &["symfony/framework-bundle"])
    }

    /// `$enableIfStandalone($package, $class)`: whether the section
    /// `canBeDisabled()` (else `canBeEnabled()`).
    fn enable_if_standalone(&self, package: &str, class: &str) -> bool {
        !self.class_exists(FULL_STACK) && self.will_be_available(package, class)
    }
}

/// `Configuration::class`.
const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Configuration";
const FULL_STACK: &str = "Symfony\\Bundle\\FullStack";

/// `class Configuration implements ConfigurationInterface`.
#[derive(Debug, Clone)]
pub struct Configuration {
    env: Env,
}

impl Configuration {
    /// `new Configuration($debug)`, with the classes the application has.
    /// Passing `$debug` is deprecated since Symfony 8.2: a config tree
    /// should not depend on anything external.
    pub fn new(debug: Option<bool>, classes: Arc<ClassRegistry>) -> Self {
        if debug.is_some() {
            trigger_deprecation(
                b"symfony/framework-bundle",
                b"8.2",
                format!(
                    "Passing \"$debug\" to \"{CLASS}::__construct()\" is deprecated, the argument will be removed in 9.0."
                )
                .as_bytes(),
            );
        }
        Self {
            env: Env { classes },
        }
    }
}

/// `->{$canBeDisabled ? 'canBeDisabled' : 'canBeEnabled'}()`.
fn toggle<P: Clone>(node: &ArrayNodeDefinition<P>, can_be_disabled: bool) -> Result<(), Error> {
    if can_be_disabled {
        node.can_be_disabled(None)?;
    } else {
        node.can_be_enabled(None)?;
    }
    Ok(())
}

/// `['enabled' => $enabled]`.
fn enabled(enabled: bool) -> Value {
    Value::Array(assoc([("enabled", Value::Bool(enabled))]))
}

impl ConfigurationInterface for Configuration {
    /// `getConfigTreeBuilder()`.
    #[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, Error> {
        let tree_builder = TreeBuilder::new("framework")?;
        let root = tree_builder.get_root_node();
        let env = &self.env;
        let package = env.class_exists("Symfony\\Component\\Asset\\Package");

        root.doc_url(
            "https://symfony.com/doc/{version:major}.{version:minor}/reference/configuration/framework.html",
            Some("symfony/framework-bundle"),
        )?
        .before_normalization()
        .if_array()
        .then(move |v| {
            let Value::Array(mut v) = v else {
                return Ok(v);
            };
            if isset(&Value::Array(v.clone()), "templating") && package {
                let key = Key::from("assets");
                if v.get(&key).is_none_or(Value::is_null) {
                    v.insert(key, Value::Array(PhpArray::new()));
                }
            }
            Ok(Value::Array(v))
        })
        .end()?
        .children()
        .scalar_node("secret")?
        .info("A secret that must not change. The options that sign data default to it and take a list of secrets to rotate theirs.")
        .end()
        .boolean_node("http_method_override")?
        .resolves_at_compile_time(true)
        .info("Set true to enable support for the '_method' request parameter to determine the intended HTTP method on POST requests.")
        .default_false()?
        .end()
        .array_node("allowed_http_method_override", None)?
        .info("Sets the list of HTTP methods that can be overridden. Set to null to allow all methods to be overridden (default). Set to an empty array to disallow overrides entirely. Otherwise, provide the list of uppercased method names that are allowed.")
        .string_prototype()?
        .end()
        .default_null()?
        .validate()
        .if_true_with(|v| {
            if v.is_null() {
                return Ok(false);
            }
            let methods = php::array_argument("array_intersect", v)?;
            Ok::<_, Error>(methods.values().any(|m| {
                let m = text(m);
                [b"GET".as_slice(), b"HEAD", b"CONNECT", b"TRACE"].contains(&m.as_slice())
            }))
        })
        .then_invalid("The HTTP methods \"GET\", \"HEAD\", \"CONNECT\", and \"TRACE\" cannot be overridden.")
        .end()?
        .end()
        .scalar_node("trust_x_sendfile_type_header")?
        .info("Set true to enable support for xsendfile in binary file responses.")
        .default_value(Value::from("%env(bool:default::SYMFONY_TRUST_X_SENDFILE_TYPE_HEADER)%"))?
        .end()
        .scalar_node("ide")?
        .default_null()?
        .set_deprecated(
            "symfony/framework-bundle",
            "8.2",
            "Setting the \"%path%.%node%\" configuration option is deprecated, use the \"SYMFONY_IDE\" env var instead.",
        )
        .end()
        .boolean_node("test")?
        .resolves_at_compile_time(true)
        .end()
        .scalar_node("default_locale")?
        .default_value(Value::from("en"))?
        .end()
        .boolean_node("set_locale_from_accept_language")?
        .info("Whether to use the Accept-Language HTTP header to set the Request locale (only when the \"_locale\" request attribute is not passed).")
        .default_false()?
        .end()
        .boolean_node("set_content_language_from_locale")?
        .info("Whether to set the Content-Language HTTP header on the Response using the Request locale.")
        .default_false()?
        .end()
        .array_node("enabled_locales", Some("enabled_locale"))?
        .info("Defines the possible locales for the application. This list is used for generating translations files, but also to restrict which locales are allowed when it is set from Accept-Language header (using \"set_locale_from_accept_language\").")
        .prototype("scalar")?
        .end()
        .end()
        .array_node("trusted_hosts", None)?
        .before_normalization()
        .if_string()
        .then(wrap_non_empty)
        .end()?
        .prototype("scalar")?
        .end()
        .default_value(strings(&["%env(default::SYMFONY_TRUSTED_HOSTS)%"]))?
        .end()
        .variable_node("trusted_proxies")?
        .before_normalization()
        .if_true_with(|v| {
            let v = v.as_string().map(|s| s.as_bytes().to_vec());
            v.as_deref() == Some(b"private_ranges".as_slice())
                || v.as_deref() == Some(b"PRIVATE_SUBNETS".as_slice())
        })
        .then(|_| Ok(strings(&symfony_http_foundation::ip_utils::PRIVATE_RANGES)))
        .end()?
        .default_value(strings(&["%env(default::SYMFONY_TRUSTED_PROXIES)%"]))?
        .end()
        .array_node("trusted_headers", Some("trusted_header"))?
        .perform_no_deep_merging()
        .before_normalization()
        .if_string()
        .then(wrap_non_empty)
        .end()?
        .prototype("scalar")?
        .end()
        .default_value(strings(&["%env(default::SYMFONY_TRUSTED_HEADERS)%"]))?
        .end()
        .scalar_node("error_controller")?
        .default_value(Value::from("error_controller"))?
        .end()
        .boolean_node("handle_all_throwables")?
        .info("HttpKernel will handle all kinds of \\Throwable.")
        .default_true()?
        .end()
        .end();

        add_csrf_section(&root)?;
        add_form_section(&root, env)?;
        add_http_cache_section(&root)?;
        add_esi_section(&root)?;
        add_ssi_section(&root)?;
        add_fragments_section(&root)?;
        add_uri_signer_section(&root)?;
        add_profiler_section(&root)?;
        add_extension_alias_sections(&root)?;
        add_session_section(&root)?;
        add_request_section(&root)?;
        add_response_section(&root)?;
        add_php_errors_section(&root)?;
        add_exceptions_section(&root)?;
        add_robots_index_section(&root)?;
        add_secrets_section(&root)?;

        Ok(tree_builder)
    }
}

/// `static fn ($v) => $v ? [$v] : []` of a string.
#[expect(clippy::unnecessary_wraps, reason = "a normalization closure")]
fn wrap_non_empty(v: Value) -> Result<Value, Error> {
    Ok(Value::Array(if v.is_truthy() {
        PhpArray::list([v])
    } else {
        PhpArray::new()
    }))
}

fn add_secrets_section(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("secrets", None)?
        .can_be_disabled(None)?
        .children()
        .scalar_node("vault_directory")?
        .default_value(Value::from(
            "%kernel.project_dir%/config/secrets/%kernel.runtime_environment%",
        ))?
        .cannot_be_empty()?
        .end()
        .scalar_node("local_dotenv_file")?
        .resolves_at_compile_time(true)
        .default_value(Value::from(
            "%kernel.project_dir%/.env.%kernel.environment%.local",
        ))?
        .end()
        .scalar_node("decryption_env_var")?
        .resolves_at_compile_time(true)
        .default_value(Value::from("base64:default::SYMFONY_DECRYPTION_SECRET"))?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

fn add_csrf_section(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("csrf_protection", None)?
        .treat_false_like(enabled(false))
        .treat_true_like(enabled(true))
        .treat_null_like(enabled(true))
        .add_defaults_if_not_set()
        .children()
        // defaults to (framework.csrf_protection.stateless_token_ids || framework.session.enabled) && !class_exists(FullStack::class) && interface_exists(CsrfTokenManagerInterface::class)
        .scalar_node("enabled")?
        .resolves_at_compile_time(true)
        .default_null()?
        .end()
        .array_node("stateless_token_ids", Some("stateless_token_id"))?
        .scalar_prototype()?
        .end()
        .info("Enable headers/cookies-based CSRF validation for the listed token ids.")
        .end()
        .scalar_node("check_header")?
        .default_false()?
        .info("Whether to check the CSRF token in a header in addition to a cookie when using stateless protection.")
        .end()
        .scalar_node("cookie_name")?
        .default_value(Value::from("csrf-token"))?
        .info("The name of the cookie to use when using stateless protection.")
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

fn add_form_section(root: &Root, env: &Env) -> Result<(), Error> {
    let form = root.children().array_node("form", None)?;
    form.info("Form configuration");
    toggle(
        &form,
        env.enable_if_standalone("symfony/form", "Symfony\\Component\\Form\\Form"),
    )?;
    form.children()
        .array_node("csrf_protection", None)?
        .treat_false_like(enabled(false))
        .treat_true_like(enabled(true))
        .treat_null_like(enabled(true))
        .add_defaults_if_not_set()
        .children()
        .scalar_node("enabled")?
        .resolves_at_compile_time(true)
        .default_null()?
        .end() // defaults to framework.csrf_protection.enabled
        .scalar_node("token_id")?
        .default_null()?
        .end()
        .scalar_node("field_name")?
        .default_value(Value::from("_token"))?
        .end()
        .array_node("field_attr", None)?
        .perform_no_deep_merging()
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .scalar_prototype()?
        .end()
        .default_value(Value::Array(assoc([(
            "data-controller",
            Value::from("csrf-protection"),
        )])))?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

fn add_http_cache_section(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("http_cache", None)?
        .info("HTTP cache configuration")
        .can_be_enabled(None)?
        .children()
        .boolean_node("debug")?
        .default_value(Value::from("%kernel.debug%"))?
        .end()
        .enum_node("trace_level")?
        .values(vec![
            Value::from("none"),
            Value::from("short"),
            Value::from("full"),
        ])?
        .end()
        .scalar_node("trace_header")?
        .end()
        .scalar_node("cache_status")?
        .info("Enables the RFC 9211 \"Cache-Status\" response header and names this cache in it, e.g. \"Symfony\". No header is added when null.")
        .end()
        .integer_node("default_ttl")?
        .end()
        .array_node("private_headers", Some("private_header"))?
        .perform_no_deep_merging()
        .scalar_prototype()?
        .end()
        .end()
        .array_node("skip_response_headers", Some("skip_response_header"))?
        .perform_no_deep_merging()
        .scalar_prototype()?
        .end()
        .end()
        .boolean_node("allow_reload")?
        .end()
        .boolean_node("allow_revalidate")?
        .end()
        .integer_node("stale_while_revalidate")?
        .end()
        .integer_node("stale_if_error")?
        .end()
        .boolean_node("terminate_on_cache_hit")?
        .set_deprecated(
            "symfony/framework-bundle",
            "8.1",
            "Setting the \"%path%.%node%\" configuration option is deprecated. It will be removed in version 9.0.",
        )
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

fn add_esi_section(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("esi", None)?
        .info("ESI configuration")
        .can_be_enabled(None)?
        .end()
        .end();
    Ok(())
}

fn add_ssi_section(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("ssi", None)?
        .info("SSI configuration")
        .can_be_enabled(None)?
        .end()
        .end();
    Ok(())
}

fn add_fragments_section(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("fragments", None)?
        .info("Fragments configuration")
        .can_be_enabled(None)?
        .children()
        .scalar_node("hinclude_default_template")?
        .default_null()?
        .set_deprecated(
            "symfony/framework-bundle",
            "8.2",
            "Setting the \"%path%.%node%\" configuration option is deprecated. It will be removed in version 9.0.",
        )
        .end()
        .scalar_node("path")?
        .default_value(Value::from("/_fragment"))?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

fn add_uri_signer_section(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("uri_signer", None)?
        .info("URI signer configuration")
        .add_defaults_if_not_set()
        .children()
        .array_node("secret", None)?
        .info("Secret used to sign URIs, defaults to the \"kernel.secret\" parameter. List several to rotate it: the first one signs, all of them verify.")
        .accept_and_wrap(&[ExprType::String], None)?
        .perform_no_deep_merging()
        .scalar_prototype()?
        .cannot_be_empty()?
        .end()
        .end()
        .integer_node("expiration")?
        .info("Default expiration of signed URIs, in seconds.")
        .default_null()?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

/// What `true` stands for in a section that is an alias of the
/// configuration of a component's own bundle.
#[derive(Clone, Copy)]
enum TreatTrueLike {
    /// There is no enabled flag.
    None,
    /// `['enabled' => true]`.
    Enabled,
    /// `[]`.
    Empty,
}

/// Declares the keys whose value belongs to the configuration of a
/// component's own bundle.
///
/// `MergeExtensionConfigurationPass` forwards each of them to the extension
/// named by `alias_of()`.
fn add_extension_alias_sections(root: &Root) -> Result<(), Error> {
    use TreatTrueLike::{Empty, Enabled, None as NoFlag};

    let children = root.children();

    // key => [aliased extension, what "true" stands for or null when there is no enabled flag,
    //         accepts a bare string of resources]
    for (key, alias, treat_true_like, accepts_resources_as_string) in [
        ("workflows", "workflow", Enabled, false),
        ("router", "router", Enabled, false),
        ("assets", "asset", Enabled, false),
        ("asset_mapper", "asset_mapper", Enabled, false),
        ("translator", "translation", Enabled, false),
        ("validation", "validation", Enabled, false),
        ("serializer", "serializer", Enabled, false),
        ("property_access", "property_access", Enabled, false),
        ("type_info", "type_info", Enabled, false),
        ("property_info", "property_info", Enabled, false),
        ("cache", "cache", NoFlag, false),
        ("web_link", "web_link", Enabled, false),
        ("lock", "lock", Empty, true),
        ("semaphore", "semaphore", Enabled, true),
        ("messenger", "messenger", Empty, false),
        ("scheduler", "scheduler", Enabled, false),
        ("http_client", "http_client", Enabled, false),
        ("mailer", "mailer", Enabled, false),
        ("notifier", "notifier", Enabled, false),
        ("rate_limiter", "rate_limiter", Enabled, false),
        ("uid", "uid", Enabled, false),
        ("html_sanitizer", "html_sanitizer", Enabled, false),
        ("webhook", "webhook", Enabled, false),
        ("remote_event", "remote_event", Enabled, false),
        ("json_streamer", "json_streamer", Enabled, false),
    ] {
        let node = children.variable_node(key)?.alias_of(alias);

        match treat_true_like {
            NoFlag => {}
            Enabled => {
                node.treat_false_like(enabled(false))
                    .treat_true_like(enabled(true));
            }
            Empty => {
                node.treat_false_like(enabled(false))
                    .treat_true_like(Value::Array(PhpArray::new()));
            }
        }

        if accepts_resources_as_string {
            node.before_normalization()
                .if_string()
                .then(|v| Ok(Value::Array(assoc([("resources", v)]))))
                .end()?;
        }

        node.end();
    }
    Ok(())
}

/// `$v && false === @preg_match('{('.implode('|', $v).')}', '')`.
fn invalid_pattern(v: &Value) -> Result<bool, Error> {
    if !v.is_truthy() {
        return Ok(false);
    }
    let patterns = php::array_argument("implode", v)?;
    let mut pattern = b"{(".to_vec();
    for (i, part) in patterns.values().enumerate() {
        if i > 0 {
            pattern.push(b'|');
        }
        pattern.extend(text(part));
    }
    pattern.extend(b")}");
    Ok(php2rs_compatibility_tools::regex::Pcre::new(&pattern).is_err())
}

/// The status codes of `excluded_http_codes`, in the form `code => paths`.
fn normalize_excluded_http_codes(v: Value) -> Result<Value, Error> {
    let Value::Array(v) = v else {
        return Ok(v);
    };
    let mut map = PhpArray::new();
    for (key, val) in v.iter() {
        let is_code = matches!(val, Value::Int(_))
            || matches!(val, Value::String(s) if php2rs_compatibility_tools::value::numeric::is_numeric(s.as_bytes()));
        if is_code {
            map.insert(php::offset(val)?, Value::Array(PhpArray::new()));
        } else if matches!(val, Value::Null | Value::Bool(true)) {
            map.insert(key.clone(), Value::Array(PhpArray::new()));
        } else if !matches!(val, Value::Bool(false)) {
            map.insert(
                key.clone(),
                match val {
                    Value::Array(paths) => Value::Array(PhpArray::list(paths.values().cloned())),
                    other => other.clone(),
                },
            );
        }
    }

    for code in map.keys() {
        if !matches!(code, Key::Int(100..=599)) {
            return Err(php::invalid_configuration(format!(
                "The \"excluded_http_codes\" option only accepts HTTP status codes between 100 and 599, \"{}\" given.",
                String::from_utf8_lossy(&symfony_config::php::key_bytes(code))
            )));
        }
    }

    Ok(Value::Array(map))
}

fn add_profiler_section(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("profiler", None)?
        .info("Profiler configuration")
        .can_be_enabled(None)?
        .children()
        .boolean_node("collect")?
        .default_true()?
        .end()
        .scalar_node("collect_parameter")?
        .default_null()?
        .info("The name of the parameter to use to enable or disable collection on a per request basis.")
        .end()
        .boolean_node("only_exceptions")?
        .default_false()?
        .end()
        .boolean_node("only_main_requests")?
        .default_false()?
        .end()
        .array_node("excluded_paths", Some("excluded_path"))?
        .info("Regular expressions matched against the url-decoded path info of the requests that must not be profiled. Patterns are case-sensitive and must not contain delimiters.")
        .example(strings(&["^/\\.well-known/", "^/favicon\\.ico$"]))?
        .accept_and_wrap(&[ExprType::String], None)?
        .scalar_prototype()?
        .cannot_be_empty()?
        .end()
        .validate()
        .if_true_with(invalid_pattern)
        .then_invalid("Invalid regular expression in the \"excluded_paths\" option: %s.")
        .end()?
        .end()
        .array_node("excluded_http_codes", Some("excluded_http_code"))?
        .info("Maps HTTP status codes whose responses must not be profiled to regular expressions restricting each exclusion to matching path infos.")
        .example(Value::Array(php_array![
            404 => Value::Null,
            400 => strings(&["^/foo", "^/bar"]),
        ]))?
        .perform_no_deep_merging()
        .use_attribute_as_key("code", true)
        .accept_and_wrap(&[ExprType::Int, ExprType::String], None)?
        .before_normalization()
        .if_array()
        .then(normalize_excluded_http_codes)
        .end()?
        .array_prototype()?
        .info("Regular expressions matched against the url-decoded path info that restrict the exclusion of this status code. When empty, every response having that status code is excluded.")
        .accept_and_wrap(&[ExprType::String, ExprType::Bool], None)?
        .scalar_prototype()?
        .cannot_be_empty()?
        .end()
        .validate()
        .if_true_with(invalid_pattern)
        .then_invalid("Invalid regular expression in the \"excluded_http_codes\" option: %s.")
        .end()?
        .end()
        .end()
        .scalar_node("dsn")?
        .resolves_at_compile_time(true)
        .default_value(Value::from("file:%kernel.cache_dir%/profiler"))?
        .end()
        .enum_node("collect_serializer_data")?
        .values(vec![Value::Bool(true)])?
        .default_true()?
        .set_deprecated(
            "symfony/framework-bundle",
            "8.1",
            "Setting the \"%path%.%node%\" configuration option is deprecated. It will be removed in version 9.0.",
        )
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

/// The session name check: `parse_str($v, $parsed)` must give back the
/// name as its only key.
fn illegal_session_name(v: &Value) -> Result<bool, Error> {
    let name = match v {
        Value::Null => {
            trigger_deprecation(
                b"",
                b"",
                b"parse_str(): Passing null to parameter #1 ($string) of type string is deprecated",
            );
            Vec::new()
        }
        Value::Array(_) | Value::Object(_) => {
            return Err(Error::new(
                symfony_config::Class::TypeError,
                format!(
                    "parse_str(): Argument #1 ($string) must be of type string, {} given",
                    symfony_config::php::error_type_name(v)
                ),
            ));
        }
        other => text(other),
    };
    let parsed = php2rs_compatibility_tools::value::vars::parse_str(&name);
    let keys =
        symfony_config::php::implode(b"&", parsed.keys().map(symfony_config::php::key_bytes));
    Ok(keys != text(v))
}

fn add_session_section(root: &Root) -> Result<(), Error> {
    let same_site = |s: SameSite| Value::from(s.as_str());
    root.children()
        .array_node("session", None)?
        .info("Session configuration")
        .can_be_enabled(None)?
        .children()
        .scalar_node("storage_factory_id")?
        .resolves_at_compile_time(true)
        .info("Defaults to \"session.storage.factory.mock_file\" when \"framework.test\" is true, to \"session.storage.factory.native\" otherwise.")
        .default_null()?
        .end()
        .scalar_node("handler_id")?
        .info("Defaults to using the native session handler, or to the native *file* session handler if \"save_path\" is not null.")
        .end()
        .scalar_node("name")?
        .validate()
        .if_true_with(illegal_session_name)
        .then_invalid("Session name %s contains illegal character(s)")
        .end()?
        .end()
        .scalar_node("cookie_lifetime")?
        .end()
        .scalar_node("cookie_path")?
        .end()
        .scalar_node("cookie_domain")?
        .end()
        .enum_node("cookie_secure")?
        .resolves_at_compile_time(true)
        .values(vec![Value::Bool(true), Value::Bool(false), Value::from("auto")])?
        .default_value(Value::from("auto"))?
        .end()
        .boolean_node("cookie_httponly")?
        .default_true()?
        .end()
        .enum_node("cookie_samesite")?
        .values(vec![
            Value::Null,
            same_site(SameSite::Lax),
            same_site(SameSite::Strict),
            same_site(SameSite::None),
        ])?
        .default_value(Value::from("lax"))?
        .end()
        .boolean_node("use_cookies")?
        .end()
        .scalar_node("gc_divisor")?
        .end()
        .scalar_node("gc_probability")?
        .end()
        .scalar_node("gc_maxlifetime")?
        .end()
        .scalar_node("save_path")?
        .info("Defaults to \"%kernel.share_dir%/sessions\" if the \"handler_id\" option is not null.")
        .end()
        .integer_node("metadata_update_threshold")?
        .default_value(Value::Int(0))?
        .info("Seconds to wait between 2 session metadata updates.")
        .end()
        .boolean_node("isolate_attributes")?
        .default_false()?
        .info("Whether to deep-clone the values read from and passed to session attributes, so that only values passed to set() are saved.")
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

fn add_request_section(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("request", None)?
        .info("Request configuration")
        .can_be_enabled(None)?
        .children()
        .array_node("formats", Some("format"))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .array_prototype()?
        .accept_and_wrap(&[ExprType::String], None)?
        .before_normalization()
        .if_array()
        .then(|v| {
            // (array) ($v['mime_type'] ?? $v)
            let picked = php::get(&v, "mime_type")
                .filter(|m| !m.is_null())
                .cloned()
                .unwrap_or(v);
            Ok(Value::Array(php2rs_compatibility_tools::value::object::to_array(&picked)))
        })
        .end()?
        .prototype("scalar")?
        .end()
        .end()
        .end()
        .scalar_node("serializer")?
        .resolves_at_compile_time(true)
        .info("Service id of the serializer that maps request payloads and query strings to controller arguments with #[MapRequestPayload] and #[MapQueryString], e.g. \"serializer.api\" for the named serializer \"api\".")
        .default_null()?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

fn add_response_section(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("response", None)?
        .info("Response configuration")
        .add_defaults_if_not_set()
        .children()
        .scalar_node("serializer")?
        .resolves_at_compile_time(true)
        .info("Service id of the serializer that serializes the values returned by controllers with #[Serialize], e.g. \"serializer.api\" for the named serializer \"api\".")
        .default_null()?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

fn add_php_errors_section(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("php_errors", None)?
        .info("PHP errors handling configuration")
        .add_defaults_if_not_set()
        .children()
        .variable_node("log")?
        .resolves_at_compile_time(true)
        .info("Use the application logger instead of the PHP logger for logging PHP errors.")
        .example(Value::from("\"true\" to use the default configuration: log all errors. \"false\" to disable. An integer bit field of E_* constants, or an array mapping E_* constants to log levels."))?
        .default_true()?
        .validate()
        .if_true_with(|v| !matches!(v, Value::Null | Value::Int(_) | Value::Bool(_) | Value::Array(_)))
        .then_invalid("The \"php_errors.log\" parameter should be either an integer, a boolean, or an array")
        .end()?
        .end()
        .boolean_node("throw")?
        .resolves_at_compile_time(true)
        .info("Throw PHP errors as \\ErrorException instances. Enabled by default when debug is enabled.")
        .default_null()?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

fn add_exceptions_section(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("exceptions", Some("exception"))?
        .info("Exception handling configuration")
        .use_attribute_as_key("class", true)
        .array_prototype()?
        .children()
        .scalar_node("log_level")?
        .info("The level of log message. Null to let Symfony decide.")
        .validate()
        .if_true_with(|v| {
            !v.is_null()
                && !LOG_LEVELS
                    .iter()
                    .any(|level| v.identical(&Value::from(*level)))
        })
        .then_invalid(format!(
            "The log level is not valid. Pick one among \"{}\".",
            LOG_LEVELS.join("\", \"")
        ))
        .end()?
        .default_null()?
        .end()
        .scalar_node("status_code")?
        .info("The status code of the response. Null or 0 to let Symfony decide.")
        .before_normalization()
        .if_true_with(|v| matches!(v, Value::Int(0)))
        .then(|_| Ok(Value::Null))
        .end()?
        .validate()
        .if_true_with(|v| {
            !v.is_null()
                && (php2rs_compatibility_tools::value::ops::less(v, &Value::Int(100))
                    || php2rs_compatibility_tools::value::ops::less(&Value::Int(599), v))
        })
        .then_invalid("The status code is not valid. Pick a value between 100 and 599.")
        .end()?
        .default_null()?
        .end()
        .scalar_node("log_channel")?
        .resolves_at_compile_time(true)
        .info("The channel of log message. Null to let Symfony decide.")
        .default_null()?
        .end()
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

fn add_robots_index_section(root: &Root) -> Result<(), Error> {
    root.children()
        .boolean_node("disallow_search_engine_index")?
        .info("Enabled by default when debug is enabled.")
        .default_null()?
        .resolves_at_compile_time(true)
        .end()
        .end();
    Ok(())
}
