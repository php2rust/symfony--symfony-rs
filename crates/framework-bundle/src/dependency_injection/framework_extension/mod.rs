//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! the `framework` extension, which processes the configuration and fills
//! the container with the parameters and services it asks for.
//!
//! What upstream asks PHP at run time comes from the build here, as for
//! [`Configuration`]: `class_exists()`, `interface_exists()`,
//! `property_exists()` and `ContainerBuilder::willBeAvailable()` look the
//! class up in the container's class registry, and `extension_loaded()`
//! reads the [`Platform`]. The service files the extension loads are the
//! ported ones ([`crate::resources::config`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

mod asset_mapper;
mod autoconfiguration;
mod cache;
mod components;
mod debug;
mod form;
mod html_sanitizer;
mod http;
mod http_client;
mod lock;
mod mailer;
mod messenger;
mod notifier;
use symfony_dependency_injection::bundle_support::config as php;
mod profiler;
mod router;
mod security;
mod serializer;
mod translator;
mod validation;
mod workflow;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::{Key, PhpArray, Value};
use symfony_config::FileLocator;
use symfony_config::definition::ConfigurationInterface;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_dependency_injection::extension::extension_trait::with_shared;
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};
use symfony_dependency_injection::kernel::{BundleInterface, ServicesBundle};
use symfony_dependency_injection::loader::{
    PhpFileLoader, SharedContainer, from_config_error, lock,
};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, DefinitionError, Error, InvalidBehavior, Reference, Result,
};

use self::php::{Classes, array, at, get, isset};
use super::configuration::{Configuration, Platform};
use crate::resources::config::{CONFIG_DIR, php_files};

/// `FrameworkExtension::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\FrameworkExtension";

const SERVICES_BUNDLE: &str = "Symfony\\Component\\DependencyInjection\\Kernel\\ServicesBundle";
const APPLICATION: &str = "Symfony\\Component\\Console\\Application";
const VALIDATION: &str = "Symfony\\Component\\Validator\\Validation";
const TRANSLATOR: &str = "Symfony\\Component\\Translation\\Translator";
const EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage";
const SERIALIZER: &str = "Symfony\\Component\\Serializer\\Serializer";
const FORM: &str = "Symfony\\Component\\Form\\Form";
const FULL_STACK: &str = "Symfony\\Bundle\\FullStack";
const MAILER_TEST_COMMAND: &str = "Symfony\\Component\\Mailer\\Command\\MailerTestCommand";

/// `class FrameworkExtension extends Extension`.
#[derive(Debug)]
pub struct FrameworkExtension {
    base: Extension,
    platform: Platform,
    /// `$configsEnabled`.
    configs_enabled: Mutex<HashMap<String, bool>>,
    /// What a subclass's `hasConsole()` returns, when one overrides it.
    has_console: Option<bool>,
}

impl FrameworkExtension {
    /// `new FrameworkExtension()`, with the PHP extensions the
    /// application would have loaded.
    pub fn new(platform: Platform) -> Self {
        Self {
            base: Extension::new(CLASS),
            platform,
            configs_enabled: Mutex::new(HashMap::new()),
            has_console: None,
        }
    }

    /// A subclass whose `hasConsole()` returns `has_console` (upstream's
    /// tests override it).
    #[must_use]
    pub const fn with_has_console(mut self, has_console: bool) -> Self {
        self.has_console = Some(has_console);
        self
    }

    /// The `Extension` base.
    pub const fn base(&self) -> &Extension {
        &self.base
    }

    fn enabled(&self) -> MutexGuard<'_, HashMap<String, bool>> {
        self.configs_enabled
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `isInitializedConfigEnabled($path)`.
    fn is_initialized_config_enabled(&self, path: &str) -> Result<bool> {
        self.enabled().get(path).copied().ok_or_else(|| {
            Error::logic(format!(
                "Can not read config enabled at \"{path}\" because it has not been initialized."
            ))
        })
    }

    /// `readConfigEnabled($path, $container, $config)`.
    fn read_config_enabled(&self, path: &str, ctx: &Ctx, config: &Value) -> Result<bool> {
        if let Some(&enabled) = self.enabled().get(path) {
            return Ok(enabled);
        }
        let config = config.as_array().cloned().unwrap_or_default();
        let enabled = self.base.is_config_enabled(&ctx.c(), &config)?;
        self.enabled().insert(path.to_owned(), enabled);
        Ok(enabled)
    }

