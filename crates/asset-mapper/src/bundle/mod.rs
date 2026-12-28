//! Port of `AssetMapperBundle.php`: the asset mapper services.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper AssetMapperBundle.php

mod asset_mapper_config;
mod console_config;

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ExprType;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_config::resource::FileResource;
use symfony_dependency_injection::bundle_support::{BundleFiles, Classes, config, import, tree};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::TrackContents;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{
    ContainerBuilder, Error, ErrorKind, InvalidBehavior, Reference, Result,
};
use symfony_filesystem::Filesystem;
use symfony_finder::Glob;

use crate::compressor::DEFAULT_EXTENSIONS;
use crate::dependency_injection::RemoveMissingDependenciesPass;
use crate::dependency_injection::services::ASSET_COMPILER_INTERFACE;

/// `AssetMapperBundle::class`.
pub const ASSET_MAPPER_BUNDLE: &str = "Symfony\\Component\\AssetMapper\\AssetMapperBundle";

const CONSOLE_BUNDLE: &str = "Symfony\\Component\\Console\\ConsoleBundle";
const CONSOLE_APPLICATION: &str = "Symfony\\Component\\Console\\Application";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/asset-mapper",
    class_file: "AssetMapperBundle.php",
    configs: &[
        (
            "Resources/config/asset_mapper.php",
            asset_mapper_config::configure,
        ),
        ("Resources/config/console.php", console_config::configure),
    ],
};

/// `class AssetMapperBundle extends AbstractBundle`: the subclass's methods;
/// [`AssetMapperBundle::bundle`] is `new AssetMapperBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AssetMapperBundle;

impl AssetMapperBundle {
    /// `new AssetMapperBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(ASSET_MAPPER_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![
            RequiredBundle::new(SERVICES_BUNDLE, false),
            RequiredBundle::new(CONSOLE_BUNDLE, true),
        ]
    }
}

