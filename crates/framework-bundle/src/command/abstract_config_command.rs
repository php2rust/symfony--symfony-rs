//! Port of Symfony\Bundle\FrameworkBundle\Command\AbstractConfigCommand.php:
//! what the configuration commands share (the bundle and extension
//! lists, and finding an extension by name).
//!
//! The lists are written to a `SymfonyStyle` (the commands pass their
//! error style; the `OutputInterface` branch, a plain table, is not
//! needed). An extension "has a configuration" (`instanceof
//! ConfigurationExtensionInterface` or `ConfigurationInterface`) when it
//! extends `Extension` or gives a configuration.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/AbstractConfigCommand.php

use std::collections::HashSet;
use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value::string::levenshtein;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{Key, Value};
use symfony_config::definition::ConfigurationInterface;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_dependency_injection::loader::lock;
use symfony_http_kernel::kernel::KernelInterface;

use super::build_debug_container_trait::BuildDebugContainer;
use super::di_error;

/// PHP's `\LogicException` (not the console's).
pub(crate) fn logic_exception(message: impl Into<String>) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new("LogicException", message.into(), 0))
}

/// `$extension instanceof ConfigurationExtensionInterface || $extension
/// instanceof ConfigurationInterface`.
pub(crate) fn has_configuration(extension: &dyn ExtensionInterface) -> bool {
    extension.is_extension()
        || extension
            .get_configuration(&[], &ContainerBuilder::new())
            .is_some()
}

/// `listBundles($output)` to a style.
pub fn list_bundles(output: &mut SymfonyStyle<'_>, kernel: &dyn KernelInterface) -> Result<()> {
    let title = "Available registered bundles with their extension alias if available";
    let headers = vec![Cell::from("Bundle name"), Cell::from("Extension alias")];
    let mut rows = Vec::new();

    let mut bundles: Vec<Arc<dyn BundleInterface>> =
        kernel.get_bundles().into_iter().map(|(_, b)| b).collect();
    bundles.sort_by(|a, b| a.get_name().as_bytes().cmp(b.get_name().as_bytes()));

    for bundle in &bundles {
        let extension = bundle.get_container_extension().map_err(|e| di_error(&e))?;
        let alias = extension.map_or_default(|e| e.get_alias());
        rows.push(Row::cells([
            Cell::from(bundle.get_name().as_str()),
            Cell::from(alias.as_str()),
        ]));
    }

    output.title(title)?;
    output.table(headers, rows)
}

/// `listNonBundleExtensions($output)` to a style.
pub fn list_non_bundle_extensions(
    output: &mut SymfonyStyle<'_>,
    kernel: &dyn KernelInterface,
    debug_container: &mut BuildDebugContainer,
) -> Result<()> {
    let title = "Available registered non-bundle extension aliases";
    let headers = vec![Cell::from("Extension alias")];
    let mut rows = Vec::new();

    let mut bundle_extensions = HashSet::new();
    for (_, bundle) in kernel.get_bundles() {
        if let Some(extension) = bundle.get_container_extension().map_err(|e| di_error(&e))? {
            bundle_extensions.insert(extension.class().to_owned());
        }
    }

    let container = debug_container.get_container_builder(kernel)?;
    let extensions: Vec<(String, String)> = lock(&container)
        .get_extensions()
        .iter()
        .map(|(alias, extension)| (alias.to_owned(), extension.class().to_owned()))
        .collect();

    for (alias, class) in extensions {
        if bundle_extensions.contains(&class) {
            continue;
        }
        rows.push(Row::cells([Cell::from(alias.as_str())]));
    }

    if rows.is_empty() {
        return Ok(());
    }

    output.title(title)?;
    output.table(headers, rows)
}

/// `findExtension($name)`.
pub fn find_extension(
    name: &str,
    kernel: &dyn KernelInterface,
    debug_container: &mut BuildDebugContainer,
) -> Result<Arc<dyn ExtensionInterface>> {
    let bundles = initialize_bundles(kernel, debug_container)?;
    let mut min_score = usize::MAX;
    let mut guess: Option<String> = None;

    if let Some(extension) = kernel.as_extension()
        && has_configuration(extension.as_ref())
    {
        let alias = extension.get_alias();
        if name == alias {
            return Ok(extension);
        }

        if !alias.is_empty() {
            let distance = levenshtein(name.as_bytes(), alias.as_bytes());

            if distance < min_score {
                guess = Some(alias);
                min_score = distance;
            }
        }
    }

    for bundle in &bundles {
        let bundle_name = bundle.get_name();
        if name == bundle_name {
            let Some(extension) = bundle.get_container_extension().map_err(|e| di_error(&e))?
            else {
                return Err(logic_exception(format!(
                    "Bundle \"{name}\" does not have a container extension."
                )));
            };

            return Ok(extension);
        }

        let distance = levenshtein(name.as_bytes(), bundle_name.as_bytes());

        if distance < min_score {
            guess = Some(bundle_name);
            min_score = distance;
        }
    }

    let container = debug_container.get_container_builder(kernel)?;
    let container = lock(&container);

    if container.has_extension(name) {
        return container.get_extension(name).map_err(|e| di_error(&e));
    }

    for extension in container.get_extensions().values() {
        let alias = extension.get_alias();
        let distance = levenshtein(name.as_bytes(), alias.as_bytes());

        if distance < min_score {
            guess = Some(alias);
            min_score = distance;
        }
    }

    let mut message = if name.ends_with("Bundle") {
        format!("No extension with alias \"{name}\" is enabled.")
    } else {
        format!("No extensions with configuration available for \"{name}\".")
    };

    if let Some(guess) = guess
        && min_score < 3
    {
        let _ = write!(message, "\n\nDid you mean \"{guess}\"?");
    }

    Err(ConsoleError::Logic(message))
}

