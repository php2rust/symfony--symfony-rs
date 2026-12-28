//! Port of Symfony\Bundle\TwigBundle\DependencyInjection\TwigExtension.php:
//! the `twig` extension, which loads the service files and configures
//! the Twig environment, its loader paths, globals and cache.
//!
//! What upstream asks PHP: `ContainerBuilder::willBeAvailable()` looks
//! the class up in the container's class registry, and `file_exists()`
//! reads the file system (through symfony-finder, as PHP's stream
//! functions do). The service files are the ported ones
//! ([`crate::resources::config`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle DependencyInjection/TwigExtension.php

use std::sync::{Arc, MutexGuard};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::FileLocator;
use symfony_config::definition::ConfigurationInterface;
use symfony_config::loader::LoaderInterface;
use symfony_config::resource::FileExistenceResource;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::container_builder::will_be_available;
use symfony_dependency_injection::extension::extension_trait::with_shared;
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};
use symfony_dependency_injection::loader::{
    PhpFileLoader, SharedContainer, from_config_error, lock,
};
use symfony_dependency_injection::{
    ContainerBuilder, Error, ErrorKind, InvalidBehavior, Reference, Result,
};

use super::compiler::AttributeExtensionPass;
use super::configuration::{self, Configuration};
use crate::resources::config::{CONFIG_DIR, php_files};

/// `TwigExtension::class`.
pub const CLASS: &str = "Symfony\\Bundle\\TwigBundle\\DependencyInjection\\TwigExtension";

const ASSET_MAPPER: &str = "Symfony\\Component\\AssetMapper\\AssetMapper";
const APPLICATION: &str = "Symfony\\Component\\Console\\Application";
const FORM: &str = "Symfony\\Component\\Form\\Form";
const MAILER: &str = "Symfony\\Component\\Mailer\\Mailer";
const LOCALE_SWITCHER: &str = "Symfony\\Component\\Translation\\LocaleSwitcher";
const TRANSLATOR: &str = "Symfony\\Component\\Translation\\Translator";
const CONSTRAINT: &str = "Symfony\\Component\\Validator\\Constraint";
const AS_TWIG_FILTER: &str = "Twig\\Attribute\\AsTwigFilter";
const AS_TWIG_FUNCTION: &str = "Twig\\Attribute\\AsTwigFunction";
const AS_TWIG_TEST: &str = "Twig\\Attribute\\AsTwigTest";
const EXTENSION_INTERFACE: &str = "Twig\\Extension\\ExtensionInterface";
const RUNTIME_EXTENSION_INTERFACE: &str = "Twig\\Extension\\RuntimeExtensionInterface";
const LOADER_INTERFACE: &str = "Twig\\Loader\\LoaderInterface";
const CONFIGURATION_INTERFACE: &str =
    "Symfony\\Component\\Config\\Definition\\ConfigurationInterface";

/// The Twig options `load()` passes to the environment, in the
/// configuration's order (`array_intersect_key()`).
const ENVIRONMENT_OPTIONS: &[&str] = &[
    "debug",
    "charset",
    "strict_variables",
    "autoescape",
    "cache",
    "auto_reload",
    "optimizations",
];

/// `class TwigExtension extends Extension`.
#[derive(Debug)]
pub struct TwigExtension {
    base: Extension,
}

impl Default for TwigExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl TwigExtension {
    /// `new TwigExtension()`.
    pub fn new() -> Self {
        Self {
            base: Extension::new(CLASS),
        }
    }

    /// The `Extension` base.
    pub const fn base(&self) -> &Extension {
        &self.base
    }

    /// `load()` on the shared container.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn load_shared(&self, configs: &[Value], shared: &SharedContainer) -> Result<()> {
        let ctx = Ctx::new(shared);
        let classes = ctx.classes.clone();
        // $container::willBeAvailable($package, $class, ['symfony/twig-bundle'])
        let available = |package: &str, class: &str| {
            will_be_available(&classes, package, class, &["symfony/twig-bundle"])
        };

        ctx.load("twig.php")?;

        // the enabled locales come from a bundle this one does not require
        {
            let c = ctx.c();
            if !c.has_parameter("kernel.enabled_locales") {
                c.get_definition("twig.app_variable")?
                    .remove_method_call("setEnabledLocales");
            }
        }

        if available("symfony/form", FORM) {
            ctx.load("form.php")?;
        }

        if available("symfony/console", APPLICATION) {
            ctx.load("console.php")?;
        }

        if !available("symfony/translation", TRANSLATOR) {
            ctx.c().remove_definition("twig.translation.extractor");
        }

