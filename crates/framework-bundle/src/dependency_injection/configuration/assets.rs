//! Port of `Configuration::addAssetsSection()` and
//! `addAssetMapperSection()` (symfony/framework-bundle).
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Configuration.php

use php_value::{PhpArray, Value};
use symfony_config::Error;
use symfony_config::definition::builder::{ArrayNodeDefinition, ExprType};

use super::php::{assoc, get, isset, offset, strings, text};
use super::{Env, Root, toggle};

/// The three "cannot use both" checks of `assets` and of its packages.
fn exclusive_versions<P: Clone>(node: &ArrayNodeDefinition<P>, under: &str) -> Result<(), Error> {
    for (a, b) in [
        ("version_strategy", "version"),
        ("version_strategy", "json_manifest_path"),
        ("version", "json_manifest_path"),
    ] {
        node.validate()
            .if_true_with(move |v| isset(v, a) && isset(v, b))
            .then_invalid(format!(
                "You cannot use both \"{a}\" and \"{b}\" at the same time under {under}."
            ))
            .end()?;
    }
    Ok(())
}

pub(super) fn add_assets_section(root: &Root, env: &Env) -> Result<(), Error> {
    let assets = root.children().array_node("assets", None)?;
    assets.info("Assets configuration");
    toggle(
        &assets,
        env.enable_if_standalone("symfony/asset", "Symfony\\Component\\Asset\\Package"),
    )?;
    assets
        .children()
        .boolean_node("strict_mode")?
        .info("Throw an exception if an entry is missing from the manifest.json.")
        .default_false()?
        .end()
        .scalar_node("version_strategy")?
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
        .end();
    exclusive_versions(&assets, "\"assets\"")?;

    let package = assets
        .children()
        .array_node("packages", Some("package"))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .array_prototype()?;
    package
        .children()
        .boolean_node("strict_mode")?
        .info("Throw an exception if an entry is missing from the manifest.json.")
        .default_false()?
        .end()
        .scalar_node("version_strategy")?
        .default_null()?
        .end()
        .scalar_node("version")?
        .before_normalization()
        .if_string()
        .then(|v| {
            Ok(
                if v.as_string().is_some_and(php_value::PhpString::is_empty) {
                    Value::Null
                } else {
                    v
                },
            )
        })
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
        .end();
    exclusive_versions(&package, "\"assets\" packages")?;
    Ok(())
}

/// The asset mapper's `paths`: `"dir" => "namespace"`, from a list of
/// directories or of `{value, namespace}`.
fn normalize_paths(v: Value) -> Result<Value, Error> {
    let Value::Array(items) = v else {
        return Ok(v);
    };
    let mut result = PhpArray::new();
    for (key, item) in items.iter() {
        // "dir" => "namespace"
        if matches!(key, php_value::Key::Str(_)) {
            result.insert(key.clone(), item.clone());
            continue;
        }
        if let Value::Array(_) = item {
            // $item = ["namespace" => "the/namespace", "value" => "the/dir"]
            let dir = get(item, "value").cloned().unwrap_or_default();
            let namespace = get(item, "namespace")
                .filter(|n| !n.is_null())
                .cloned()
                .unwrap_or_else(|| Value::from(""));
            result.insert(offset(&dir)?, namespace);
        } else {
            // $item = "the/dir"
            result.insert(offset(item)?, Value::from(""));
        }
    }
    Ok(Value::Array(result))
}

