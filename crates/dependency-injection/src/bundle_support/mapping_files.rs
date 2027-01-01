//! The mapping files of `SerializerBundle` and `ValidationBundle`:
//! `registerMappingFilesFromDir()`, `registerMappingFilesFromConfig()`
//! and the search in the bundles, which the two bundles both have.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::resource::DirectoryResource;
use symfony_finder::Finder;

use super::config;
use crate::Result;
use crate::container_builder::{ContainerBuilder, TrackContents};
use crate::exception::{Error, ErrorKind};

/// `self::MAPPING_FILE_PATTERN`.
pub const MAPPING_FILE_PATTERN: &str = "/\\.(xml|ya?ml)$/";

/// `$fileRecorder($extension, $path)`, given the container that escapes
/// the path.
pub type FileRecorder<'a> = dyn FnMut(&ContainerBuilder, &str, &str) + 'a;

/// `is_dir($bundlePath.'/Resources/config') ? ... : $bundlePath.'/config'`
/// of each bundle of `kernel.bundles_metadata`.
pub fn bundle_config_dirs(container: &ContainerBuilder) -> Result<Vec<String>> {
    let bundles = container.get_parameter("kernel.bundles_metadata")?;
    let dirs = bundles
        .as_array()
        .into_iter()
        .flat_map(PhpArray::values)
        .map(|bundle| {
            let path = config::at(bundle, "path");
            let bundle_path = config::string(&container.get_parameter_bag().unescape_value(path));
            let resources = format!("{bundle_path}/Resources/config");
            if is_dir(&resources) {
                resources
            } else {
                format!("{bundle_path}/config")
            }
        })
        .collect();
    Ok(dirs)
}

/// `$parameterBag->unescapeValue($container->getParameter('kernel.project_dir'))`.
pub fn project_dir(container: &ContainerBuilder) -> Result<String> {
    let dir = container.get_parameter("kernel.project_dir")?;
    let dir = container.get_parameter_bag().unescape_value(&dir);
    Ok(config::string(&dir))
}

/// `$container->fileExists($file)`.
pub fn file_exists(container: &mut ContainerBuilder, file: &str) -> Result<bool> {
    container.file_exists(file, &TrackContents::Yes)
}

/// `if ($container->fileExists($dir, self::MAPPING_FILE_PATTERN)) {
/// $this->registerMappingFilesFromDir($dir, $fileRecorder); }`.
pub fn from_tracked_dir(
    container: &mut ContainerBuilder,
    dir: &str,
    file_recorder: &mut FileRecorder<'_>,
) -> Result<()> {
    let pattern = TrackContents::Pattern(MAPPING_FILE_PATTERN.to_owned());
    if container.file_exists(dir, &pattern)? {
        from_dir(container, dir, file_recorder)?;
    }
    Ok(())
}

/// `registerMappingFilesFromDir($dir, $fileRecorder)`.
pub fn from_dir(
    container: &ContainerBuilder,
    dir: &str,
    file_recorder: &mut FileRecorder<'_>,
) -> Result<()> {
    let mut finder = Finder::create();
    finder.follow_links().files();
    finder.r#in(dir).map_err(|e| finder_error(&e))?;
    finder.name(MAPPING_FILE_PATTERN).sort_by_name(false);
    for file in finder.get_iterator().map_err(|e| finder_error(&e))? {
        let file = file.map_err(|e| finder_error(&e))?;
        let extension = String::from_utf8_lossy(file.get_extension()).into_owned();
        // A file inside the program (`vendor://`) has no real path.
        let pathname = file.get_pathname();
        let real_path = if symfony_finder::fs::is_url(pathname) {
            pathname.to_vec()
        } else {
            file.get_real_path().unwrap_or_default()
        };
        let real_path = String::from_utf8_lossy(&real_path).into_owned();
        file_recorder(container, &extension, &real_path);
    }
    Ok(())
}

/// `registerMappingFilesFromConfig($container, $config, $fileRecorder)`:
/// the files and directories of `$config['mapping']['paths']`.
pub fn from_config(
    container: &mut ContainerBuilder,
    config: &PhpArray,
    file_recorder: &mut FileRecorder<'_>,
) -> Result<()> {
    let mapping = config::array(config, "mapping");
    let paths = container
        .get_parameter_bag()
        .unescape_value(config::get(&mapping, "paths"));
    for path in paths.as_array().into_iter().flat_map(PhpArray::values) {
        let path = config::string(path);
        if is_dir(&path) {
            from_dir(container, &path, file_recorder)?;
            let resource =
                DirectoryResource::new(path.as_bytes(), Some(MAPPING_FILE_PATTERN.as_bytes()))
                    .map_err(|e| Error::invalid_argument(e.to_string()))?;
            container.add_resource(Arc::new(resource));
        } else if file_exists(container, &path)? {
            let Some(extension) = mapping_extension(&path) else {
                return Err(runtime(format!(
                    "Unsupported mapping type in \"{path}\", supported types are XML & Yaml."
                )));
            };
            file_recorder(container, extension, &path);
        } else {
            return Err(runtime(format!(
                "Could not open file or directory \"{path}\"."
            )));
        }
    }
    Ok(())
}

/// `$matches[1]` of `preg_match(self::MAPPING_FILE_PATTERN, $path,
/// $matches)`; `$` also matches before a last line feed.
fn mapping_extension(path: &str) -> Option<&'static str> {
    let path = path.strip_suffix('\n').unwrap_or(path);
    ["xml", "yaml", "yml"].into_iter().find(|extension| {
        path.strip_suffix(extension)
            .is_some_and(|rest| rest.ends_with('.'))
    })
}

/// `array_flip($mappedClasses)`, as the argument of a definition.
pub fn flipped(classes: impl IntoIterator<Item = String>) -> Value {
    let mut flipped = PhpArray::new();
    for (position, class) in (0_i64..).zip(classes) {
        flipped.insert(class.as_str(), Value::Int(position));
    }
    Value::Array(flipped)
}

/// `is_dir($path)`.
fn is_dir(path: &str) -> bool {
    symfony_finder::fs::is_dir(path.as_bytes())
}

/// PHP's `\RuntimeException`.
fn runtime(message: String) -> Error {
    Error::new(ErrorKind::Other("RuntimeException".to_owned()), message)
}

/// What the Finder component throws.
fn finder_error(e: &symfony_finder::Error) -> Error {
    Error::new(ErrorKind::Other(e.class().to_owned()), e.message())
}