    /// `writeConfigEnabled($path, $value, $config)`.
    fn write_config_enabled(&self, path: &str, value: bool, config: &mut Value) -> Result<()> {
        if self.enabled().contains_key(path) {
            return Err(Error::logic(
                "Can not change config enabled because it has already been read.",
            ));
        }
        self.enabled().insert(path.to_owned(), value);
        if let Value::Array(config) = config {
            config.insert("enabled", Value::Bool(value));
        }
        Ok(())
    }

    /// `hasConsole()`: `class_exists(Application::class)`, unless a
    /// subclass answers.
    fn has_console(ctx: &Ctx) -> bool {
        ctx.has_console
            .unwrap_or_else(|| ctx.classes.class_exists(APPLICATION))
    }

    /// `\extension_loaded($name)`.
    fn extension_loaded(&self, name: &str) -> bool {
        self.platform.extensions.iter().any(|e| e == name)
    }

    /// `load()` on the shared container.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn load_shared(&self, configs: &[Value], shared: &SharedContainer) -> Result<()> {
        let mut ctx = Ctx::new(shared);
        ctx.has_console = self.has_console;
        let classes = ctx.classes.clone();

        if !classes.will_be_available(
            "symfony/validator",
            VALIDATION,
            &["symfony/framework-bundle", "symfony/form"],
        ) {
            ctx.c()
                .set_parameter("validator.translation_domain", "validators")?;
        }

        ctx.load("web.php")?;
        ctx.load("services.php")?;
        ctx.load("fragment_renderer.php")?;
        ctx.load("error_renderer.php")?;

        if !classes.class_exists(
            "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RequestHeaderValueResolver",
        ) {
            ctx.c()
                .remove_definition("argument_resolver.header_value_resolver");
        }
        if !classes.class_exists(
            "Symfony\\Component\\HttpKernel\\EventListener\\ControllerAttributesListener",
        ) {
            let mut c = ctx.c();
            c.remove_definition("kernel.controller_attributes_listener");
            c.remove_definition("serialize_controller_result_listener");
        }

        if !classes.will_be_available(
            "symfony/expression-language",
            EXPRESSION_LANGUAGE,
            &["symfony/framework-bundle"],
        ) {
            ctx.c().remove_definition("controller.expression_language");
        }

        ctx.load("process.php")?;

        if !classes.class_exists("Symfony\\Component\\Process\\Messenger\\RunProcessMessageHandler")
        {
            ctx.c()
                .remove_definition("process.messenger.process_message_handler");
        }

        if Self::has_console(&ctx) {
            ctx.load("console.php")?;

            let mut c = ctx.c();
            if !classes.class_exists("Symfony\\Component\\Translation\\Command\\XliffLintCommand") {
                c.remove_definition("console.command.xliff_lint");
            }
            if !classes.class_exists("Symfony\\Component\\Yaml\\Command\\LintCommand") {
                c.remove_definition("console.command.yaml_lint");
            }

            if !classes
                .class_exists("Symfony\\Component\\Translation\\Command\\TranslationLintCommand")
            {
                c.remove_definition("console.command.translation_lint");
            }

            if !classes
                .class_exists("Symfony\\Component\\Console\\Messenger\\RunCommandMessageHandler")
            {
                c.remove_definition("console.messenger.application");
                c.remove_definition("console.messenger.execute_command_handler");
            }
        }

        // Load Cache configuration first as it is used by other components
        ctx.load("cache.php")?;

        let debug = ctx.c().get_parameter("kernel.debug")?.is_truthy();
        if debug {
            // clears the pools that cache metadata read from mapping files, so that editing one of
            // these files is enough to refresh them
            ctx.load("cache_debug.php")?;
        }

        let configuration = Configuration::new(debug, classes.0.clone(), self.platform.clone());
        let mut config = Value::Array(self.base.process_configuration(&configuration, configs)?);
        let config = &mut config;

