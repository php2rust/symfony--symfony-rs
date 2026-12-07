//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php: its HTTP
//! sections: `registerRequestConfiguration()`,
//! `registerAssetsConfiguration()` (with `createPackageDefinition()` and
//! `createVersion()`), `registerHttpCacheConfiguration()`,
//! `registerEsiConfiguration()`, `registerSsiConfiguration()`,
//! `registerFragmentsConfiguration()` and `registerSessionConfiguration()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php_value::{Key, PhpArray, Value};
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

use super::php::{array, get, isset, opt_string, php_logic, string, truthy};
use super::{Ctx, FrameworkExtension, definition};

const REQUEST: &str = "Symfony\\Component\\HttpFoundation\\Request";
const PACKAGE_INTERFACE: &str = "Symfony\\Component\\Asset\\PackageInterface";

/// `registerRequestConfiguration($config, $container, $loader)`.
pub(super) fn register_request_configuration(config: &PhpArray, ctx: &Ctx) -> Result<()> {
    if truthy(config, "formats") {
        ctx.load("request.php")?;

        let listener = ctx
            .c()
            .get_definition("request.add_request_formats_listener")?;
        listener.replace_argument(0, get(config, "formats").clone())?;
    }
    Ok(())
}

/// `registerAssetsConfiguration($config, $container, $loader)`.
pub(super) fn register_assets_configuration(config: &PhpArray, ctx: &Ctx) -> Result<()> {
    ctx.load("assets.php")?;

    let mut c = ctx.c();
    let version_format = opt_string(config, "version_format");
    let default_version = if truthy(config, "version_strategy") {
        Reference::new(string(get(config, "version_strategy")))
    } else {
        create_version(
            &mut c,
            opt_string(config, "version").as_deref(),
            version_format.as_deref(),
            opt_string(config, "json_manifest_path").as_deref(),
            "_default",
            truthy(config, "strict_mode"),
        )?
    };

    let base_path = opt_string(config, "base_path");
    let base_urls = array(config, "base_urls");
    let default_package =
        create_package_definition(base_path.as_deref(), &base_urls, default_version.clone())?;
    c.set_definition("assets._default_package", default_package)?;

    // used by the asset mapper for the assets it resolves itself, which already carry a content hash
    c.set_definition(
        "assets._default_package_without_version",
        create_package_definition(
            base_path.as_deref(),
            &base_urls,
            Reference::new("assets.empty_version_strategy"),
        )?,
    )?;

    for (name, package) in array(config, "packages").iter() {
        let name = key_string(name);
        let Some(package) = package.as_array() else {
            continue;
        };
        let version = if isset(package, "version_strategy") {
            Reference::new(string(get(package, "version_strategy")))
        } else if !package.contains_key(&Key::from("version"))
            && !isset(package, "json_manifest_path")
        {
            // if neither version nor json_manifest_path are specified, use the default
            default_version.clone()
        } else {
            // let format fallback to main version_format
            let format = if truthy(package, "version_format") {
                opt_string(package, "version_format")
            } else {
                version_format.clone()
            };
            create_version(
                &mut c,
                opt_string(package, "version").as_deref(),
                format.as_deref(),
                opt_string(package, "json_manifest_path").as_deref(),
                &name,
                truthy(package, "strict_mode"),
            )?
        };

        let package_definition = create_package_definition(
            opt_string(package, "base_path").as_deref(),
            &array(package, "base_urls"),
            version,
        )?;
        package_definition.add_tag(
            "assets.package",
            php_value::php_array!["package" => name.as_str()],
        );
        c.set_definition(&format!("assets._package_{name}"), package_definition)?;
        c.register_alias_for_argument(
            &format!("assets._package_{name}"),
            PACKAGE_INTERFACE,
            Some(&format!("{name}.package")),
            Some(&name),
        )?;
    }
    Ok(())
}

/// A key as `(string)` gives it.
pub(super) fn key_string(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

/// `createPackageDefinition($basePath, $baseUrls, $version)`.
fn create_package_definition(
    base_path: Option<&str>,
    base_urls: &PhpArray,
    version: Reference,
) -> Result<Definition> {
    let has_base_path = base_path.is_some_and(|p| !p.is_empty() && p != "0");
    if has_base_path && !base_urls.is_empty() {
        return Err(php_logic(
            "An asset package cannot have base URLs and base paths.",
        ));
    }

    let package = Definition::child(if base_urls.is_empty() {
        "assets.path_package"
    } else {
        "assets.url_package"
    });
    package
        .replace_argument(
            0,
            if base_urls.is_empty() {
                base_path.map_or(Value::Null, Value::from)
            } else {
                Value::Array(base_urls.clone())
            },
        )?
        .replace_argument(1, version)?;

    Ok(package)
}

/// `createVersion($container, $version, $format, $jsonManifestPath, $name, $strictMode)`.
fn create_version(
    container: &mut ContainerBuilder,
    version: Option<&str>,
    format: Option<&str>,
    json_manifest_path: Option<&str>,
    name: &str,
    strict_mode: bool,
) -> Result<Reference> {
    // Configuration prevents $version and $jsonManifestPath from being set
    if let Some(version) = version {
        let def = Definition::child("assets.static_version_strategy");
        def.replace_argument(0, version)?
            .replace_argument(1, format.map_or(Value::Null, Value::from))?;
        container.set_definition(&format!("assets._version_{name}"), def)?;

        return Ok(Reference::new(format!("assets._version_{name}")));
    }

    if let Some(json_manifest_path) = json_manifest_path {
        let def = Definition::child("assets.json_manifest_version_strategy");
        def.replace_argument(0, json_manifest_path)?;
        def.replace_argument(2, strict_mode)?;
        container.set_definition(&format!("assets._version_{name}"), def)?;

        return Ok(Reference::new(format!("assets._version_{name}")));
    }

    Ok(Reference::new("assets.empty_version_strategy"))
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
        factory.set_factory(php_value::php_array![
            REQUEST,
            "enableHttpMethodParameterOverride"
        ]);
        c.get_definition("http_cache")?.add_argument(factory);
    }

    if !allowed_http_method_override.is_null() {
        let factory = definition("void");
        factory
            .set_factory(php_value::php_array![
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

        ctx.c().set_parameter(
            "fragment.renderer.hinclude.global_template",
            get(&config, "hinclude_default_template").clone(),
        )?;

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
            config.insert("save_path", Value::from("%kernel.cache_dir%/sessions"));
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
            let id = format!(
                ".cache_connection.{}",
                ContainerBuilder::hash(&Value::from(handler_id.as_str()))
            );

            let argument = if c.has_definition(&id) {
                Value::from(Reference::new(id))
            } else {
                Value::from(handler_id.as_str())
            };
            c.get_definition("session.abstract_handler")?
                .replace_argument(0, argument)?;

            c.set_alias("session.handler", "session.abstract_handler")?;
        } else {
            c.set_alias("session.handler", handler_id.as_str())?;
        }
    }

    c.set_parameter("session.save_path", get(&config, "save_path").clone())?;

    c.set_parameter(
        "session.metadata.update_threshold",
        get(&config, "metadata_update_threshold").clone(),
    )
}