impl ConfigurableInterface for AssetMapperBundle {
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
        .root_node()
    .can_be_disabled(None)?
    .children()
    .array_node("paths", Some("path"))?
    .info("Directories that hold assets that should be in the mapper. Can be a simple array of an array of [\"path/to/assets\": \"namespace\"].")
    .example(Value::from(php_array!["assets/"]))?
    .normalize_keys(false)
    .use_attribute_as_key("namespace", true)
    .accept_and_wrap(&[ExprType::String], None)?
    .before_normalization()
    .if_array()
    .then(normalize_paths)
    .end()?
    .prototype("scalar")?
    .end()
    .end()
    .array_node("excluded_patterns", Some("excluded_pattern"))?
    .resolves_at_compile_time(true)
    .info("Array of glob patterns of asset file paths that should not be in the asset mapper.")
    .prototype("scalar")?
    .end()
    .example(Value::from(php_array!["*/assets/build/*", "*/*_.scss"]))?
    .end()
    .boolean_node("exclude_dotfiles")?
    .info("If true, any files starting with \".\" will be excluded from the asset mapper.")
    .default_true()?
    .end()
    .boolean_node("server")?
    .info("If true, a \"dev server\" will return the assets from the public directory (true in \"debug\" mode only by default).")
    .default_value(Value::from("%kernel.debug%"))?
    .resolves_at_compile_time(true)
    .end()
    .scalar_node("public_prefix")?
    .resolves_at_compile_time(true)
    .info("The public path where the assets will be written to (and served from when \"server\" is true).")
    .default_value(Value::from("/assets/"))?
    .end()
    .scalar_node("metadata_dir")?
    .info("The directory where \"asset-map:compile\" writes manifest.json, importmap.json and entrypoint.*.json. These files are read by PHP only, so they do not need to be exposed to the browser.")
    .example(Value::from("%kernel.project_dir%/var/assets"))?
    .default_null()?
    .cannot_be_empty()?
    .end()
    .enum_node("missing_import_mode")?
    .values(vec!["strict".into(), "warn".into(), "ignore".into(), Value::Null])?
    .info("Behavior if an asset cannot be found when imported from JavaScript or CSS files - e.g. \"import './non-existent.js'\". \"strict\" means an exception is thrown, \"warn\" means a warning is logged, \"ignore\" means the import is left as-is. Defaults to \"strict\" in debug mode and to \"warn\" otherwise.")
    .default_null()?
    .end()
    .array_node("extensions", Some("extension"))?
    .info("Key-value pair of file extensions set to their mime type.")
    .normalize_keys(false)
    .use_attribute_as_key("extension", true)
    .example(Value::from(php_array![".zip" => "application/zip"]))?
    .prototype("scalar")?
    .end()
    .end()
    .scalar_node("importmap_path")?
    .info("The path of the importmap.php file.")
    .default_value(Value::from("%kernel.project_dir%/importmap.php"))?
    .end()
    .scalar_node("importmap_polyfill")?
    .info("The importmap name that will be used to load the polyfill. Set to false to disable.")
    .validate()
    .if_true()
    .then_invalid("Invalid \"importmap_polyfill\" value. Must be either an importmap name or false.")
    .end()?
    .default_value(Value::from("es-module-shims"))?
    .end()
    .enum_node("importmap_entries")?
    .info("Which entries end up in the rendered importmap: \"all\" of them, or only the ones \"reachable\" from the rendered entrypoints (their eager and lazy import chains) plus the polyfill.")
    .values(vec!["all".into(), "reachable".into()])?
    .default_value(Value::from("all"))?
    .end()
    .array_node("importmap_script_attributes", Some("importmap_script_attribute"))?
    .info("Key-value pair of attributes to add to script tags output for the importmap.")
    .normalize_keys(false)
    .use_attribute_as_key("key", true)
    .example(Value::from(php_array!["data-turbo-track" => "reload"]))?
    .prototype("scalar")?
    .end()
    .end()
    .array_node("importmap_integrity_algorithms", Some("importmap_integrity_algorithm"))?
    .info("Algorithms used to compute the integrity of the importmap resources.")
    .enum_prototype()?
    .values(vec!["sha256".into(), "sha384".into(), "sha512".into()])?
    .end()
    .default_value(Value::from(PhpArray::new()))?
    .end()
    .scalar_node("vendor_dir")?
    .info("The directory to store JavaScript vendors.")
    .default_value(Value::from("%kernel.project_dir%/assets/vendor"))?
    .end()
    .integer_node("minimum_release_age")?
    .info("Minimum age in seconds a package version must have to be considered when checking for updates (0 disables the check). Enabling it makes update checks download the full npm metadata document, which is larger than the abbreviated one.")
    .min(0)?
    .default_value(Value::from(0))?
    .end()
    .array_node("precompress", None)?
    .info("Precompress assets with Brotli, Zstandard and gzip.")
    .can_be_enabled(None)?
    .children()
    .array_node("formats", Some("format"))?
    .resolves_at_compile_time(true)
    .info("Array of formats to enable. \"brotli\", \"zstandard\" and \"gzip\" are supported. Defaults to all formats supported by the system. The entire list must be provided.")
    .prototype("scalar")?
    .end()
    .perform_no_deep_merging()
    .validate()
    .if_true_with(has_unknown_format)
    .then_invalid("Unsupported format: \"brotli\", \"zstandard\" and \"gzip\" are supported.")
    .end()?
    .end()
    .array_node("extensions", Some("extension"))?
    .info("Array of extensions to compress. The entire list must be provided, no merging occurs.")
    .prototype("scalar")?
    .end()
    .perform_no_deep_merging()
    .default_value(tree::strings(&DEFAULT_EXTENSIONS))?
    .end()
    .end()
    .end()
    .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for AssetMapperBundle {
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

        import(configurator, "Resources/config/asset_mapper.php")?;

        let console = Classes(lock(container).class_registry()).class_exists(CONSOLE_APPLICATION);
        if console {
            import(configurator, "Resources/config/console.php")?;
        }

        load_services(&mut lock(container), config)
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for AssetMapperBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(RemoveMissingDependenciesPass),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }
}

/// The `paths` as `"dir" => "namespace"`, from a list of directories or of
/// `{value, namespace}`.
fn normalize_paths(v: Value) -> std::result::Result<Value, ConfigError> {
    let Value::Array(items) = v else {
        return Ok(v);
    };
    let mut result = PhpArray::new();
    for (key, item) in items.iter() {
        // "dir" => "namespace"
        if matches!(key, Key::Str(_)) {
            result.insert(key.clone(), item.clone());
            continue;
        }
        if let Value::Array(_) = item {
            // $item = ["namespace" => "the/namespace", "value" => "the/dir"]
            let dir = tree::get(item, "value").cloned().unwrap_or_default();
            let namespace = tree::get(item, "namespace")
                .filter(|namespace| !namespace.is_null())
                .cloned()
                .unwrap_or_else(|| Value::from(""));
            result.insert(tree::offset(&dir)?, namespace);
        } else {
            // $item = "the/dir"
            result.insert(tree::offset(item)?, Value::from(""));
        }
    }
    Ok(Value::Array(result))
}

