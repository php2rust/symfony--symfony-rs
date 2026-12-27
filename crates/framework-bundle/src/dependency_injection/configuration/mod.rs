//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Configuration.php:
//! the `framework` configuration tree.
//!
//! What upstream asks PHP at run time comes from the build here:
//! `class_exists()`, `interface_exists()` and
//! `ContainerBuilder::willBeAvailable()` look the class up in a
//! [`ClassRegistry`] (a class there is an installed package's), class
//! constants (`CompressorInterface::DEFAULT_EXTENSIONS`,
//! `WorkflowEvents::ALIASES`, a workflow's `FQCN::glob` places) are the
//! registry's, and the extensions it reads (`SemaphoreStore::isSupported()`,
//! the `OPENSSL_CIPHER_*` and pcntl `SIG*` constants) are a [`Platform`].
//!
//! PHP's warnings (`Undefined array key`) are not reported; the errors
//! that follow them are.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Configuration.php

mod assets;
mod cache;
mod http_client;
mod lock;
mod mailer;
mod messenger;
use symfony_dependency_injection::bundle_support::tree as php;
mod serializer;
mod translator;
mod validation;
mod workflow;

use std::sync::Arc;

use php::{assoc, isset, strings, text};
use php_value::{PhpArray, Value};
use symfony_config::definition::builder::{ArrayNodeDefinition, ExprType, TreeBuilder};
use symfony_config::{ConfigurationInterface, Error};
use symfony_dependency_injection::class_metadata::{ClassKind, ClassRegistry};
use symfony_dependency_injection::container_builder::will_be_available;
use symfony_http_foundation::cookie::SameSite;

/// The root node, `framework`.
type Root = ArrayNodeDefinition<TreeBuilder>;

/// The PHP extensions the tree reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Platform {
    /// `SemaphoreStore::isSupported()`: the sysvsem extension is loaded.
    pub semaphore_supported: bool,
    /// The `OPENSSL_CIPHER_*` constants, by their full name; empty
    /// without the openssl extension.
    pub openssl_ciphers: Vec<(String, i64)>,
    /// The pcntl extension's constants, by name; `None` when it is not
    /// loaded.
    pub pcntl_constants: Option<Vec<(String, i64)>>,
    /// The loaded PHP extensions (`extension_loaded()`), which
    /// `FrameworkExtension` asks about (`session`, `intl`).
    pub extensions: Vec<String>,
}

/// What the tree's closures look up while they run.
#[derive(Debug, Clone)]
struct Env {
    debug: bool,
    classes: Arc<ClassRegistry>,
    platform: Arc<Platform>,
}

impl Env {
    /// `class_exists($class) || interface_exists($class)`.
    fn exists(&self, class: &str) -> bool {
        self.classes
            .class(class)
            .is_some_and(|c| c.kind != ClassKind::Trait)
    }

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

    /// `$class::$constant` of a class the registry knows.
    fn constant(&self, class: &str, constant: &str) -> Option<Value> {
        let metadata = self.classes.class(class)?;
        self.classes
            .constants(&metadata)
            .into_iter()
            .find_map(|(name, value)| (name == constant).then_some(value))
    }

    /// `getOpensslCiphers()`: the `OPENSSL_CIPHER_*` values by their
    /// unprefixed name.
    fn openssl_ciphers(&self) -> PhpArray {
        let mut ciphers = PhpArray::new();
        for (name, value) in &self.platform.openssl_ciphers {
            if let Some(short) = name.strip_prefix("OPENSSL_CIPHER_") {
                ciphers.insert(short, Value::Int(*value));
            }
        }
        ciphers
    }
}

const FULL_STACK: &str = "Symfony\\Bundle\\FullStack";

/// `class Configuration implements ConfigurationInterface`.
#[derive(Debug, Clone)]
pub struct Configuration {
    env: Env,
}