        // warmup config enabled
        self.read_config_enabled("translator", &ctx, at(config, "translator"))?;
        self.read_config_enabled("property_access", &ctx, at(config, "property_access"))?;
        self.read_config_enabled("profiler", &ctx, at(config, "profiler"))?;
        self.read_config_enabled("workflows", &ctx, at(config, "workflows"))?;

        // A translator must always be registered (as support is included by
        // default in the Form and Validator component). If disabled, an identity
        // translator will be used and everything will still work as expected.
        if self.read_config_enabled("translator", &ctx, at(config, "translator"))?
            || self.read_config_enabled("form", &ctx, at(config, "form"))?
            || self.read_config_enabled("validation", &ctx, at(config, "validation"))?
        {
            if !classes.class_exists(TRANSLATOR)
                && self.read_config_enabled("translator", &ctx, at(config, "translator"))?
            {
                return Err(Error::logic(
                    "Translation support cannot be enabled as the Translation component is not installed. Try running \"composer require symfony/translation\".",
                ));
            }

            if classes.class_exists(TRANSLATOR) {
                ctx.load("identity_translator.php")?;
            }
        }

        {
            let c = ctx.c();
            c.get_definition("locale_listener")?
                .replace_argument(3, at(config, "set_locale_from_accept_language").clone())?;
            c.get_definition("response_listener")?
                .replace_argument(1, at(config, "set_content_language_from_locale").clone())?;
            let handle_all_throwables = at(config, "handle_all_throwables");
            c.get_definition("http_kernel")?.replace_argument(
                4,
                if handle_all_throwables.is_null() {
                    Value::Bool(false)
                } else {
                    handle_all_throwables.clone()
                },
            )?;
        }

        // If the slugger is used but the String component is not available, we should throw an error
        if classes.will_be_available(
            "symfony/string",
            "Symfony\\Component\\String\\Slugger\\SluggerInterface",
            &["symfony/framework-bundle"],
        ) {
            if !classes.will_be_available(
                "symfony/translation",
                "Symfony\\Contracts\\Translation\\LocaleAwareInterface",
                &["symfony/framework-bundle"],
            ) {
                ctx.c()
                    .register(
                        "slugger",
                        Some("Symfony\\Component\\String\\Slugger\\SluggerInterface"),
                    )?
                    .add_error(DefinitionError::Text(
                        "You cannot use the \"slugger\" service since the Translation contracts are not installed. Try running \"composer require symfony/translation\".".to_owned(),
                    ));
            }

            // `!\defined('PHPUNIT_COMPOSER_INSTALL')`: this port does not run
            // under PHPUnit.
            if !self.extension_loaded("intl") {
                symfony_deprecation_contracts::trigger_deprecation(
                    b"",
                    b"",
                    b"Please install the \"intl\" PHP extension for best performance.",
                );
            }
        } else {
            ctx.c()
                .register(
                    "slugger",
                    Some("Symfony\\Component\\String\\Slugger\\SluggerInterface"),
                )?
                .add_error(DefinitionError::Text(
                    "You cannot use the \"slugger\" service since the String component is not installed. Try running \"composer require symfony/string\".".to_owned(),
                ));
        }

