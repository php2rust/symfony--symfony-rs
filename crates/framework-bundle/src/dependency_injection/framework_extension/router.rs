//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! `registerRouterConfiguration()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::container_builder::EnvFormat;

use super::php::{get, isset, string};
use super::{Ctx, EXPRESSION_LANGUAGE, FrameworkExtension, definition};

const ROUTER_CONTEXT_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\RouterContextMiddleware";

impl FrameworkExtension {
    /// `registerRouterConfiguration($config, $container, $loader, $enabledLocales)`.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    pub(super) fn register_router_configuration(
        &self,
        config: &Value,
        ctx: &Ctx,
        enabled_locales: &PhpArray,
    ) -> Result<()> {
        if !self.read_config_enabled("router", ctx, config)? {
            let mut c = ctx.c();
            c.remove_definition("console.command.router_debug");
            c.remove_definition("console.command.router_match");
            c.remove_definition("messenger.middleware.router_context");

            return Ok(());
        }
        let config = config.as_array().cloned().unwrap_or_default();
        if !ctx.classes.class_exists(ROUTER_CONTEXT_MIDDLEWARE) {
            ctx.c()
                .remove_definition("messenger.middleware.router_context");
        }

        // Read the deprecated "router.request_context.{host,scheme}" parameters before routing.php
        // sets their defaults, so that an explicit user value takes precedence. They are inlined as
        // arguments of the "router.request_context" service below: this avoids both triggering their
        // deprecation and eagerly resolving every env-var-based parameter through ParameterBag::all()
        // at runtime.
        let (request_context_host, request_context_scheme) = {
            let c = ctx.c();
            let parameters = c.get_parameter_bag().all();
            let or = |name: &str, default: &str| {
                parameters
                    .get(&Key::from(name))
                    .filter(|v| !v.is_null())
                    .cloned()
                    .unwrap_or_else(|| Value::from(default))
            };
            (
                or("router.request_context.host", "localhost"),
                or("router.request_context.scheme", "http"),
            )
        };

        ctx.load("routing.php")?;

        let mut c = ctx.c();
        c.get_definition("router.request_context")?
            .set_argument(1, request_context_host)
            .set_argument(2, request_context_scheme);

        c.deprecate_parameter(
            "router.request_context.scheme",
            "symfony/framework-bundle",
            "8.1",
            Some("Parameter \"router.request_context.scheme\" is deprecated, use \"router.request_context.base_url\" parameter or the \"framework.router.default_uri\" config option instead."),
        )?;
        c.deprecate_parameter(
            "router.request_context.host",
            "symfony/framework-bundle",
            "8.1",
            Some("Parameter \"router.request_context.host\" is deprecated, use \"router.request_context.base_url\" parameter or the \"framework.router.default_uri\" config option instead."),
        )?;

        if get(&config, "utf8").is_truthy() {
            c.get_definition("routing.loader")?
                .replace_argument(1, php_array!["utf8" => true])?;
        }

        if !enabled_locales.is_empty() {
            let mut used_envs = Vec::new();
            c.resolve_env_placeholders(
                Value::Array(enabled_locales.clone()),
                &EnvFormat::Placeholder,
                Some(&mut used_envs),
            )?;

            let locales = if used_envs.is_empty() {
                let quoted: Vec<String> = enabled_locales
                    .values()
                    .map(|l| {
                        String::from_utf8_lossy(&php_pcre::preg_quote(string(l).as_bytes(), None))
                            .into_owned()
                    })
                    .collect();
                Value::from(quoted.join("|"))
            } else {
                let array_map = definition("array");
                array_map
                    .set_factory("array_map")
                    .set_arguments(PhpArray::list([
                        Value::from("preg_quote"),
                        Value::Array(enabled_locales.clone()),
                    ]));
                let implode = definition("string");
                implode
                    .set_factory("implode")
                    .set_arguments(PhpArray::list([Value::from("|"), Value::from(array_map)]));
                Value::from(implode)
            };

            c.get_definition("routing.loader")?
                .replace_argument(2, php_array!["_locale" => locales])?;
        }

        if !ctx.classes.will_be_available(
            "symfony/expression-language",
            EXPRESSION_LANGUAGE,
            &["symfony/framework-bundle", "symfony/routing"],
        ) {
            c.remove_definition("router.expression_language_provider");
        }

        c.set_parameter("router.resource", get(&config, "resource").clone())?;
        c.set_parameter("router.cache_dir", "%kernel.build_dir%")?;
        let router = c.find_definition("router.default")?;
        let mut argument = router.argument(2)?.as_array().cloned().unwrap_or_default();
        argument.insert(
            "strict_requirements",
            get(&config, "strict_requirements").clone(),
        );
        if isset(&config, "type") {
            argument.insert("resource_type", get(&config, "type").clone());
        }
        router.replace_argument(2, Value::Array(argument))?;

        c.set_parameter(
            "request_listener.http_port",
            get(&config, "http_port").clone(),
        )?;
        c.set_parameter(
            "request_listener.https_port",
            get(&config, "https_port").clone(),
        )?;

        if !get(&config, "default_uri").is_null() {
            c.set_parameter(
                "router.request_context.base_url",
                get(&config, "default_uri").clone(),
            )?;
        }
        Ok(())
    }
}