impl Configuration {
    /// `new Configuration($debug)`, with the classes the application has
    /// and the extensions PHP would have loaded.
    pub fn new(debug: bool, classes: Arc<ClassRegistry>, platform: Platform) -> Self {
        Self {
            env: Env {
                debug,
                classes,
                platform: Arc::new(platform),
            },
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
                let key = php_value::Key::from("assets");
                if v.get(&key).is_none_or(Value::is_null) {
                    v.insert(key, Value::Array(PhpArray::new()));
                }
            }
            Ok(Value::Array(v))
        })
        .end()?
        .children()
        .scalar_node("secret")?
        .end()
        .boolean_node("http_method_override")?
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
        .default_value(if env.debug {
            Value::from("%env(default::SYMFONY_IDE)%")
        } else {
            Value::Null
        })?
        .end()
        .boolean_node("test")?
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
        add_profiler_section(&root)?;
        workflow::add_workflow_section(&root, env)?;
        add_router_section(&root)?;
        add_session_section(&root)?;
        add_request_section(&root)?;
        assets::add_assets_section(&root, env)?;
        assets::add_asset_mapper_section(&root, env)?;
        translator::add_translator_section(&root, env)?;
        validation::add_validation_section(&root, env)?;
        serializer::add_serializer_section(&root, env)?;
        add_property_access_section(&root, env)?;
        add_type_info_section(&root, env)?;
        add_property_info_section(&root, env)?;
        cache::add_cache_section(&root, env)?;
        cache::add_php_errors_section(&root, env)?;
        cache::add_exceptions_section(&root)?;
        add_web_link_section(&root, env)?;
        lock::add_lock_section(&root, env)?;
        lock::add_semaphore_section(&root, env)?;
        messenger::add_messenger_section(&root, env)?;
        add_scheduler_section(&root, env)?;
        add_robots_index_section(&root, env)?;
        http_client::add_http_client_section(&root, env)?;
        mailer::add_mailer_section(&root, env)?;
        add_secrets_section(&root)?;
        add_notifier_section(&root, env)?;
        lock::add_rate_limiter_section(&root, env)?;
        add_uid_section(&root, env)?;
        add_html_sanitizer_section(&root, env)?;
        add_webhook_section(&root, env)?;
        add_remote_event_section(&root, env)?;
        add_json_streamer_section(&root, env)?;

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
        .default_value(Value::from(
            "%kernel.project_dir%/.env.%kernel.environment%.local",
        ))?
        .end()
        .scalar_node("decryption_env_var")?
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
        .end()
        .scalar_node("path")?
        .default_value(Value::from("/_fragment"))?
        .end()
        .end()
        .end()
        .end();
    Ok(())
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
        .scalar_node("dsn")?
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

fn add_router_section(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("router", None)?
        .info("Router configuration")
        .can_be_enabled(None)?
        .children()
        .scalar_node("resource")?
        .is_required()?
        .end()
        .scalar_node("type")?
        .end()
        .scalar_node("default_uri")?
        .info("The default URI used to generate URLs in a non-HTTP context.")
        .default_null()?
        .end()
        .scalar_node("http_port")?
        .default_value(Value::Int(80))?
        .end()
        .scalar_node("https_port")?
        .default_value(Value::Int(443))?
        .end()
        .scalar_node("strict_requirements")?
        .info(
            "set to true to throw an exception when a parameter does not match the requirements\n\
             set to false to disable exceptions when a parameter does not match the requirements (and return null instead)\n\
             set to null to disable parameter checks against requirements\n\
             'true' is the preferred configuration in development mode, while 'false' or 'null' might be preferred in production",
        )
        .default_true()?
        .end()
        .boolean_node("utf8")?
        .default_true()?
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
            symfony_deprecation_contracts::trigger_deprecation(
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
    let parsed = php_value::vars::parse_str(&name);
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
        .default_value(Value::from("session.storage.factory.native"))?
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
            Ok(Value::Array(php_value::object::to_array(&picked)))
        })
        .end()?
        .prototype("scalar")?
        .end()
        .end()
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

fn add_property_access_section(root: &Root, env: &Env) -> Result<(), Error> {
    let node = root.children().array_node("property_access", None)?;
    node.add_defaults_if_not_set()
        .info("Property access configuration");
    toggle(
        &node,
        env.will_be_available(
            "symfony/property-access",
            "Symfony\\Component\\PropertyAccess\\PropertyAccessor",
        ),
    )?;
    node.children()
        .boolean_node("magic_call")?
        .default_false()?
        .end()
        .boolean_node("magic_get")?
        .default_true()?
        .end()
        .boolean_node("magic_set")?
        .default_true()?
        .end()
        .boolean_node("throw_exception_on_invalid_index")?
        .default_false()?
        .end()
        .boolean_node("throw_exception_on_invalid_property_path")?
        .default_true()?
        .end()
        .end();
    Ok(())
}

