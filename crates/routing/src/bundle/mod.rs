//! Port of `RouterBundle.php`: the router and its route loaders.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing RouterBundle.php

mod console_config;
mod routing_config;

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{
    BundleFiles, Classes, attribute_argument, config, import,
};
use symfony_dependency_injection::class_metadata::{AttributeMetadata, Reflector};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Result};

use crate::attribute::{AsRouteLoader, AsRoutingConditionService};
use crate::dependency_injection::LocalizedRoutesPass;

/// `RouterBundle::class`.
pub const ROUTER_BUNDLE: &str = "Symfony\\Component\\Routing\\RouterBundle";

const CONSOLE_BUNDLE: &str = "Symfony\\Component\\Console\\ConsoleBundle";
const CONSOLE_APPLICATION: &str = "Symfony\\Component\\Console\\Application";
const EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/routing",
    class_file: "RouterBundle.php",
    configs: &[
        ("Resources/config/routing.php", routing_config::configure),
        ("Resources/config/console.php", console_config::configure),
    ],
};

/// `class RouterBundle extends AbstractBundle`: the subclass's methods;
/// [`RouterBundle::bundle`] is `new RouterBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RouterBundle;

impl RouterBundle {
    /// `new RouterBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(ROUTER_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![
            RequiredBundle::new(SERVICES_BUNDLE, false),
            RequiredBundle::new(CONSOLE_BUNDLE, true),
        ]
    }
}

impl ConfigurableInterface for RouterBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
        .root_node()
    // canBeEnabled() would enable the router for the empty configuration an auto-registered
    // bundle is loaded with: its "auto_enable" attribute makes ArrayNode::merge() force
    // "enabled" on, and its normalization does the same for an empty array. Everything else
    // it does is kept, so any non-empty configuration still enables the router implicitly.
    .add_defaults_if_not_set()
    .treat_false_like(Value::Array(php_array!["enabled" => false]))
    .treat_true_like(Value::Array(php_array!["enabled" => true]))
    .treat_null_like(Value::Array(php_array!["enabled" => true]))
    .before_normalization()
    .if_array()
    .then(enable_a_configuration)
    .end()?
    // the resource is only demanded once the router is actually enabled, so that the
    // empty configuration above stays valid
    .validate()
    .if_true_with(has_no_resource)
    .then_invalid("The child config \"resource\" under \"router\" must be configured.")
    .end()?
    .children()
    .boolean_node("enabled")?
    .resolves_at_compile_time(true)
    .default_false()?
    .end()
    .scalar_node("resource")?
    .default_null()?
    .end()
    .scalar_node("type")?
    .end()
    .scalar_node("default_uri")?
    .info("The default URI used to generate URLs in a non-HTTP context.")
    .default_null()?
    .end()
    .scalar_node("http_port")?
    .default_value(Value::from(80))?
    .end()
    .scalar_node("https_port")?
    .default_value(Value::from(443))?
    .end()
    .scalar_node("strict_requirements")?
    .info("Set to true to throw an exception when a parameter does not match the requirements.\nSet to false to disable exceptions when a parameter does not match the requirements (and return null instead).\nSet to null to disable parameter checks against requirements.\nDefaults to true in debug mode and to null otherwise.")
    .end()
    .boolean_node("utf8")?
    .resolves_at_compile_time(true)
    .default_true()?
    .end()
    .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for RouterBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        if !config::truthy(config, "enabled") {
            return Ok(());
        }

        // Read the deprecated "router.request_context.{host,scheme}" parameters before
        // routing.php sets their defaults, so that an explicit user value takes precedence.
        // They are inlined as arguments of the "router.request_context" service below: this
        // avoids both triggering their deprecation and eagerly resolving every
        // env-var-based parameter through ParameterBag::all() at runtime.
        let (host, scheme) = {
            let container = lock(container);
            let parameters = container.get_parameter_bag().all();
            let parameter = |name: &str, default: &str| match parameters.get(&Key::from(name)) {
                None | Some(Value::Null) => Value::from(default),
                Some(value) => value.clone(),
            };
            (
                parameter("router.request_context.host", "localhost"),
                parameter("router.request_context.scheme", "http"),
            )
        };

        import(configurator, "Resources/config/routing.php")?;

        let console = Classes(lock(container).class_registry()).class_exists(CONSOLE_APPLICATION);
        if console {
            import(configurator, "Resources/config/console.php")?;
        }

        load_services(&mut lock(container), config, host, scheme)
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for RouterBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(LocalizedRoutesPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;

        container.register_attribute_for_autoconfiguration(
            AsRouteLoader::CLASS,
            Arc::new(
                |definition: &Definition, _: &AttributeMetadata, _: &Reflector| {
                    definition.add_tag("routing.route_loader", PhpArray::new());
                    Ok(())
                },
            ),
        );
        container.register_attribute_for_autoconfiguration(
            AsRoutingConditionService::CLASS,
            Arc::new(
                |definition: &Definition, attribute: &AttributeMetadata, _: &Reflector| {
                    let alias = attribute_argument(&attribute.arguments, 0, "alias")
                        .cloned()
                        .unwrap_or_default();
                    let priority = attribute_argument(&attribute.arguments, 1, "priority")
                        .cloned()
                        .unwrap_or_else(|| Value::from(0));
                    definition.add_tag(
                        "routing.condition_service",
                        php_array!["alias" => alias, "priority" => priority],
                    );
                    Ok(())
                },
            ),
        );
        Ok(())
    }
}