        if available("symfony/validator", CONSTRAINT) {
            ctx.load("validator.php")?;
        }

        let configs = wrap_keyed_globals(configs);

        let configuration = self
            .base
            .get_configuration(&mut ctx.c(), || Box::new(Configuration::new()))?
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "Symfony\\Component\\DependencyInjection\\Extension\\Extension::processConfiguration(): Argument #1 ($configuration) must be of type {CONFIGURATION_INTERFACE}, null given"
                    ),
                )
            })?;

        let mut config = self.base.process_configuration(&*configuration, &configs)?;

        if available("symfony/mailer", MAILER) {
            ctx.load("mailer.php")?;

            let c = ctx.c();
            let converter = get(&config, "mailer")
                .as_array()
                .map_or(Value::Null, |m| get(m, "html_to_text_converter").clone());
            if converter.is_truthy() {
                c.get_definition("twig.mime_body_renderer")?
                    .set_argument("$converter", Reference::new(string(&converter)));
            }

            if will_be_available(
                &classes,
                "symfony/translation",
                LOCALE_SWITCHER,
                &["symfony/framework-bundle"],
            ) {
                c.get_definition("twig.mime_body_renderer")?.set_argument(
                    "$localeSwitcher",
                    Reference::with_behavior(
                        "translation.locale_switcher",
                        InvalidBehavior::Ignore,
                    ),
                );
            }
        }

        if available("symfony/asset-mapper", ASSET_MAPPER) {
            ctx.load("importmap.php")?;
        }

        let mut c = ctx.c();
        c.set_parameter("twig.form.resources", get(&config, "form_themes").clone())?;
        c.set_parameter("twig.default_path", get(&config, "default_path").clone())?;
        // the parameter bag returns paths in their escaped form, the filesystem needs the literal one
        let default_twig_path = {
            let bag = c.get_parameter_bag();
            bag.unescape_value(&bag.resolve_value(get(&config, "default_path"), &[])?)
        };

        c.get_definition("twig.runtime.escaper")?
            .replace_argument(0, get(&config, "charset").clone())?;

        let env_configurator = c.get_definition("twig.configurator.environment")?;
        let date = array(&config, "date");
        let number_format = array(&config, "number_format");
        env_configurator.replace_argument(0, get(&date, "format").clone())?;
        env_configurator.replace_argument(1, get(&date, "interval_format").clone())?;
        env_configurator.replace_argument(2, get(&date, "timezone").clone())?;
        env_configurator.replace_argument(3, get(&number_format, "decimals").clone())?;
        env_configurator.replace_argument(4, get(&number_format, "decimal_point").clone())?;
        env_configurator.replace_argument(5, get(&number_format, "thousands_separator").clone())?;

        let loader = c.get_definition("twig.loader.native_filesystem")?;

        // register user-configured paths
        let paths = array(&config, "paths");
        for (path, namespace) in paths.iter() {
            if namespace.is_truthy() {
                loader.add_method_call(
                    "addPath",
                    PhpArray::list([path.to_value(), namespace.clone()]),
                    false,
                )?;
            } else {
                loader.add_method_call("addPath", PhpArray::list([path.to_value()]), false)?;
            }
        }

        // paths are modified in ExtensionPass if forms are enabled
        c.get_definition("twig.template_iterator")?
            .replace_argument(1, Value::Array(paths))?;

        let file_name_pattern = get(&config, "file_name_pattern").clone();
        c.get_definition("twig.template_iterator")?
            .replace_argument(3, file_name_pattern.clone())?;

        if c.has_definition("twig.command.lint") {
            c.get_definition("twig.command.lint")?.replace_argument(
                1,
                if file_name_pattern.is_truthy() {
                    file_name_pattern
                } else {
                    Value::Array(PhpArray::list([Value::from("*.twig")]))
                },
            )?;
        }

        // the directories below are known to exist, false tells the loader not to check them again on each request
        for (name, paths) in bundle_template_paths(&mut c, &config)? {
            let namespace = normalize_bundle_name(&name);
            for path in &paths {
                loader.add_method_call(
                    "addPath",
                    PhpArray::list([path.clone(), Value::from(namespace), Value::Bool(false)]),
                    false,
                )?;
            }

            if let Some(path) = paths.last() {
                // the last path must be the bundle views directory
                loader.add_method_call(
                    "addPath",
                    PhpArray::list([
                        path.clone(),
                        Value::from(format!("!{namespace}")),
                        Value::Bool(false),
                    ]),
                    false,
                )?;
            }
        }

        let default_twig_path = string(&default_twig_path);
        if symfony_finder::fs::file_exists(default_twig_path.as_bytes()) {
            let escaped = c
                .get_parameter_bag()
                .escape_value(&Value::from(default_twig_path.as_str()));
            loader.add_method_call(
                "addPath",
                PhpArray::list([escaped, Value::from("__main__"), Value::Bool(false)]),
                false,
            )?;
        }
        c.add_resource(Arc::new(FileExistenceResource::new(
            default_twig_path.as_bytes(),
        )));

        let globals = get(&config, "globals").clone();
        if globals.is_truthy() {
            let twig = c.get_definition("twig")?;
            for (key, global) in globals.as_array().into_iter().flat_map(PhpArray::iter) {
                let global = global.as_array().cloned().unwrap_or_default();
                let is_service = matches!(
                    get(&global, "type"),
                    Value::String(t) if t.as_bytes() == b"service"
                );
                let value = if is_service {
                    Value::from(Reference::new(string(get(&global, "id"))))
                } else {
                    get(&global, "value").clone()
                };
                twig.add_method_call("addGlobal", PhpArray::list([key.to_value(), value]), false)?;
            }
        }

        if matches!(get(&config, "cache"), Value::Bool(true)) {
            let auto_reload_or_default = {
                let auto_reload = get(&config, "auto_reload");
                let value = if auto_reload.is_null() {
                    get(&config, "debug")
                } else {
                    auto_reload
                };
                c.get_parameter_bag().resolve_value(value, &[])?
            };
            let build_dir = c.get_parameter("kernel.build_dir")?;
            let cache_dir = c.get_parameter("kernel.cache_dir")?;

            if auto_reload_or_default.is_truthy() || cache_dir.identical(&build_dir) {
                config.insert("cache", Value::from("%kernel.cache_dir%/twig"));
            }
        }

        match get(&config, "cache") {
            Value::Bool(true) => {
                config.insert(
                    "cache",
                    Value::from(Reference::new("twig.template_cache.chain")),
                );
            }
            cache => {
                let disabled = matches!(cache, Value::Bool(false));
                c.remove_definition("twig.template_cache.chain");
                c.remove_definition("twig.template_cache.runtime_cache");
                c.remove_definition("twig.template_cache.readonly_cache");
                c.remove_definition("twig.template_cache.warmup_cache");

                if disabled {
                    c.remove_definition("twig.template_cache_warmer");
                } else {
                    c.get_definition("twig.template_cache_warmer")?
                        .replace_argument(2, Value::Null)?;
                }
            }
        }

        let autoescape_service = get(&config, "autoescape_service").clone();
        let autoescape = if autoescape_service.is_null() {
            Value::from("name")
        } else {
            let method = get(&config, "autoescape_service_method");
            Value::Array(PhpArray::list([
                Value::from(Reference::new(string(&autoescape_service))),
                if method.is_null() {
                    Value::from("__invoke")
                } else {
                    method.clone()
                },
            ]))
        };
        config.insert("autoescape", autoescape);

        let mut options = PhpArray::new();
        for (key, value) in config.iter() {
            if let Key::Str(name) = key
                && ENVIRONMENT_OPTIONS
                    .iter()
                    .any(|o| o.as_bytes() == name.as_bytes())
            {
                options.insert(key.clone(), value.clone());
            }
        }
        c.get_definition("twig")?
            .replace_argument(1, Value::Array(options))?;

        c.register_for_autoconfiguration(EXTENSION_INTERFACE)
            .add_tag("twig.extension", PhpArray::new());
        c.register_for_autoconfiguration(LOADER_INTERFACE)
            .add_tag("twig.loader", PhpArray::new());
        c.register_for_autoconfiguration(RUNTIME_EXTENSION_INTERFACE)
            .add_tag("twig.runtime", PhpArray::new());

        for attribute in [AS_TWIG_FILTER, AS_TWIG_FUNCTION, AS_TWIG_TEST] {
            let (configurator, reflector) = AttributeExtensionPass::configurator(classes.clone());
            c.register_attribute_for_autoconfiguration_with_reflector(
                attribute,
                configurator,
                reflector,
            );
        }

        Ok(())
    }
}