fn add_property_info_section(root: &Root, env: &Env) -> Result<(), Error> {
    let node = root.children().array_node("property_info", None)?;
    node.info("Property info configuration");
    toggle(
        &node,
        env.enable_if_standalone(
            "symfony/property-info",
            "Symfony\\Component\\PropertyInfo\\PropertyInfoExtractorInterface",
        ),
    )?;
    node.children()
        .boolean_node("with_constructor_extractor")?
        .info("Registers the constructor extractor.")
        .default_true()?
        .end()
        .end();
    Ok(())
}

fn add_type_info_section(root: &Root, env: &Env) -> Result<(), Error> {
    let node = root.children().array_node("type_info", None)?;
    node.info("Type info configuration");
    toggle(
        &node,
        env.enable_if_standalone("symfony/type-info", "Symfony\\Component\\TypeInfo\\Type"),
    )?;
    node.add_defaults_if_not_set()
        .children()
        .array_node("aliases", Some("alias"))?
        .info("Additional type aliases to be used during type context creation.")
        .default_value(Value::Array(PhpArray::new()))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .scalar_prototype()?
        .end()
        .end()
        .end();
    Ok(())
}

/// A section that is only `canBeEnabled()` or `canBeDisabled()`.
fn add_toggle_section(root: &Root, name: &str, info: &str, enable: bool) -> Result<(), Error> {
    let node = root.children().array_node(name, None)?;
    node.info(info);
    toggle(&node, enable)
}

fn add_web_link_section(root: &Root, env: &Env) -> Result<(), Error> {
    add_toggle_section(
        root,
        "web_link",
        "Web links configuration",
        env.enable_if_standalone(
            "symfony/web-link",
            "Symfony\\Component\\WebLink\\HttpHeaderSerializer",
        ),
    )
}

fn add_scheduler_section(root: &Root, env: &Env) -> Result<(), Error> {
    add_toggle_section(
        root,
        "scheduler",
        "Scheduler configuration",
        env.enable_if_standalone(
            "symfony/scheduler",
            "Symfony\\Component\\Scheduler\\Schedule",
        ),
    )
}

fn add_remote_event_section(root: &Root, env: &Env) -> Result<(), Error> {
    add_toggle_section(
        root,
        "remote_event",
        "RemoteEvent configuration",
        env.enable_if_standalone(
            "symfony/remote-event",
            "Symfony\\Component\\RemoteEvent\\RemoteEvent",
        ),
    )
}

fn add_robots_index_section(root: &Root, env: &Env) -> Result<(), Error> {
    root.children()
        .boolean_node("disallow_search_engine_index")?
        .info("Enabled by default when debug is enabled.")
        .default_value(Value::Bool(env.debug))?
        .treat_null_like(Value::Bool(env.debug))
        .end()
        .end();
    Ok(())
}