        let mut empty_secret_hint = "\"framework.secret\" option".to_owned();
        if !at(config, "secret").is_null() {
            let secret = at(config, "secret").clone();
            let mut c = ctx.c();
            c.set_parameter("kernel.secret", secret.clone())?;
            let mut used_envs = Vec::new();
            c.resolve_env_placeholders(secret, &EnvFormat::Placeholder, Some(&mut used_envs))?;

            if !used_envs.is_empty() {
                empty_secret_hint = format!(
                    "\"{}\" env var{}",
                    used_envs.join("\", \""),
                    if used_envs.len() == 1 { "" } else { "s" }
                );
            }
        }
        {
            let mut c = ctx.c();
            c.parameter_cannot_be_empty(
                "kernel.secret",
                &format!("A non-empty value for the parameter \"kernel.secret\" is required. Did you forget to configure the {empty_secret_hint}?"),
            )?;

            c.set_parameter(
                "kernel.http_method_override",
                at(config, "http_method_override").clone(),
            )?;
            c.set_parameter(
                "kernel.allowed_http_method_override",
                at(config, "allowed_http_method_override").clone(),
            )?;
            c.set_parameter(
                "kernel.trust_x_sendfile_type_header",
                at(config, "trust_x_sendfile_type_header").clone(),
            )?;
            c.set_parameter(
                "kernel.trusted_hosts",
                first_if_single(at(config, "trusted_hosts")),
            )?;
            c.set_parameter(
                "kernel.default_locale",
                at(config, "default_locale").clone(),
            )?;
            c.set_parameter(
                "kernel.enabled_locales",
                at(config, "enabled_locales").clone(),
            )?;
            c.set_parameter(
                "kernel.error_controller",
                at(config, "error_controller").clone(),
            )?;

            if at(config, "trusted_proxies").is_truthy()
                && at(config, "trusted_headers").is_truthy()
            {
                c.set_parameter(
                    "kernel.trusted_proxies",
                    first_if_single(at(config, "trusted_proxies")),
                )?;
                c.set_parameter(
                    "kernel.trusted_headers",
                    first_if_single(at(config, "trusted_headers")),
                )?;
            }

            if !c.has_parameter("debug.file_link_format") {
                c.set_parameter("debug.file_link_format", at(config, "ide").clone())?;
            }
        }

        let test = at(config, "test").is_truthy();
        if test {
            ctx.load("test.php")?;

            if !classes.class_exists("Symfony\\Component\\BrowserKit\\AbstractBrowser") {
                ctx.c().remove_definition("test.client");
            }
        }

        if self.read_config_enabled("request", &ctx, at(config, "request"))? {
            http::register_request_configuration(&array_of(config, "request"), &ctx)?;
        }

        if self.read_config_enabled("assets", &ctx, at(config, "assets"))? {
            if !classes.class_exists("Symfony\\Component\\Asset\\Package") {
                return Err(Error::logic(
                    "Asset support cannot be enabled as the Asset component is not installed. Try running \"composer require symfony/asset\".",
                ));
            }

            http::register_assets_configuration(&array_of(config, "assets"), &ctx)?;
        }

        if self.read_config_enabled("asset_mapper", &ctx, at(config, "asset_mapper"))? {
            if !classes.class_exists("Symfony\\Component\\AssetMapper\\AssetMapper") {
                return Err(Error::logic(
                    "AssetMapper support cannot be enabled as the AssetMapper component is not installed. Try running \"composer require symfony/asset-mapper\".",
                ));
            }

            let assets = self.read_config_enabled("assets", &ctx, at(config, "assets"))?;
            let http_client =
                self.read_config_enabled("http_client", &ctx, at(config, "http_client"))?;
            asset_mapper::register_asset_mapper_configuration(
                &array_of(config, "asset_mapper"),
                &ctx,
                assets,
                http_client,
            )?;
        } else {
            ctx.c().remove_definition("cache.asset_mapper");
        }

        if self.read_config_enabled("http_client", &ctx, at(config, "http_client"))? {
            self.read_config_enabled("rate_limiter", &ctx, at(config, "rate_limiter"))?; // makes sure that isInitializedConfigEnabled() will work
            self.register_http_client_configuration(&array_of(config, "http_client"), &ctx)?;
        }

        if self.read_config_enabled("mailer", &ctx, at(config, "mailer"))? {
            let webhook = self.read_config_enabled("webhook", &ctx, at(config, "webhook"))?;
            mailer::register_mailer_configuration(&array_of(config, "mailer"), &ctx, webhook)?;

            if !Self::has_console(&ctx) || !classes.class_exists(MAILER_TEST_COMMAND) {
                ctx.c().remove_definition("console.command.mailer_test");
            }
        }