/// `array_diff($v, ['brotli', 'zstandard', 'gzip'])`.
fn has_unknown_format(v: &Value) -> std::result::Result<bool, ConfigError> {
    let formats = tree::array_argument("array_diff", v)?;
    Ok(formats.values().any(|format| {
        ![b"brotli".as_slice(), b"zstandard", b"gzip"].contains(&tree::text(format).as_slice())
    }))
}

/// The rest of `loadExtension()`: the options in the service definitions.
fn load_services(container: &mut ContainerBuilder, config: &PhpArray) -> Result<()> {
    container
        .register_for_autoconfiguration(ASSET_COMPILER_INTERFACE)
        .add_tag("asset_mapper.compiler", PhpArray::new());

    let server = container
        .get_parameter_bag()
        .resolve_value(config::get(config, "server"), &[])?
        .is_truthy();
    let debug = container.get_parameter("kernel.debug")?.is_truthy();
    let public_prefix = config::get(config, "public_prefix");

    container
        .get_definition("asset_mapper.asset_package")?
        .replace_argument(
            3,
            if server {
                public_prefix.clone()
            } else {
                Value::Null
            },
        )?
        // unlike the dev server prefix, this one is passed whether the server runs or not
        .replace_argument(5, public_prefix.clone())?;

    load_repository(container, config)?;
    load_directories(container, config)?;

    if server {
        container
            .get_definition("asset_mapper.dev_server_subscriber")?
            .set_argument(1, public_prefix.clone())
            .set_argument(2, config::get(config, "extensions").clone());
    } else {
        container.remove_definition("asset_mapper.dev_server_subscriber");
    }

    let missing_import_mode = match config::get(config, "missing_import_mode") {
        Value::Null => Value::from(if debug { "strict" } else { "warn" }),
        mode => mode.clone(),
    };
    container
        .get_definition("asset_mapper.compiler.css_asset_url_compiler")?
        .set_argument(0, missing_import_mode.clone());
    container
        .get_definition("asset_mapper.compiler.javascript_import_path_compiler")?
        .set_argument(1, missing_import_mode);

    load_import_map(container, config, server || debug)?;
    load_compressor(container, config)
}

/// The mapped paths: those of the option and the bundles' public
/// directories.
fn load_repository(container: &mut ContainerBuilder, config: &PhpArray) -> Result<()> {
    let mut paths = config::array(config, "paths");
    let bundles = container.get_parameter("kernel.bundles_metadata")?;
    for (name, bundle) in bundles.as_array().into_iter().flat_map(PhpArray::iter) {
        let path = config::string(config::at(bundle, "path"));
        let resources = format!("{path}/Resources/public");
        let public = format!("{path}/public");
        let dir = if container.file_exists(&resources, &TrackContents::Yes)? {
            resources
        } else if container.file_exists(&public, &TrackContents::Yes)? {
            public
        } else {
            continue;
        };
        // preg_replace('/bundle$/', '', strtolower($name))
        let name = config::key(name).to_ascii_lowercase();
        let name = name.strip_suffix("bundle").unwrap_or(&name);
        paths.insert(Key::from(dir), Value::from(format!("bundles/{name}")));
    }
    let excluded_path_patterns = PhpArray::list(
        config::array(config, "excluded_patterns")
            .values()
            .map(|path| {
                Value::String(Glob::to_regex(&tree::text(path), true, false, Some(b'#')).into())
            }),
    );

    container
        .get_definition("asset_mapper.repository")?
        .set_argument(0, paths)
        .set_argument(2, excluded_path_patterns)
        .set_argument(3, config::get(config, "exclude_dotfiles").clone());
    Ok(())
}

/// The public prefix, the public directory and the metadata directory.
fn load_directories(container: &mut ContainerBuilder, config: &PhpArray) -> Result<()> {
    let public_prefix = config::get(config, "public_prefix");
    container
        .get_definition("asset_mapper.public_assets_path_resolver")?
        .set_argument(0, public_prefix.clone());

    let public_directory = get_public_directory(container)?;
    // rtrim($publicDirectory.'/'.ltrim($config['public_prefix'], '/'), '/')
    let public_assets_directory = format!(
        "{public_directory}/{}",
        config::string(public_prefix).trim_start_matches('/')
    );
    let public_assets_directory = public_assets_directory.trim_end_matches('/');

    let bag = container.get_parameter_bag();
    let public_directory = bag.escape_value(&Value::from(public_directory));
    let metadata_dir = match config::get(config, "metadata_dir") {
        Value::Null => bag.escape_value(&Value::from(public_assets_directory)),
        dir => dir.clone(),
    };
    container
        .get_definition("asset_mapper.local_public_assets_filesystem")?
        .set_argument(0, public_directory);
    container
        .get_definition("asset_mapper.compiled_asset_mapper_config_reader")?
        .set_argument(0, metadata_dir);
    Ok(())
}