fn add_notifier_section(root: &Root, env: &Env) -> Result<(), Error> {
    let node = root.children().array_node("notifier", None)?;
    node.info("Notifier configuration");
    toggle(
        &node,
        env.enable_if_standalone("symfony/notifier", "Symfony\\Component\\Notifier\\Notifier"),
    )?;
    node.children()
        .scalar_node("message_bus")?
        .default_null()?
        .info("The message bus to use. Defaults to the default bus if the Messenger component is installed.")
        .end()
        .array_node("chatter_transports", Some("chatter_transport"))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .prototype("scalar")?
        .end()
        .end()
        .array_node("texter_transports", Some("texter_transport"))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .prototype("scalar")?
        .end()
        .end()
        .boolean_node("notification_on_failed_messages")?
        .default_false()?
        .end()
        .array_node("channel_policy", None)?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .array_prototype()?
        .accept_and_wrap(&[ExprType::String], None)?
        .prototype("scalar")?
        .end()
        .end()
        .end()
        .array_node("admin_recipients", Some("admin_recipient"))?
        .array_prototype()?
        .children()
        .scalar_node("email")?
        .cannot_be_empty()?
        .end()
        .scalar_node("phone")?
        .default_value(Value::from(""))?
        .end()
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

fn add_webhook_section(root: &Root, env: &Env) -> Result<(), Error> {
    let node = root.children().array_node("webhook", None)?;
    node.info("Webhook configuration");
    toggle(
        &node,
        env.enable_if_standalone(
            "symfony/webhook",
            "Symfony\\Component\\Webhook\\Controller\\WebhookController",
        ),
    )?;
    node.children()
        .scalar_node("message_bus")?
        .default_value(Value::from("messenger.default_bus"))?
        .info("The message bus to use.")
        .end()
        .scalar_node("event_header_name")?
        .default_value(Value::from("Webhook-Event"))?
        .end()
        .scalar_node("id_header_name")?
        .default_value(Value::from("Webhook-Id"))?
        .end()
        .scalar_node("signature_header_name")?
        .default_value(Value::from("Webhook-Signature"))?
        .end()
        .scalar_node("signing_algorithm")?
        .default_value(Value::from("sha256"))?
        .end()
        .array_node("routing", None)?
        .normalize_keys(false)
        .use_attribute_as_key("type", true)
        .array_prototype()?
        .children()
        .scalar_node("service")?
        .is_required()?
        .cannot_be_empty()?
        .end()
        .scalar_node("secret")?
        .default_value(Value::from(""))?
        .info("The secret used to verify incoming request signatures. It must be set in production: with an empty value, depending on the parser, requests from any sender are accepted or every request is rejected.")
        .end()
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

fn add_uid_section(root: &Root, env: &Env) -> Result<(), Error> {
    let ints = |values: &[i64]| values.iter().map(|v| Value::Int(*v)).collect::<Vec<_>>();
    let node = root.children().array_node("uid", None)?;
    node.info("Uid configuration");
    toggle(
        &node,
        env.enable_if_standalone(
            "symfony/uid",
            "Symfony\\Component\\Uid\\Factory\\UuidFactory",
        ),
    )?;
    node.add_defaults_if_not_set()
        .children()
        .enum_node("default_uuid_version")?
        .values(ints(&[7, 6, 4, 1]))?
        .default_value(Value::Int(7))?
        .end()
        .enum_node("name_based_uuid_version")?
        .default_value(Value::Int(5))?
        .values(ints(&[5, 3]))?
        .end()
        .scalar_node("name_based_uuid_namespace")?
        .cannot_be_empty()?
        .end()
        .enum_node("time_based_uuid_version")?
        .values(ints(&[7, 6, 1]))?
        .default_value(Value::Int(7))?
        .end()
        .scalar_node("time_based_uuid_node")?
        .cannot_be_empty()?
        .end()
        .scalar_node("uuid47_secret")?
        .info("A high-entropy secret used by the \"uuid47_transformer\" service. Defaults to \"kernel.secret\".")
        .default_null()?
        .end()
        .end();
    Ok(())
}

/// `static fn ($n) => $n[$key] ?? $n` of an array.
fn pick(key: &'static str) -> impl Fn(Value) -> Result<Value, Error> + Send + Sync + 'static {
    move |n| {
        Ok(php::get(&n, key)
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or(n))
    }
}

#[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
fn add_html_sanitizer_section(root: &Root, env: &Env) -> Result<(), Error> {
    let node = root.children().array_node("html_sanitizer", None)?;
    node.info("HtmlSanitizer configuration");
    toggle(
        &node,
        env.enable_if_standalone(
            "symfony/html-sanitizer",
            "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerInterface",
        ),
    )?;
    let sanitizer = node
        .children()
        .array_node("sanitizers", Some("sanitizer"))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .array_prototype()?;
    let string_list = |name: &str, singular: &str, info: &str| -> Result<(), Error> {
        sanitizer
            .children()
            .array_node(name, Some(singular))?
            .info(info)
            .accept_and_wrap(&[ExprType::String], None)?
            .string_prototype()?
            .end()
            .end();
        Ok(())
    };
    sanitizer
        .children()
        .enum_node("default_action")?
        .info("Defines how the sanitizer must behave by default.")
        .values(vec![
            Value::from("drop"),
            Value::from("block"),
            Value::from("allow"),
        ])?
        .end()
        .boolean_node("allow_safe_elements")?
        .info("Allows \"safe\" elements and attributes.")
        .default_false()?
        .end()
        .boolean_node("allow_static_elements")?
        .info("Allows all static elements and attributes from the W3C Sanitizer API standard.")
        .default_false()?
        .end()
        .array_node("allow_elements", Some("allow_element"))?
        .info("Configures the elements that the sanitizer should retain from the input. The element name is the key, the value is either a list of allowed attributes for this element or \"*\" to allow the default set of attributes (https://wicg.github.io/sanitizer-api/#default-configuration).")
        .example(Value::Array(assoc([
            ("i", Value::from("*")),
            ("a", strings(&["title"])),
            ("span", Value::from("class")),
        ])))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .variable_prototype()?
        .before_normalization()
        .if_array()
        .then(pick("attribute"))
        .end()?
        .validate()
        .if_true_with(|n| !matches!(n, Value::String(_) | Value::Array(_)))
        .then_invalid("The value must be either a string or an array of strings.")
        .end()?
        .end()
        .end();
    string_list(
        "block_elements",
        "block_element",
        "Configures elements as blocked. Blocked elements are elements the sanitizer should remove from the input, but retain their children.",
    )?;
    string_list(
        "drop_elements",
        "drop_element",
        "Configures elements as dropped. Dropped elements are elements the sanitizer should remove from the input, including their children.",
    )?;
    for (name, singular, info) in [
        (
            "allow_attributes",
            "allow_attribute",
            "Configures attributes as allowed. Allowed attributes are attributes the sanitizer should retain from the input.",
        ),
        (
            "drop_attributes",
            "drop_attribute",
            "Configures attributes as dropped. Dropped attributes are attributes the sanitizer should remove from the input.",
        ),
    ] {
        sanitizer
            .children()
            .array_node(name, Some(singular))?
            .info(info)
            .normalize_keys(false)
            .use_attribute_as_key("name", true)
            .variable_prototype()?
            .before_normalization()
            .if_array()
            .then(pick("element"))
            .end()?
            .end()
            .end();
    }
    sanitizer
        .children()
        .array_node("force_attributes", Some("force_attribute"))?
        .info("Forcefully set the values of certain attributes on certain elements.")
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .array_prototype()?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .string_prototype()?
        .end()
        .end()
        .end()
        .boolean_node("force_https_urls")?
        .info("Transforms URLs using the HTTP scheme to use the HTTPS scheme instead.")
        .default_false()?
        .end();
    string_list(
        "allowed_link_schemes",
        "allowed_link_scheme",
        "Allows only a given list of schemes to be used in links href attributes.",
    )?;
    sanitizer
        .children()
        .array_node("allowed_link_hosts", Some("allowed_link_host"))?
        .info("Allows only a given list of hosts to be used in links href attributes.")
        .default_null()?
        .accept_and_wrap(&[ExprType::String], None)?
        .string_prototype()?
        .end()
        .end()
        .boolean_node("allow_relative_links")?
        .info("Allows relative URLs to be used in links href attributes.")
        .default_false()?
        .end();
    string_list(
        "allowed_media_schemes",
        "allowed_media_scheme",
        "Allows only a given list of schemes to be used in media source attributes (img, audio, video, ...).",
    )?;
    sanitizer
        .children()
        .array_node("allowed_media_hosts", Some("allowed_media_host"))?
        .info("Allows only a given list of hosts to be used in media source attributes (img, audio, video, ...).")
        .default_null()?
        .accept_and_wrap(&[ExprType::String], None)?
        .string_prototype()?
        .end()
        .end()
        .boolean_node("allow_relative_medias")?
        .info("Allows relative URLs to be used in media source attributes (img, audio, video, ...).")
        .default_false()?
        .end();
    string_list(
        "with_attribute_sanitizers",
        "with_attribute_sanitizer",
        "Registers custom attribute sanitizers.",
    )?;
    string_list(
        "without_attribute_sanitizers",
        "without_attribute_sanitizer",
        "Unregisters custom attribute sanitizers.",
    )?;
    sanitizer
        .children()
        .integer_node("max_input_length")?
        .info("The maximum length allowed for the sanitized input.")
        .default_value(Value::Int(0))?
        .end();
    Ok(())
}

fn add_json_streamer_section(root: &Root, env: &Env) -> Result<(), Error> {
    let node = root.children().array_node("json_streamer", None)?;
    node.info("JSON streamer configuration");
    toggle(
        &node,
        env.enable_if_standalone(
            "symfony/json-streamer",
            "Symfony\\Component\\JsonStreamer\\StreamWriterInterface",
        ),
    )?;
    node.children()
        .array_node("default_options", None)?
        .add_defaults_if_not_set()
        .ignore_extra_keys(false)
        .children()
        .boolean_node("include_null_properties")?
        .info("Encode the properties with null value")
        .default_false()?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}
