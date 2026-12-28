//! What `translation:extract` and `debug:translation` share: the
//! translation and code paths of the default directories or of a bundle
//! (or a directory given in its place), the messages an extractor finds
//! and a reader loads there, and the bundle names a completion suggests.
//!
//! Upstream: none

use std::path::Path;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_console::exception::{ConsoleError, Result};
use symfony_dependency_injection::exception::to_thrown;

use super::kernel::CommandKernel;
use crate::MessageCatalogue;
use crate::extractor::{ExtractorInterface, Resource};
use crate::reader::TranslationReaderInterface;

/// A translation error, as the command throws it.
pub(super) fn translation_error(error: &crate::Error) -> ConsoleError {
    ConsoleError::Thrown(error.to_thrown())
}

/// `is_dir($path)`.
pub(super) fn is_dir(path: &str) -> bool {
    Path::new(path).is_dir()
}

/// `is_file($path)`.
fn is_file(path: &str) -> bool {
    Path::new(path).is_file()
}

/// `$dir.'/Resources/'.$modern` when that is a directory, else
/// `$dir.'/'.$legacy`.
fn bundle_dir(dir: &str, resources: &str, other: &str) -> String {
    let in_resources = format!("{dir}/Resources/{resources}");
    if is_dir(&in_resources) {
        in_resources
    } else {
        format!("{dir}/{other}")
    }
}

/// A bundle's translations directory.
pub(super) fn bundle_trans_path(dir: &str) -> String {
    bundle_dir(dir, "translations", "translations")
}

/// A bundle's templates directory.
pub(super) fn bundle_code_path(dir: &str) -> String {
    bundle_dir(dir, "views", "templates")
}

/// The paths of the `bundle` argument: the bundle's directories (and the
/// default ones), or the directory given, when no bundle has that name.
/// The bundle's name, when one has it.
pub(super) fn bundle_paths(
    kernel: &CommandKernel,
    bundle: &str,
    default_trans_path: Option<&str>,
    default_views_path: Option<&str>,
) -> Result<(Vec<String>, Vec<String>, Option<String>)> {
    match kernel.get_bundle(bundle) {
        Ok(found_bundle) => {
            let bundle_dir = found_bundle.get_path();
            let mut trans_paths = vec![bundle_trans_path(&bundle_dir)];
            let mut code_paths = vec![bundle_code_path(&bundle_dir)];
            if let Some(path) = default_trans_path.filter(|p| !p.is_empty()) {
                trans_paths.push(path.to_owned());
            }
            if let Some(path) = default_views_path.filter(|p| !p.is_empty()) {
                code_paths.push(path.to_owned());
            }
            Ok((trans_paths, code_paths, Some(found_bundle.get_name())))
        }
        Err(ConsoleError::Thrown(e)) if e.class.ends_with("InvalidArgumentException") => {
            // such a bundle does not exist, so treat the argument as path
            let trans_paths = vec![format!("{bundle}/translations")];
            let code_paths = vec![format!("{bundle}/templates")];

            if !is_dir(&trans_paths[0]) {
                return Err(ConsoleError::InvalidArgument(format!(
                    "\"{}\" is neither an enabled bundle nor a directory.",
                    trans_paths[0]
                )));
            }
            Ok((trans_paths, code_paths, None))
        }
        Err(e) => Err(e),
    }
}

/// `extractMessages()`: what the extractor finds in each path that is a
/// directory or a file.
pub(super) fn extract_messages(
    extractor: &dyn ExtractorInterface,
    locale: &str,
    paths: &[String],
) -> Result<MessageCatalogue> {
    let extracted_catalogue = MessageCatalogue::new(locale, PhpArray::new());
    for path in paths {
        if is_dir(path) || is_file(path) {
            extractor
                .extract(
                    &Resource::Path(path.as_bytes().to_vec()),
                    &extracted_catalogue,
                )
                .map_err(|e| translation_error(&e))?;
        }
    }
    Ok(extracted_catalogue)
}

/// `loadCurrentMessages()`: what the reader loads from each directory.
pub(super) fn load_current_messages(
    reader: &dyn TranslationReaderInterface,
    locale: &str,
    paths: &[String],
) -> Result<MessageCatalogue> {
    let current_catalogue = MessageCatalogue::new(locale, PhpArray::new());
    read_into(reader, &current_catalogue, paths)?;
    Ok(current_catalogue)
}

/// `$this->reader->read($path, $catalogue)` for each directory.
pub(super) fn read_into(
    reader: &dyn TranslationReaderInterface,
    catalogue: &MessageCatalogue,
    paths: &[String],
) -> Result<()> {
    for path in paths {
        if is_dir(path) {
            reader
                .read(path.as_bytes(), catalogue)
                .map_err(|e| translation_error(&e))?;
        }
    }
    Ok(())
}

/// `getRootTransPaths()`.
pub(super) fn root_trans_paths(trans_paths: &[String], default: Option<&str>) -> Vec<String> {
    let mut paths = trans_paths.to_vec();
    if let Some(path) = default.filter(|p| !p.is_empty()) {
        paths.push(path.to_owned());
    }
    paths
}

/// `getRootCodePaths($kernel)`.
pub(super) fn root_code_paths(
    code_paths: &[String],
    kernel: &CommandKernel,
    default: Option<&str>,
) -> Result<Vec<String>> {
    let mut paths = code_paths.to_vec();
    paths.push(format!("{}/src", kernel.get_project_dir()?));
    if let Some(path) = default.filter(|p| !p.is_empty()) {
        paths.push(path.to_owned());
    }
    Ok(paths)
}

/// The bundle names and extension aliases a `bundle` argument completes
/// to.
pub(super) fn bundle_names(kernel: &CommandKernel) -> Result<Vec<String>> {
    let mut bundles = Vec::new();
    for bundle in kernel.get_bundles()? {
        bundles.push(bundle.get_name());
        if let Some(extension) = bundle
            .get_container_extension()
            .map_err(|e| ConsoleError::Thrown(to_thrown(e)))?
        {
            bundles.push(extension.get_alias());
        }
    }
    Ok(bundles)
}

/// `array_filter($enabledLocales)`.
pub(super) fn filter_locales(locales: Vec<String>) -> Vec<String> {
    locales
        .into_iter()
        .filter(|l| !l.is_empty() && l != "0")
        .collect()
}