#[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
pub(super) fn add_asset_mapper_section(root: &Root, env: &Env) -> Result<(), Error> {
    let node = root.children().array_node("asset_mapper", None)?;
    node.info("Asset Mapper configuration");
    toggle(
        &node,
        env.enable_if_standalone(
            "symfony/asset-mapper",
            "Symfony\\Component\\AssetMapper\\AssetMapper",
        ),
    )?;
    let compressor = "Symfony\\Component\\AssetMapper\\Compressor\\CompressorInterface";
    let default_extensions = if env.exists(compressor) {
        env.constant(compressor, "DEFAULT_EXTENSIONS")
            .unwrap_or_default()
    } else {
        Value::Array(PhpArray::new())
    };
    node.children()
        // add array node called "paths" that will be an array of strings
        .array_node("paths", Some("path"))?
        .info("Directories that hold assets that should be in the mapper. Can be a simple array of an array of [\"path/to/assets\": \"namespace\"].")
        .example(strings(&["assets/"]))?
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
        .info("Array of glob patterns of asset file paths that should not be in the asset mapper.")
        .prototype("scalar")?
        .end()
        .example(strings(&["*/assets/build/*", "*/*_.scss"]))?
        .end()
        // boolean called defaulting to true
        .boolean_node("exclude_dotfiles")?
        .info("If true, any files starting with \".\" will be excluded from the asset mapper.")
        .default_true()?
        .end()
        .boolean_node("server")?
        .info("If true, a \"dev server\" will return the assets from the public directory (true in \"debug\" mode only by default).")
        .default_value(Value::Bool(env.debug))?
        .end()
        .scalar_node("public_prefix")?
        .info("The public path where the assets will be written to (and served from when \"server\" is true).")
        .default_value(Value::from("/assets/"))?
        .end()
        .enum_node("missing_import_mode")?
        .values(vec![
            Value::from("strict"),
            Value::from("warn"),
            Value::from("ignore"),
        ])?
        .info("Behavior if an asset cannot be found when imported from JavaScript or CSS files - e.g. \"import './non-existent.js'\". \"strict\" means an exception is thrown, \"warn\" means a warning is logged, \"ignore\" means the import is left as-is.")
        .default_value(Value::from("warn"))?
        .end()
        .array_node("extensions", Some("extension"))?
        .info("Key-value pair of file extensions set to their mime type.")
        .normalize_keys(false)
        .use_attribute_as_key("extension", true)
        .example(Value::Array(assoc([(".zip", Value::from("application/zip"))])))?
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
        .array_node("importmap_script_attributes", Some("importmap_script_attribute"))?
        .info("Key-value pair of attributes to add to script tags output for the importmap.")
        .normalize_keys(false)
        .use_attribute_as_key("key", true)
        .example(Value::Array(assoc([("data-turbo-track", Value::from("reload"))])))?
        .prototype("scalar")?
        .end()
        .end()
        .scalar_node("vendor_dir")?
        .info("The directory to store JavaScript vendors.")
        .default_value(Value::from("%kernel.project_dir%/assets/vendor"))?
        .end()
        .array_node("precompress", None)?
        .info("Precompress assets with Brotli, Zstandard and gzip.")
        .can_be_enabled(None)?
        .children()
        .array_node("formats", Some("format"))?
        .info("Array of formats to enable. \"brotli\", \"zstandard\" and \"gzip\" are supported. Defaults to all formats supported by the system. The entire list must be provided.")
        .prototype("scalar")?
        .end()
        .perform_no_deep_merging()
        .validate()
        .if_true_with(|v| {
            // array_diff($v, ['brotli', 'zstandard', 'gzip'])
            let formats = super::php::array_argument("array_diff", v)?;
            Ok::<_, Error>(formats.values().any(|f| {
                let f = text(f);
                ![b"brotli".as_slice(), b"zstandard", b"gzip"].contains(&f.as_slice())
            }))
        })
        .then_invalid("Unsupported format: \"brotli\", \"zstandard\" and \"gzip\" are supported.")
        .end()?
        .end()
        .array_node("extensions", Some("extension"))?
        .info("Array of extensions to compress. The entire list must be provided, no merging occurs.")
        .prototype("scalar")?
        .end()
        .perform_no_deep_merging()
        .default_value(default_extensions)?
        .end()
        .end()
        .end()
        .end()
        .end();
    Ok(())
}