        let property_info_enabled =
            self.read_config_enabled("property_info", &ctx, at(config, "property_info"))?;
        http::register_http_cache_configuration(
            &array_of(config, "http_cache"),
            &ctx,
            at(config, "http_method_override").is_truthy(),
            at(config, "allowed_http_method_override"),
        )?;
        self.register_esi_configuration(at(config, "esi"), &ctx)?;
        self.register_ssi_configuration(at(config, "ssi"), &ctx)?;
        self.register_fragments_configuration(at(config, "fragments"), &ctx)?;
        self.register_translator_configuration(
            at(config, "translator"),
            &ctx,
            &php::string(at(config, "default_locale")),
            &array_of(config, "enabled_locales"),
        )?;
        workflow::register_workflow_configuration(at(config, "workflows"), &ctx)?;
        debug::register_debug_configuration(&array_of(config, "php_errors"), &ctx)?;
        self.register_router_configuration(
            at(config, "router"),
            &ctx,
            &array_of(config, "enabled_locales"),
        )?;
        self.register_property_access_configuration(at(config, "property_access"), &ctx)?;
        self.register_secrets_configuration(at(config, "secrets"), &ctx, at(config, "secret"))?;

        {
            let c = ctx.c();
            let exception_listener = c.get_definition("exception_listener")?;

            let mut loggers = PhpArray::new();
            for exception in array_of(config, "exceptions").values() {
                let Some(exception) = exception.as_array() else {
                    continue;
                };
                if !isset(exception, "log_channel") {
                    continue;
                }
                let channel = php::string(get(exception, "log_channel"));
                loggers.insert(
                    Key::from(channel.as_str()),
                    Value::from(Reference::with_behavior(
                        format!("monolog.logger.{channel}"),
                        InvalidBehavior::Null,
                    )),
                );
            }

            exception_listener
                .replace_argument(3, at(config, "exceptions").clone())?
                .set_argument(4, Value::Array(loggers));
        }

        if self.read_config_enabled("serializer", &ctx, at(config, "serializer"))? {
            if !classes.class_exists(SERIALIZER) {
                return Err(Error::logic(
                    "Serializer support cannot be enabled as the Serializer component is not installed. Try running \"composer require symfony/serializer-pack\".",
                ));
            }

            self.register_serializer_configuration(at(config, "serializer"), &ctx)?;
        } else {
            let mut c = ctx.c();
            c.get_definition("argument_resolver.request_payload")?
                .set_arguments(PhpArray::new())
                .add_error(DefinitionError::Text(format!(
                    "You can neither use \"#[MapRequestPayload]\" nor \"#[MapQueryString]\" since the Serializer component is not {}",
                    if classes.class_exists(SERIALIZER) {
                        "enabled. Try setting \"framework.serializer.enabled\" to true."
                    } else {
                        "installed. Try running \"composer require symfony/serializer-pack\"."
                    }
                )))
                .add_tag("container.error", PhpArray::new())
                .clear_tag("kernel.event_subscriber");

            c.remove_definition("console.command.serializer_debug");
        }

        let type_info_enabled =
            self.read_config_enabled("type_info", &ctx, at(config, "type_info"))?;
        if type_info_enabled {
            Self::register_type_info_configuration(&array_of(config, "type_info"), &ctx)?;
        }

        if property_info_enabled {
            Self::register_property_info_configuration(&array_of(config, "property_info"), &ctx)?;
        }

        if self.read_config_enabled("json_streamer", &ctx, at(config, "json_streamer"))? {
            if !type_info_enabled {
                return Err(Error::logic(format!(
                    "JsonStreamer support cannot be enabled as the TypeInfo component is not {}",
                    if classes.interface_exists(
                        "Symfony\\Component\\TypeInfo\\TypeResolver\\TypeResolverInterface"
                    ) {
                        "enabled."
                    } else {
                        "installed. Try running \"composer require symfony/type-info\"."
                    }
                )));
            }

            serializer::register_json_streamer_configuration(
                &array_of(config, "json_streamer"),
                &ctx,
            )?;
        }

        if self.read_config_enabled("lock", &ctx, at(config, "lock"))? {
            lock::register_lock_configuration(&array_of(config, "lock"), &ctx)?;
        }

        if self.read_config_enabled("semaphore", &ctx, at(config, "semaphore"))? {
            lock::register_semaphore_configuration(&array_of(config, "semaphore"), &ctx)?;
        }

        if self.read_config_enabled("rate_limiter", &ctx, at(config, "rate_limiter"))? {
            if !classes.interface_exists("Symfony\\Component\\RateLimiter\\LimiterInterface") {
                return Err(Error::logic(
                    "Rate limiter support cannot be enabled as the RateLimiter component is not installed. Try running \"composer require symfony/rate-limiter\".",
                ));
            }

            self.register_rate_limiter_configuration(&array_of(config, "rate_limiter"), &ctx)?;
        }