/// `validateConfiguration($extension, $configuration)`: the configuration,
/// or PHP's `\LogicException` for none.
pub fn validate_configuration(
    extension: &dyn ExtensionInterface,
    configuration: Option<Box<dyn ConfigurationInterface>>,
) -> Result<Box<dyn ConfigurationInterface>> {
    configuration.ok_or_else(|| {
        logic_exception(format!(
            "The extension with alias \"{}\" does not have its getConfiguration() method setup.",
            extension.get_alias()
        ))
    })
}

/// What [`resolve_aliased_path`] gives: the extension of the alias, the
/// path below it, and the path of the aliased node.
pub type AliasedPath = (Arc<dyn ExtensionInterface>, Option<String>, String);

/// `resolveAliasedPath($extension, $path, $container)`: the extension that
/// a node of `path` is an alias of (its `alias_of` attribute), if any.
pub fn resolve_aliased_path(
    extension: &dyn ExtensionInterface,
    path: &str,
    container: &ContainerBuilder,
) -> Result<Option<AliasedPath>> {
    let Some(configuration) = extension.get_configuration(&[], container) else {
        return Ok(None);
    };

    let mut node = configuration
        .get_config_tree_builder()
        .and_then(|tree_builder| tree_builder.build_tree())
        .map_err(|e| config_error(&e))?;
    let steps: Vec<&str> = path.split('.').collect();

    for (i, step) in steps.iter().enumerate() {
        // `$node instanceof ArrayNode`
        let Ok(children) = node.get_children() else {
            return Ok(None);
        };
        let key = Key::from(*step);
        let Some((_, child)) = children.into_iter().find(|(name, _)| *name == key) else {
            return Ok(None);
        };
        node = child;

        let alias = node.get_attribute(b"alias_of", Value::Null);
        if alias.is_null() {
            continue;
        }
        let alias = super::text(&alias);
        if container.has_extension(&alias) {
            let rest = steps[i + 1..].join(".");

            return Ok(Some((
                container.get_extension(&alias).map_err(|e| di_error(&e))?,
                (!rest.is_empty()).then_some(rest),
                format!("{}.{}", extension.get_alias(), steps[..=i].join(".")),
            )));
        }
    }

    Ok(None)
}

/// `initializeBundles()`: the kernel's bundles, built again in the debug
/// container when it is not compiled.
fn initialize_bundles(
    kernel: &dyn KernelInterface,
    debug_container: &mut BuildDebugContainer,
) -> Result<Vec<Arc<dyn BundleInterface>>> {
    // Re-build bundle manually to initialize DI extensions that can be extended by other bundles in their build() method
    // as this method is not called when the container is loaded from the cache.
    let container = debug_container.get_container_builder(kernel)?;
    let mut container = lock(&container);
    let bundles: Vec<Arc<dyn BundleInterface>> =
        kernel.get_bundles().into_iter().map(|(_, b)| b).collect();

    if container.is_compiled() {
        // the bundles have already been built while compiling the container
        return Ok(bundles);
    }

    for bundle in &bundles {
        if let Some(extension) = bundle.get_container_extension().map_err(|e| di_error(&e))? {
            container.register_extension(extension);
        }
    }

    for bundle in &bundles {
        bundle.build(&mut container).map_err(|e| di_error(&e))?;
    }

    Ok(bundles)
}

/// A symfony-config error as PHP's exception.
pub(crate) fn config_error(error: &symfony_config::Error) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new(
        error.class().name(),
        String::from_utf8_lossy(error.get_message()).into_owned(),
        0,
    ))
}

/// `ConfigDebugCommand::getDocUrl($extension, $container)` and
/// `ConfigDumpReferenceCommand::getExtensionDocUrl($extension)` (with the
/// debug container): the root node's `docUrl` attribute.
pub(crate) fn get_doc_url(
    extension: &dyn ExtensionInterface,
    container: &mut ContainerBuilder,
) -> Result<Option<String>> {
    let configs = container.get_extension_config(&extension.get_alias());
    let Some(configuration) = extension.get_configuration(&configs, container) else {
        return Err(ConsoleError::Thrown(Thrown::new(
            "Error",
            "Call to a member function getConfigTreeBuilder() on null",
            0,
        )));
    };
    let node = configuration
        .get_config_tree_builder()
        .and_then(|tree_builder| tree_builder.get_root_node().get_node(true))
        .map_err(|e| config_error(&e))?;
    let url = node.get_attribute(b"docUrl", Value::Null);
    Ok((!url.is_null())
        .then(|| super::text(&url))
        .filter(|url| !url.is_empty()))
}
