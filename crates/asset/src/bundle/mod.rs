//! Port of `AssetBundle.php`: the services that generate versioned asset URLs
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset AssetBundle.php

mod assets;
mod assets_context_pass;
pub mod services;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ExprType;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{BundleFiles, config, import, tree};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

pub use self::assets_context_pass::AssetsContextPass;
use crate::service_object::PACKAGE_INTERFACE;

/// `AssetBundle::class`.
pub const ASSET_BUNDLE: &str = "Symfony\\Component\\Asset\\AssetBundle";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/asset",
    class_file: "AssetBundle.php",
    configs: &[("Resources/config/assets.php", assets::configure)],
};

/// `class AssetBundle extends AbstractBundle`: the subclass's methods;
/// [`AssetBundle::bundle`] is `new AssetBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AssetBundle;

impl AssetBundle {
    /// `new AssetBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(ASSET_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for AssetBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
        .root_node()
    .can_be_disabled(None)?
    .children()
    .boolean_node("strict_mode")?
    .resolves_at_compile_time(true)
    .info("Throw an exception if an entry is missing from the manifest.json.")
    .default_false()?
    .end()
    .scalar_node("version_strategy")?
    .resolves_at_compile_time(true)
    .default_null()?
    .end()
    .scalar_node("version")?
    .default_null()?
    .end()
    .scalar_node("version_format")?
    .default_value(Value::from("%%s?%%s"))?
    .end()
    .scalar_node("json_manifest_path")?
    .default_null()?
    .end()
    .scalar_node("base_path")?
    .default_value(Value::from(""))?
    .end()
    .array_node("base_urls", Some("base_url"))?
    .requires_at_least_one_element()
    .accept_and_wrap(&[ExprType::String], None)?
    .prototype("scalar")?
    .end()
    .end()
    .end()
    .validate()
    .if_true_with(|v| tree::isset(v, "version_strategy") && tree::isset(v, "version"))
    .then_invalid("You cannot use both \"version_strategy\" and \"version\" at the same time under \"assets\".")
    .end()?
    .validate()
    .if_true_with(|v| tree::isset(v, "version_strategy") && tree::isset(v, "json_manifest_path"))
    .then_invalid("You cannot use both \"version_strategy\" and \"json_manifest_path\" at the same time under \"assets\".")
    .end()?
    .validate()
    .if_true_with(|v| tree::isset(v, "version") && tree::isset(v, "json_manifest_path"))
    .then_invalid("You cannot use both \"version\" and \"json_manifest_path\" at the same time under \"assets\".")
    .end()?
    .children()
    .array_node("packages", Some("package"))?
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .array_prototype()?
    .children()
    .boolean_node("strict_mode")?
    .resolves_at_compile_time(true)
    .info("Throw an exception if an entry is missing from the manifest.json.")
    .default_false()?
    .end()
    .scalar_node("version_strategy")?
    .resolves_at_compile_time(true)
    .default_null()?
    .end()
    .scalar_node("version")?
    .before_normalization()
    .if_string()
    .then(|v| Ok(if matches!(&v, Value::String(s) if s.as_bytes().is_empty()) { Value::Null } else { v }))
    .end()?
    .end()
    .scalar_node("version_format")?
    .default_null()?
    .end()
    .scalar_node("json_manifest_path")?
    .default_null()?
    .end()
    .scalar_node("base_path")?
    .default_value(Value::from(""))?
    .end()
    .array_node("base_urls", Some("base_url"))?
    .requires_at_least_one_element()
    .accept_and_wrap(&[ExprType::String], None)?
    .prototype("scalar")?
    .end()
    .end()
    .end()
    .validate()
    .if_true_with(|v| tree::isset(v, "version_strategy") && tree::isset(v, "version"))
    .then_invalid("You cannot use both \"version_strategy\" and \"version\" at the same time under \"assets\" packages.")
    .end()?
    .validate()
    .if_true_with(|v| tree::isset(v, "version_strategy") && tree::isset(v, "json_manifest_path"))
    .then_invalid("You cannot use both \"version_strategy\" and \"json_manifest_path\" at the same time under \"assets\" packages.")
    .end()?
    .validate()
    .if_true_with(|v| tree::isset(v, "version") && tree::isset(v, "json_manifest_path"))
    .then_invalid("You cannot use both \"version\" and \"json_manifest_path\" at the same time under \"assets\" packages.")
    .end()?
    .end()
    .end()
    .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for AssetBundle {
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

        import(configurator, "Resources/config/assets.php")?;

        let mut c = lock(container);
        c.register_for_autoconfiguration(PACKAGE_INTERFACE)
            .add_tag("assets.package", PhpArray::new());

        let version_format = config::opt_string(config, "version_format");
        let default_version = if config::truthy(config, "version_strategy") {
            Reference::new(config::string(config::get(config, "version_strategy")))
        } else {
            create_version(
                &mut c,
                config::opt_string(config, "version").as_deref(),
                version_format.as_deref(),
                config::opt_string(config, "json_manifest_path").as_deref(),
                "_default",
                config::truthy(config, "strict_mode"),
            )?
        };

        let base_path = config::opt_string(config, "base_path");
        let base_urls = config::array(config, "base_urls");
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

        for (name, package) in config::array(config, "packages").iter() {
            let name = config::key(name);
            let Some(package) = package.as_array() else {
                continue;
            };
            let version = if config::isset(package, "version_strategy") {
                Reference::new(config::string(config::get(package, "version_strategy")))
            } else if !package.contains_key(&Key::from("version"))
                && !config::isset(package, "json_manifest_path")
            {
                // if neither version nor json_manifest_path are specified, use the default
                default_version.clone()
            } else {
                // let format fallback to main version_format
                let format = if config::truthy(package, "version_format") {
                    config::opt_string(package, "version_format")
                } else {
                    version_format.clone()
                };
                create_version(
                    &mut c,
                    config::opt_string(package, "version").as_deref(),
                    format.as_deref(),
                    config::opt_string(package, "json_manifest_path").as_deref(),
                    &name,
                    config::truthy(package, "strict_mode"),
                )?
            };

            let package_definition = create_package_definition(
                config::opt_string(package, "base_path").as_deref(),
                &config::array(package, "base_urls"),
                version,
            )?;
            package_definition.add_tag("assets.package", php_array!["package" => name.as_str()]);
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

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for AssetBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(AssetsContextPass),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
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
        return Err(config::php_logic(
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