        if self.read_config_enabled("web_link", &ctx, at(config, "web_link"))? {
            if !classes.class_exists("Symfony\\Component\\WebLink\\HttpHeaderSerializer") {
                return Err(Error::logic(
                    "WebLink support cannot be enabled as the WebLink component is not installed. Try running \"composer require symfony/web-link\".",
                ));
            }

            ctx.load("web_link.php")?;
        }

        if self.read_config_enabled("uid", &ctx, at(config, "uid"))? {
            if !classes.class_exists("Symfony\\Component\\Uid\\Factory\\UuidFactory") {
                return Err(Error::logic(
                    "Uid support cannot be enabled as the Uid component is not installed. Try running \"composer require symfony/uid\".",
                ));
            }

            Self::register_uid_configuration(&array_of(config, "uid"), &ctx)?;
        } else {
            ctx.c().remove_definition("argument_resolver.uid");
        }

        // register cache before session so both can share the connection services
        cache::register_cache_configuration(&array_of(config, "cache"), &ctx)?;

        if self.read_config_enabled("session", &ctx, at(config, "session"))? {
            if !self.extension_loaded("session") {
                return Err(Error::logic(
                    "Session support cannot be enabled as the session extension is not installed. See https://php.net/session.installation for instructions.",
                ));
            }

            http::register_session_configuration(&array_of(config, "session"), &ctx)?;
            if test {
                // test listener will replace the existing session listener
                // as we are aliasing to avoid duplicated registered events
                ctx.c()
                    .set_alias("session_listener", "test.session.listener")?;
            }
        } else if test {
            ctx.c().remove_definition("test.session.listener");
        }

        // csrf depends on session or stateless token ids being registered
        if at(at(config, "csrf_protection"), "enabled").is_null() {
            let enabled = (at(at(config, "csrf_protection"), "stateless_token_ids").is_truthy()
                || self.read_config_enabled("session", &ctx, at(config, "session"))?)
                && !classes.class_exists(FULL_STACK)
                && classes.will_be_available(
                    "symfony/security-csrf",
                    "Symfony\\Component\\Security\\Csrf\\CsrfTokenManagerInterface",
                    &["symfony/framework-bundle"],
                );
            if let Some(csrf_protection) = entry(config, "csrf_protection") {
                self.write_config_enabled("csrf_protection", enabled, csrf_protection)?;
            }
        }
        self.register_security_csrf_configuration(at(config, "csrf_protection"), &ctx)?;

        // form depends on csrf being registered
        if self.read_config_enabled("form", &ctx, at(config, "form"))? {
            if !classes.class_exists(FORM) {
                return Err(Error::logic(
                    "Form support cannot be enabled as the Form component is not installed. Try running \"composer require symfony/form\".",
                ));
            }

            self.register_form_configuration(config, &ctx)?;

            if classes.will_be_available(
                "symfony/validator",
                VALIDATION,
                &["symfony/framework-bundle", "symfony/form"],
            ) {
                if let Some(validation) = entry(config, "validation") {
                    self.write_config_enabled("validation", true, validation)?;
                }
            } else {
                let mut c = ctx.c();
                c.remove_definition("form.type_extension.form.validator");
                c.remove_definition("form.type_guesser.validator");
            }
            if !self.read_config_enabled("html_sanitizer", &ctx, at(config, "html_sanitizer"))? {
                ctx.c()
                    .remove_definition("form.type_extension.form.html_sanitizer");
            }
        } else {
            ctx.c().remove_definition("console.command.form_debug");
        }

        // validation depends on form, annotations being registered
        self.register_validation_configuration(
            at(config, "validation"),
            &ctx,
            property_info_enabled,
        )?;

        let messenger_enabled =
            self.read_config_enabled("messenger", &ctx, at(config, "messenger"))?;