/// The importmap services. An import map is not expected to be compiled
/// when `dynamic`: in debug mode, or with the dev server.
fn load_import_map(
    container: &mut ContainerBuilder,
    config: &PhpArray,
    dynamic: bool,
) -> Result<()> {
    let option = |name: &str| config::get(config, name).clone();
    container
        .get_definition("asset_mapper.importmap.remote_package_storage")?
        .replace_argument(0, option("vendor_dir"))?;
    container
        .get_definition("asset_mapper.mapped_asset_factory")?
        .replace_argument(2, option("vendor_dir"))?;
    container
        .get_definition("asset_mapper.importmap.generator")?
        .replace_argument(3, option("importmap_integrity_algorithms"))?
        .set_argument(4, option("importmap_entries"))
        // without debug and without the dev server, the import map is expected to be compiled
        .set_argument(
            5,
            if dynamic {
                Value::Null
            } else {
                Reference::with_behavior("logger", InvalidBehavior::Null).into()
            },
        );
    container
        .get_definition("asset_mapper.importmap.config_reader")?
        .replace_argument(0, option("importmap_path"))?;
    container
        .get_definition("asset_mapper.importmap.renderer")?
        .replace_argument(3, option("importmap_polyfill"))?
        .replace_argument(4, option("importmap_script_attributes"))?;
    container
        .get_definition("asset_mapper.importmap.update_checker")?
        .replace_argument(3, option("minimum_release_age"))?;
    Ok(())
}

/// The compressors of `precompress`.
fn load_compressor(container: &mut ContainerBuilder, config: &PhpArray) -> Result<()> {
    let precompress = config::array(config, "precompress");
    let mut compressors = PhpArray::new();
    for format in config::array(&precompress, "formats").values() {
        let format = config::string(format);
        let reference = Reference::new(format!("asset_mapper.compressor.{format}"));
        compressors.insert(Key::from(format), reference.into());
    }
    container
        .get_definition("asset_mapper.compressor")?
        .replace_argument(
            0,
            if compressors.is_empty() {
                Value::Null
            } else {
                Value::Array(compressors)
            },
        )?;

    if config::truthy(&precompress, "enabled") {
        container
            .get_definition("asset_mapper.local_public_assets_filesystem")?
            .add_argument(Reference::new("asset_mapper.compressor"))
            .add_argument(config::get(&precompress, "extensions").clone());
    }
    Ok(())
}

/// `getPublicDirectory($container)`.
fn get_public_directory(container: &mut ContainerBuilder) -> Result<String> {
    // the parameter bag returns paths in their escaped form, the filesystem needs the literal one
    let project_dir = config::string(
        &container
            .get_parameter_bag()
            .unescape_value(&container.get_parameter("kernel.project_dir")?),
    );
    let default_public_dir = format!("{project_dir}/public");

    let composer_file_path = format!("{project_dir}/composer.json");

    if !symfony_finder::fs::file_exists(composer_file_path.as_bytes()) {
        return Ok(default_public_dir);
    }

    let resource = FileResource::new(composer_file_path.as_bytes())
        .map_err(|e| Error::invalid_argument(e.to_string()))?;
    container.add_resource(Arc::new(resource));
    let contents = Filesystem::new()
        .read_file(composer_file_path.as_bytes())
        .map_err(|e| {
            Error::new(
                ErrorKind::Other(e.class().name().to_owned()),
                String::from_utf8_lossy(e.message()).into_owned(),
            )
        })?;
    let composer_config =
        php2rs_compatibility_tools::value::json::decode_assoc(&contents, 512, false)
            .map_err(|e| Error::new(ErrorKind::Other("JsonException".to_owned()), e.message()))?;

    Ok(
        match config::at(config::at(&composer_config, "extra"), "public-dir") {
            Value::Null => default_public_dir,
            public_dir => format!("{project_dir}/{}", config::string(public_dir)),
        },
    )
}