/// The `foreach ($configs ...)` before processing: a global given as an
/// array with a `key` becomes `['key' => $name, 'value' => $value]`, so
/// that `useAttributeAsKey('key')` keeps it as a value.
fn wrap_keyed_globals(configs: &[Value]) -> Vec<Value> {
    let mut configs = configs.to_vec();
    for config in &mut configs {
        let Value::Array(config) = config else {
            continue;
        };
        let Some(Value::Array(globals)) = config.get_mut(&Key::from("globals")) else {
            continue;
        };
        let wrapped: Vec<(Key, Value)> = globals
            .iter()
            .filter(|(_, value)| value.as_array().is_some_and(|v| !get(v, "key").is_null()))
            .map(|(name, value)| {
                let mut global = PhpArray::new();
                global.insert("key", name.to_value());
                global.insert("value", value.clone());
                (name.clone(), Value::Array(global))
            })
            .collect();
        for (name, global) in wrapped {
            globals.insert(name, global);
        }
    }
    configs
}

/// `getBundleTemplatePaths($container, $config)`: for each bundle, the
/// override directory under the default path and the bundle's own views
/// directory, those that exist, escaped for the parameter bag.
fn bundle_template_paths(
    c: &mut ContainerBuilder,
    config: &PhpArray,
) -> Result<Vec<(String, Vec<Value>)>> {
    let mut bundle_hierarchy: Vec<(String, Vec<Value>)> = Vec::new();
    let default_path = {
        let bag = c.get_parameter_bag();
        string(&bag.unescape_value(&bag.resolve_value(get(config, "default_path"), &[])?))
    };

    let bundles = c.get_parameter("kernel.bundles_metadata")?;
    for (name, bundle) in bundles.as_array().into_iter().flat_map(PhpArray::iter) {
        let name = String::from_utf8_lossy(&name.bytes()).into_owned();
        let bundle_path = string(
            &c.get_parameter_bag()
                .unescape_value(bundle.as_array().map_or(&Value::Null, |b| get(b, "path"))),
        );
        let default_override_bundle_path = format!("{default_path}/bundles/{name}");

        let mut found = Vec::new();
        if symfony_finder::fs::file_exists(default_override_bundle_path.as_bytes()) {
            found.push(
                c.get_parameter_bag()
                    .escape_value(&Value::from(default_override_bundle_path.as_str())),
            );
        }
        c.add_resource(Arc::new(FileExistenceResource::new(
            default_override_bundle_path.as_bytes(),
        )));

        let views = format!("{bundle_path}/Resources/views");
        let templates = format!("{bundle_path}/templates");
        let dir = if symfony_finder::fs::file_exists(views.as_bytes()) {
            Some(views)
        } else if symfony_finder::fs::file_exists(templates.as_bytes()) {
            Some(templates.clone())
        } else {
            None
        };
        if let Some(dir) = &dir {
            found.push(
                c.get_parameter_bag()
                    .escape_value(&Value::from(dir.as_str())),
            );
        }
        let dir = dir.unwrap_or(templates);
        c.add_resource(Arc::new(FileExistenceResource::new(dir.as_bytes())));

        if !found.is_empty() {
            match bundle_hierarchy.iter_mut().find(|(n, _)| *n == name) {
                Some((_, paths)) => paths.extend(found),
                None => bundle_hierarchy.push((name, found)),
            }
        }
    }

    Ok(bundle_hierarchy)
}

