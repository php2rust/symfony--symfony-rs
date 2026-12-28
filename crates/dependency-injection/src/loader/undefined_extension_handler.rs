//! Port of Symfony\Component\DependencyInjection\Loader\UndefinedExtensionHandler.php:
//! the message for configuration that no registered extension loads.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/UndefinedExtensionHandler.php

use std::fmt::Write as _;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::container_builder::ContainerBuilder;
use crate::exception::{Error, Result};

/// `PACKAGES_PARAMETER`: the build parameter through which a bundle names
/// the package that provides each configuration key it knows about.
const PACKAGES_PARAMETER: &str = ".container.extension_packages";

/// `UndefinedExtensionHandler`.
pub struct UndefinedExtensionHandler;

/// `BUNDLE_EXTENSIONS`.
const BUNDLE_EXTENSIONS: [(&str, &str); 11] = [
    ("debug", "DebugBundle"),
    ("doctrine", "DoctrineBundle"),
    ("doctrine_migrations", "DoctrineMigrationsBundle"),
    ("framework", "FrameworkBundle"),
    ("maker", "MakerBundle"),
    ("monolog", "MonologBundle"),
    ("security", "SecurityBundle"),
    ("twig", "TwigBundle"),
    ("twig_component", "TwigComponentBundle"),
    ("ux_icons", "UXIconsBundle"),
    ("web_profiler", "WebProfilerBundle"),
];

impl UndefinedExtensionHandler {
    /// `addPackages($container, $packages)`: declares the package that
    /// provides each of the given configuration keys.
    pub fn add_packages(container: &mut ContainerBuilder, packages: &[(&str, &str)]) -> Result<()> {
        let mut all = Self::get_packages(container)?;
        for (extension, package) in packages {
            all.insert(*extension, Value::from(*package));
        }
        container.set_parameter(PACKAGES_PARAMETER, Value::Array(all))
    }

    /// `getPackages($container)`: package names by extension name.
    pub fn get_packages(container: &ContainerBuilder) -> Result<PhpArray> {
        if !container.has_parameter(PACKAGES_PARAMETER) {
            return Ok(PhpArray::new());
        }
        Ok(match container.get_parameter(PACKAGES_PARAMETER)? {
            Value::Array(packages) => packages,
            _ => PhpArray::new(),
        })
    }

    /// `createUndefinedAliasException($extensionName, $key, $alias,
    /// $container)`: a configuration node whose value is forwarded to an
    /// extension nobody registered.
    pub fn create_undefined_alias_exception(
        extension_name: &str,
        key: &str,
        alias: &str,
        container: &ContainerBuilder,
    ) -> Error {
        let packages = Self::get_packages(container).unwrap_or_default();
        Error::logic(format!(
            "The \"{extension_name}.{key}\" configuration is handled by the \"{alias}\" extension, which is not registered.{}",
            Self::get_package_suggestion(alias, &packages)
        ))
    }

    /// `getPackageSuggestion($extensionName, $packages)`: the package to
    /// install for a configuration key a bundle has declared.
    pub fn get_package_suggestion(extension_name: &str, packages: &PhpArray) -> String {
        packages
            .get(&Key::from_bytes(extension_name.as_bytes()))
            .and_then(Value::to_php_string)
            .map_or_default(|package| {
                format!(
                    " Try running \"composer require {}\".",
                    package.to_string_lossy()
                )
            })
    }

    /// `getErrorMessage($extensionName, $loadingFilePath,
    /// $namespaceOrAlias, $foundExtensionNamespaces, $packages)`.
    pub fn get_error_message(
        extension_name: &str,
        loading_file_path: Option<&str>,
        namespace_or_alias: &str,
        found_extension_namespaces: &[String],
        packages: &PhpArray,
    ) -> String {
        let mut message = String::new();
        if let Some((_, bundle)) = BUNDLE_EXTENSIONS
            .iter()
            .find(|(name, _)| *name == extension_name)
        {
            let _ = write!(
                message,
                "Did you forget to install or enable the {bundle}? "
            );
        }

        let _ = match loading_file_path {
            Some(path) => write!(
                message,
                "There is no extension able to load the configuration for \"{extension_name}\" (in \"{path}\"). "
            ),
            None => write!(
                message,
                "There is no extension able to load the configuration for \"{extension_name}\". "
            ),
        };

        let found = if found_extension_namespaces.is_empty() {
            "none".to_string()
        } else {
            found_extension_namespaces.join("\", \"")
        };
        let _ = write!(
            message,
            "Looked for namespace \"{namespace_or_alias}\", found \"{found}\"."
        );
        message + &Self::get_package_suggestion(extension_name, packages)
    }
}
