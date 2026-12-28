//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php: its HTTP
//! sections: `registerRequestConfiguration()`,
//! `registerHttpCacheConfiguration()`,
//! `registerEsiConfiguration()`, `registerSsiConfiguration()`,
//! `registerFragmentsConfiguration()` and `registerSessionConfiguration()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_dependency_injection::{Reference, Result};

use super::php::{get, isset, string, truthy};
use super::{Ctx, FrameworkExtension, definition};

const REQUEST: &str = "Symfony\\Component\\HttpFoundation\\Request";

/// `registerRequestConfiguration($config, $container, $loader)`.
pub(super) fn register_request_configuration(config: &PhpArray, ctx: &Ctx) -> Result<()> {
    if truthy(config, "formats") {
        ctx.load("request.php")?;

        let listener = ctx
            .c()
            .get_definition("request.add_request_formats_listener")?;
        listener.replace_argument(0, get(config, "formats").clone())?;
    }

    if isset(config, "serializer") {
        ctx.c()
            .get_definition("argument_resolver.request_payload")?
            .replace_argument(0, Reference::new(string(get(config, "serializer"))))?;
    }
    Ok(())
}

/// `registerHttpCacheConfiguration($config, $container, $httpMethodOverride, $allowedHttpMethodOverride)`.
pub(super) fn register_http_cache_configuration(
    config: &PhpArray,
    ctx: &Ctx,
    http_method_override: bool,
    allowed_http_method_override: &Value,
) -> Result<()> {
    let mut options = config.clone();
    options.remove(&Key::from("enabled"));

    if !truthy(&options, "private_headers") {
        options.remove(&Key::from("private_headers"));
    }

    if !truthy(&options, "skip_response_headers") {
        options.remove(&Key::from("skip_response_headers"));
    }

    let c = ctx.c();
    c.get_definition("http_cache")?
        .set_public(truthy(config, "enabled"))
        .replace_argument(3, Value::Array(options))?;

    if http_method_override {
        let factory = definition("void");
        factory.set_factory(php2rs_compatibility_tools::value::php_array![
            REQUEST,
            "enableHttpMethodParameterOverride"
        ]);
        c.get_definition("http_cache")?.add_argument(factory);
    }

    if !allowed_http_method_override.is_null() {
        let factory = definition("void");
        factory
            .set_factory(php2rs_compatibility_tools::value::php_array![
                REQUEST,
                "setAllowedHttpMethodOverride"
            ])
            .add_argument(allowed_http_method_override.clone());
        c.get_definition("http_cache")?.add_argument(factory);
    }
    Ok(())
}

impl FrameworkExtension {
    /// `registerEsiConfiguration($config, $container, $loader)`.
    pub(super) fn register_esi_configuration(&self, config: &Value, ctx: &Ctx) -> Result<()> {
        if !self.read_config_enabled("esi", ctx, config)? {
            ctx.c().remove_definition("fragment.renderer.esi");

            return Ok(());
        }

        ctx.load("esi.php")
    }

    /// `registerSsiConfiguration($config, $container, $loader)`.
    pub(super) fn register_ssi_configuration(&self, config: &Value, ctx: &Ctx) -> Result<()> {
        if !self.read_config_enabled("ssi", ctx, config)? {
            ctx.c().remove_definition("fragment.renderer.ssi");

            return Ok(());
        }

        ctx.load("ssi.php")
    }

    /// `registerFragmentsConfiguration($config, $container, $loader)`.
    pub(super) fn register_fragments_configuration(&self, config: &Value, ctx: &Ctx) -> Result<()> {
        if !self.read_config_enabled("fragments", ctx, config)? {
            ctx.c().remove_definition("fragment.renderer.hinclude");

            return Ok(());
        }
        let config = config.as_array().cloned().unwrap_or_default();

        {
            let template = get(&config, "hinclude_default_template").clone();
            let mut c = ctx.c();
            c.get_definition("fragment.renderer.hinclude")?
                .replace_argument(2, template.clone())?;

            c.set_parameter("fragment.renderer.hinclude.global_template", template)?;
            c.deprecate_parameter(
                "fragment.renderer.hinclude.global_template",
                "symfony/framework-bundle",
                "8.2",
                Some("The \"%s\" parameter is deprecated. It will be removed in version 9.0."),
            )?;
        }

        ctx.load("fragment_listener.php")?;
        ctx.c()
            .set_parameter("fragment.path", get(&config, "path").clone())
    }
}

/// `registerSessionConfiguration($config, $container, $loader)`.
pub(super) fn register_session_configuration(config: &PhpArray, ctx: &Ctx) -> Result<()> {
    ctx.load("session.php")?;
    let mut config = config.clone();

    let mut c = ctx.c();
    // session storage
    c.set_alias(
        "session.storage.factory",
        string(get(&config, "storage_factory_id")).as_str(),
    )?;

    let mut options = PhpArray::new();
    options.insert("cache_limiter", Value::from("0"));
    for key in [
        "name",
        "cookie_lifetime",
        "cookie_path",
        "cookie_domain",
        "cookie_secure",
        "cookie_httponly",
        "cookie_samesite",
        "use_cookies",
        "gc_maxlifetime",
        "gc_probability",
        "gc_divisor",
    ] {
        if isset(&config, key) {
            options.insert(key, get(&config, key).clone());
        }
    }

    if matches!(get(&options, "cookie_secure"), Value::String(s) if s.as_bytes() == b"auto") {
        c.get_definition("session.storage.factory.native")?
            .replace_argument(3, true)?;
        c.get_definition("session.storage.factory.php_bridge")?
            .replace_argument(2, true)?;
    }

    c.set_parameter("session.storage.options", Value::Array(options.clone()))?;
    c.set_parameter(
        "session.metadata.cookie_lifetime",
        get(&options, "cookie_lifetime").clone(),
    )?;

    // session handler (the internal callback registered with PHP session management)
    let handler = if isset(&config, "handler_id") {
        get(&config, "handler_id").clone()
    } else {
        get(&config, "save_path").clone()
    };
    if handler.is_null() {
        config.insert("save_path", Value::Null);
        c.set_alias("session.handler", "session.handler.native")?;
    } else {
        if !isset(&config, "handler_id") {
            config.insert("handler_id", Value::from("session.handler.native_file"));
        }

        if !config.contains_key(&Key::from("save_path")) {
            config.insert("save_path", Value::from("%kernel.share_dir%/sessions"));
        }
        let handler_id = get(&config, "handler_id").clone();
        let mut used_envs = Vec::new();
        c.resolve_env_placeholders(
            handler_id.clone(),
            &EnvFormat::Placeholder,
            Some(&mut used_envs),
        )?;
        let handler_id = string(&handler_id);

        if !used_envs.is_empty() || handler_id.contains("://") {
            c.get_definition("session.abstract_handler")?
                .replace_argument(0, handler_id.as_str())?;

            c.set_alias("session.handler", "session.abstract_handler")?;
        } else {
            c.set_alias("session.handler", handler_id.as_str())?;
        }
    }

    c.set_parameter("session.save_path", get(&config, "save_path").clone())?;

    c.set_parameter(
        "session.metadata.update_threshold",
        get(&config, "metadata_update_threshold").clone(),
    )?;

    c.get_definition("session.attribute_bag")?
        .replace_argument(1, get(&config, "isolate_attributes").clone())?;
    Ok(())
}