        if self.read_config_enabled("scheduler", &ctx, at(config, "scheduler"))? {
            if !messenger_enabled {
                return Err(Error::logic(format!(
                    "Scheduler support cannot be enabled as the Messenger component is not {}",
                    if classes
                        .interface_exists("Symfony\\Component\\Messenger\\MessageBusInterface")
                    {
                        "enabled."
                    } else {
                        "installed. Try running \"composer require symfony/messenger\"."
                    }
                )));
            }
            Self::register_scheduler_configuration(&ctx)?;
        } else {
            let mut c = ctx.c();
            c.remove_definition("cache.scheduler");
            c.remove_definition("console.command.scheduler_debug");
        }

        // messenger depends on validation, and lock being registered
        if messenger_enabled {
            let validation_enabled =
                self.read_config_enabled("validation", &ctx, at(config, "validation"))?;
            let lock_enabled = self.read_config_enabled("lock", &ctx, at(config, "lock"))?
                && at(at(at(config, "lock"), "resources"), "default").is_truthy();
            Self::register_messenger_configuration(
                &array_of(config, "messenger"),
                &ctx,
                validation_enabled,
                lock_enabled,
            )?;
        } else {
            let mut c = ctx.c();
            for id in [
                "console.command.messenger_consume_messages",
                "console.command.messenger_stats",
                "console.command.messenger_debug",
                "console.command.messenger_stop_workers",
                "console.command.messenger_setup_transports",
                "console.command.messenger_failed_messages_retry",
                "console.command.messenger_failed_messages_show",
                "console.command.messenger_failed_messages_remove",
                "cache.messenger.restart_workers_signal",
            ] {
                c.remove_definition(id);
            }
        }

        // notifier depends on messenger, mailer being registered
        if self.read_config_enabled("notifier", &ctx, at(config, "notifier"))? {
            let webhook_enabled =
                self.read_config_enabled("webhook", &ctx, at(config, "webhook"))?;
            self.register_notifier_configuration(
                &array_of(config, "notifier"),
                &ctx,
                webhook_enabled,
            )?;
        }

        // profiler depends on form, validation, translation, messenger, mailer, http-client, notifier, serializer being registered. console is optional
        self.register_profiler_configuration(&array_of(config, "profiler"), &ctx)?;

        // These listeners keep every message, attachments included, for the
        // lifetime of the process. Only the profiler and the test assertions
        // consume them, so drop them when neither is around, and let them skip
        // messages nobody will collect otherwise. Test mode keeps collecting
        // unconditionally because the assertions read the listeners directly.
        if !test {
            let logger_listeners = [
                ("mailer", "mailer.message_logger_listener"),
                ("notifier", "notifier.notification_logger_listener"),
            ];

            for (extension, id) in logger_listeners {
                if !self.is_initialized_config_enabled(extension)? {
                    continue;
                }

                if self.is_initialized_config_enabled("profiler")? {
                    ctx.c().get_definition(id)?.set_argument(
                        0,
                        Reference::with_behavior(
                            "profiler.is_disabled_state_checker",
                            InvalidBehavior::Null,
                        ),
                    );
                } else {
                    ctx.c().remove_definition(id);
                }
            }
        }

        if self.read_config_enabled("webhook", &ctx, at(config, "webhook"))? {
            let serializer_enabled =
                self.read_config_enabled("serializer", &ctx, at(config, "serializer"))?;
            notifier::register_webhook_configuration(
                &array_of(config, "webhook"),
                &ctx,
                serializer_enabled,
            )?;

            // If Webhook is installed but the HttpClient component is not available, we should throw an error
            if !self.read_config_enabled("http_client", &ctx, at(config, "http_client"))? {
                ctx.c()
                    .get_definition("webhook.transport")?
                    .set_arguments(PhpArray::new())
                    .add_error(DefinitionError::Text(format!(
                        "You cannot use the \"webhook transport\" service since the HttpClient component is not {}",
                        if classes.class_exists("Symfony\\Component\\HttpClient\\ScopingHttpClient") {
                            "enabled. Try setting \"framework.http_client.enabled\" to true."
                        } else {
                            "installed. Try running \"composer require symfony/http-client\"."
                        }
                    )))
                    .add_tag("container.error", PhpArray::new());
            }
        }

        if self.read_config_enabled("remote_event", &ctx, at(config, "remote_event"))? {
            notifier::register_remote_event_configuration(&ctx)?;
        }