/// `normalizeBundleName($name)`: without a `Bundle` suffix.
fn normalize_bundle_name(name: &str) -> &str {
    name.strip_suffix("Bundle").unwrap_or(name)
}

/// `$array[$key]` (`null` when it is missing).
fn get<'a>(array: &'a PhpArray, key: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    array.get(&Key::from(key)).unwrap_or(&NULL)
}

/// `$array[$key]` as an array (empty when it is not one).
fn array(array: &PhpArray, key: &str) -> PhpArray {
    get(array, key).as_array().cloned().unwrap_or_default()
}

/// `(string) $value`.
fn string(value: &Value) -> String {
    value
        .to_php_string_or_stringable()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// The container and the `PhpFileLoader` of `Resources/config`.
struct Ctx {
    shared: SharedContainer,
    classes: Arc<ClassRegistry>,
    loader: Arc<PhpFileLoader>,
}

impl Ctx {
    /// `new PhpFileLoader($container, new FileLocator(__DIR__.'/../Resources/config'))`.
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
}

impl ExtensionInterface for TwigExtension {
    fn class(&self) -> &str {
        CLASS
    }

    /// `load($configs, $container)`.
    fn load(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        with_shared(container, |shared| self.load_shared(configs, shared))
    }

    /// `getAlias()`: "twig", by the naming convention.
    fn get_alias(&self) -> String {
        "twig".to_owned()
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
        Some(configuration::CLASS.to_owned())
    }

    /// `getConfiguration($config, $container)`: the bundle's
    /// [`Configuration`], whose constructor needs no argument.
    fn get_configuration(
        &self,
        _config: &[Value],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(Configuration::new()))
    }
}
