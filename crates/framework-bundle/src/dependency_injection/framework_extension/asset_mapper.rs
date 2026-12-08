//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! `registerAssetMapperConfiguration()` and `getPublicDirectory()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_config::resource::FileResource;
use symfony_dependency_injection::container_builder::TrackContents;
use symfony_dependency_injection::definition::DefinitionError;
use symfony_dependency_injection::{ContainerBuilder, Error, ErrorKind, Reference, Result};
use symfony_filesystem::Filesystem;
use symfony_finder::Glob;

use super::Ctx;
use super::http::key_string;
use super::php::{array, at, get, string, truthy};

const HTTP_CLIENT_INTERFACE: &str = "Symfony\\Contracts\\HttpClient\\HttpClientInterface";

/// `registerAssetMapperConfiguration($config, $container, $loader, $assetEnabled, $httpClientEnabled)`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "mirrors the upstream PHP signature's bool parameters"
)]
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in its order"
)]
pub(super) fn register_asset_mapper_configuration(
    config: &PhpArray,
    ctx: &Ctx,
    asset_enabled: bool,
    http_client_enabled: bool,
) -> Result<()> {
    ctx.load("asset_mapper.php")?;

    let mut c = ctx.c();
    let public_prefix = get(config, "public_prefix").clone();
    let server = truthy(config, "server");
    if asset_enabled {
        c.get_definition("asset_mapper.asset_package")?
            .replace_argument(
                3,
                if server {
                    public_prefix.clone()
                } else {
                    Value::Null
                },
            )?
            .replace_argument(5, public_prefix.clone())?;
    } else {
        c.remove_definition("asset_mapper.asset_package");
    }

    if !http_client_enabled {
        c.register("asset_mapper.http_client", Some(HTTP_CLIENT_INTERFACE))?
            .add_tag("container.error", PhpArray::new())
            .add_error(DefinitionError::Text(
                "You cannot use the AssetMapper integration since the HttpClient component is not enabled. Try enabling the \"framework.http_client\" config option.".to_owned(),
            ));
    }

    let mut paths = array(config, "paths");
    let bundles = c.get_parameter("kernel.bundles_metadata")?;
    for (name, bundle) in bundles.as_array().map(PhpArray::iter).into_iter().flatten() {
        let bundle_path = string(at(bundle, "path"));
        let resources = format!("{bundle_path}/Resources/public");
        let plain = format!("{bundle_path}/public");
        let dir = if c.file_exists(&resources, &TrackContents::Yes)? {
            Some(resources)
        } else if c.file_exists(&plain, &TrackContents::Yes)? {
            Some(plain)
        } else {
            None
        };
        if let Some(dir) = dir {
            // preg_replace('/bundle$/', '', strtolower($name))
            let name = key_string(name).to_ascii_lowercase();
            let name = name.strip_suffix("bundle").unwrap_or(&name);
            paths.insert(
                Key::from(dir.as_str()),
                Value::from(format!("bundles/{name}")),
            );
        }
    }
    let mut excluded_path_patterns = PhpArray::new();
    for path in array(config, "excluded_patterns").values() {
        let regex = Glob::to_regex(string(path).as_bytes(), true, false, Some(b'#'));
        let _ = excluded_path_patterns.push(Value::String(regex.into()));
    }

    c.get_definition("asset_mapper.repository")?
        .set_argument(0, Value::Array(paths))
        .set_argument(2, Value::Array(excluded_path_patterns))
        .set_argument(3, get(config, "exclude_dotfiles").clone());

    c.get_definition("asset_mapper.public_assets_path_resolver")?
        .set_argument(0, public_prefix.clone());

    let public_directory = get_public_directory(&mut c)?;
    // rtrim($publicDirectory.'/'.ltrim($config['public_prefix'], '/'), '/')
    let public_assets_directory = format!(
        "{public_directory}/{}",
        string(&public_prefix).trim_start_matches('/')
    )
    .trim_end_matches('/')
    .to_owned();
    let escaped_public_directory = c
        .get_parameter_bag()
        .escape_value(&Value::from(public_directory.as_str()));
    c.get_definition("asset_mapper.local_public_assets_filesystem")?
        .set_argument(0, escaped_public_directory);

    let escaped_public_assets_directory = c
        .get_parameter_bag()
        .escape_value(&Value::from(public_assets_directory.as_str()));
    c.get_definition("asset_mapper.compiled_asset_mapper_config_reader")?
        .set_argument(0, escaped_public_assets_directory);

    if server {
        c.get_definition("asset_mapper.dev_server_subscriber")?
            .set_argument(1, public_prefix)
            .set_argument(2, get(config, "extensions").clone());
    } else {
        c.remove_definition("asset_mapper.dev_server_subscriber");
    }

    let missing_import_mode = get(config, "missing_import_mode").clone();
    c.get_definition("asset_mapper.compiler.css_asset_url_compiler")?
        .set_argument(0, missing_import_mode.clone());

    c.get_definition("asset_mapper.compiler.javascript_import_path_compiler")?
        .set_argument(1, missing_import_mode);

    c.get_definition("asset_mapper.importmap.remote_package_storage")?
        .replace_argument(0, get(config, "vendor_dir").clone())?;
    c.get_definition("asset_mapper.mapped_asset_factory")?
        .replace_argument(2, get(config, "vendor_dir").clone())?;

    c.get_definition("asset_mapper.importmap.config_reader")?
        .replace_argument(0, get(config, "importmap_path").clone())?;

    c.get_definition("asset_mapper.importmap.renderer")?
        .replace_argument(3, get(config, "importmap_polyfill").clone())?
        .replace_argument(4, get(config, "importmap_script_attributes").clone())?;

    let precompress = array(config, "precompress");
    let mut compressors = PhpArray::new();
    for format in array(&precompress, "formats").values() {
        let format = string(format);
        compressors.insert(
            Key::from(format.as_str()),
            Value::from(Reference::new(format!("asset_mapper.compressor.{format}"))),
        );
    }

    c.get_definition("asset_mapper.compressor")?
        .replace_argument(
            0,
            if compressors.is_empty() {
                Value::Null
            } else {
                Value::Array(compressors)
            },
        )?;

    if truthy(&precompress, "enabled") {
        c.get_definition("asset_mapper.local_public_assets_filesystem")?
            .add_argument(Reference::new("asset_mapper.compressor"))
            .add_argument(get(&precompress, "extensions").clone());
    }
    Ok(())
}