/// Any non-empty configuration enables the router.
#[expect(clippy::unnecessary_wraps, reason = "a normalization closure")]
fn enable_a_configuration(value: Value) -> std::result::Result<Value, ConfigError> {
    let Value::Array(mut options) = value else {
        return Ok(value);
    };
    if !options.is_empty() && !config::isset(&options, "enabled") {
        options.insert("enabled", Value::Bool(true));
    }
    Ok(Value::Array(options))
}

/// `$v['enabled'] && null === $v['resource']`.
fn has_no_resource(value: &Value) -> bool {
    config::at(value, "enabled").is_truthy() && config::at(value, "resource").is_null()
}

/// The arguments and parameters that depend on the configuration.
fn load_services(
    container: &mut ContainerBuilder,
    config: &PhpArray,
    host: Value,
    scheme: Value,
) -> Result<()> {
    container
        .get_definition("router.request_context")?
        .set_argument(1, host)
        .set_argument(2, scheme);

    container.deprecate_parameter("router.request_context.scheme", "symfony/framework-bundle", "8.1", Some("Parameter \"router.request_context.scheme\" is deprecated, use \"router.request_context.base_url\" parameter or the \"framework.router.default_uri\" config option instead."))?;
    container.deprecate_parameter("router.request_context.host", "symfony/framework-bundle", "8.1", Some("Parameter \"router.request_context.host\" is deprecated, use \"router.request_context.base_url\" parameter or the \"framework.router.default_uri\" config option instead."))?;

    if config::truthy(config, "utf8") {
        container
            .get_definition("routing.loader")?
            .replace_argument(1, php_array!["utf8" => true])?;
    }

    if !Classes(container.class_registry()).will_be_available(
        "symfony/expression-language",
        EXPRESSION_LANGUAGE,
        &["symfony/framework-bundle", "symfony/routing"],
    ) {
        container.remove_definition("router.expression_language_provider");
    }

    container.set_parameter("router.resource", config::get(config, "resource").clone())?;
    container.set_parameter("router.cache_dir", "%kernel.build_dir%")?;
    let strict_requirements = match config.get(&Key::from("strict_requirements")) {
        Some(strict) => strict.clone(),
        None if container.get_parameter("kernel.debug")?.is_truthy() => Value::Bool(true),
        None => Value::Null,
    };
    let router = container.find_definition("router.default")?;
    let Value::Array(mut options) = router.argument(2)? else {
        return Err(Error::logic(
            "The options of the \"router.default\" service are no array.",
        ));
    };
    options.insert("strict_requirements", strict_requirements);
    if config::isset(config, "type") {
        options.insert("resource_type", config::get(config, "type").clone());
    }
    router.replace_argument(2, options)?;

    container.set_parameter(
        "request_listener.http_port",
        config::get(config, "http_port").clone(),
    )?;
    container.set_parameter(
        "request_listener.https_port",
        config::get(config, "https_port").clone(),
    )?;

    let default_uri = config::get(config, "default_uri");
    if !default_uri.is_null() {
        container.set_parameter("router.request_context.base_url", default_uri.clone())?;
    }
    Ok(())
}