        if self.read_config_enabled("html_sanitizer", &ctx, at(config, "html_sanitizer"))? {
            if !classes.class_exists("Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerConfig") {
                return Err(Error::logic(
                    "HtmlSanitizer support cannot be enabled as the HtmlSanitizer component is not installed. Try running \"composer require symfony/html-sanitizer\".",
                ));
            }

            html_sanitizer::register_html_sanitizer_configuration(
                &array_of(config, "html_sanitizer"),
                &ctx,
            )?;
        }

        autoconfiguration::register(&ctx)?;

        if !at(config, "disallow_search_engine_index").is_truthy() {
            ctx.c()
                .remove_definition("disallow_search_engine_index_response_listener");
        }

        ctx.c()
            .register_for_autoconfiguration(crate::routing::route_loader_interface::CLASS)
            .add_tag(crate::routing::route_loader_interface::TAG, PhpArray::new());

        Ok(())
    }

    /// `getConfiguration($config, $container)`.
    pub fn configuration(&self, container: &ContainerBuilder) -> Result<Configuration> {
        let debug = container.get_parameter("kernel.debug")?.is_truthy();
        Ok(Configuration::new(
            debug,
            container.class_registry(),
            self.platform.clone(),
        ))
    }
}

/// `$config[$key]` as an array.
fn array_of(config: &Value, key: &str) -> PhpArray {
    config
        .as_array()
        .map_or_else(PhpArray::new, |c| array(c, key))
}

/// `&$config[$key]`, for a write (the processed configuration has every
/// section).
fn entry<'a>(config: &'a mut Value, key: &str) -> Option<&'a mut Value> {
    match config {
        Value::Array(array) => array.get_mut(&Key::from(key)),
        _ => None,
    }
}

/// `[0] === array_keys($value) ? $value[0] : $value`.
fn first_if_single(value: &Value) -> Value {
    if let Some(array) = value.as_array()
        && array.len() == 1
        && let Some(first) = array.get(&Key::Int(0))
    {
        return first.clone();
    }
    value.clone()
}

/// What the register methods share: the container, the class registry
/// and the `PhpFileLoader` of `Resources/config`.
struct Ctx {
    shared: SharedContainer,
    classes: Classes,
    loader: Arc<PhpFileLoader>,
    /// The extension's `hasConsole()` override.
    has_console: Option<bool>,
}

impl Ctx {
    /// `new PhpFileLoader($container, new FileLocator(\dirname(__DIR__).'/Resources/config'))`.
    fn new(shared: &SharedContainer) -> Self {
        let classes = Classes(lock(shared).class_registry());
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
            has_console: None,
        }
    }

    /// The container, locked: drop it before `load()`.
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

    /// `$container->getParameter('kernel.debug')`.
    fn debug(&self) -> Result<bool> {
        Ok(self.c().get_parameter("kernel.debug")?.is_truthy())
    }
}

impl ExtensionInterface for FrameworkExtension {
    fn class(&self) -> &str {
        CLASS
    }

    /// `load($configs, $container)`.
    fn load(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        if container.merge_extension_class().is_none() && !container.has_definition("parameter_bag")
        {
            symfony_deprecation_contracts::trigger_deprecation(
                b"symfony/framework-bundle",
                b"8.1",
                format!(
                    "Loading \"{CLASS}\" without first loading \"{SERVICES_BUNDLE}\" is deprecated; call \"new {SERVICES_BUNDLE}()->getContainerExtension()->load([], $container);\" before \"{CLASS}::load()\"."
                )
                .as_bytes(),
            );

            if let Some(extension) = ServicesBundle::bundle().get_container_extension()? {
                extension.load(&[], container)?;
            }
        }

        with_shared(container, |shared| self.load_shared(configs, shared))
    }

    /// `getAlias()`: "framework".
    fn get_alias(&self) -> String {
        "framework".to_owned()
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
        Some("Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Configuration".to_owned())
    }

    fn get_configuration(
        &self,
        _config: &[Value],
        container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        self.configuration(container)
            .ok()
            .map(|c| Box::new(c) as Box<dyn ConfigurationInterface>)
    }
}

/// A new definition of `$class`.
fn definition(class: &str) -> Definition {
    Definition::new(Some(class), PhpArray::new())
}