/// `getPublicDirectory($container)`.
fn get_public_directory(c: &mut ContainerBuilder) -> Result<String> {
    let project_dir = string(
        &c.get_parameter_bag()
            .unescape_value(&c.get_parameter("kernel.project_dir")?),
    );
    let default_public_dir = format!("{project_dir}/public");

    let composer_file_path = format!("{project_dir}/composer.json");

    if !symfony_finder::fs::file_exists(composer_file_path.as_bytes()) {
        return Ok(default_public_dir);
    }

    let resource = FileResource::new(composer_file_path.as_bytes())
        .map_err(|e| Error::invalid_argument(e.to_string()))?;
    c.add_resource(Arc::new(resource));
    let contents = Filesystem::new()
        .read_file(composer_file_path.as_bytes())
        .map_err(|e| {
            Error::new(
                ErrorKind::Other(e.class().name().to_owned()),
                String::from_utf8_lossy(e.message()).into_owned(),
            )
        })?;
    let composer_config = php_value::json::decode_assoc(&contents, 512, false)
        .map_err(|e| Error::new(ErrorKind::Other("JsonException".to_owned()), e.message()))?;

    let public_dir = at(at(&composer_config, "extra"), "public-dir");
    Ok(if public_dir.is_null() {
        default_public_dir
    } else {
        format!("{project_dir}/{}", string(public_dir))
    })
}
