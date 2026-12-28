//! The service definitions of `Resources/config/console.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Resources/config/console.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, param, service};

const ASSET_MAPPER_COMPILE_COMMAND: &str =
    "Symfony\\Component\\AssetMapper\\Command\\AssetMapperCompileCommand";
const COMPRESS_ASSETS_COMMAND: &str =
    "Symfony\\Component\\AssetMapper\\Command\\CompressAssetsCommand";
const DEBUG_ASSET_MAPPER_COMMAND: &str =
    "Symfony\\Component\\AssetMapper\\Command\\DebugAssetMapperCommand";
const IMPORT_MAP_AUDIT_COMMAND: &str =
    "Symfony\\Component\\AssetMapper\\Command\\ImportMapAuditCommand";
const IMPORT_MAP_INSTALL_COMMAND: &str =
    "Symfony\\Component\\AssetMapper\\Command\\ImportMapInstallCommand";
const IMPORT_MAP_OUTDATED_COMMAND: &str =
    "Symfony\\Component\\AssetMapper\\Command\\ImportMapOutdatedCommand";
const IMPORT_MAP_REMOVE_COMMAND: &str =
    "Symfony\\Component\\AssetMapper\\Command\\ImportMapRemoveCommand";
const IMPORT_MAP_REQUIRE_COMMAND: &str =
    "Symfony\\Component\\AssetMapper\\Command\\ImportMapRequireCommand";
const IMPORT_MAP_UPDATE_COMMAND: &str =
    "Symfony\\Component\\AssetMapper\\Command\\ImportMapUpdateCommand";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("asset_mapper.command.compile"),
            Some(ASSET_MAPPER_COMPILE_COMMAND),
        )?
        .args(php_array![
            service("asset_mapper.compiled_asset_mapper_config_reader"),
            service("asset_mapper"),
            service("asset_mapper.importmap.generator"),
            service("asset_mapper.local_public_assets_filesystem"),
            param("kernel.project_dir"),
            param("kernel.debug"),
            service("event_dispatcher").null_on_invalid()
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.command.debug"),
            Some(DEBUG_ASSET_MAPPER_COMMAND),
        )?
        .args(php_array![
            service("asset_mapper"),
            service("asset_mapper.repository"),
            param("kernel.project_dir")
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.importmap.command.require"),
            Some(IMPORT_MAP_REQUIRE_COMMAND),
        )?
        .args(php_array![
            service("asset_mapper.importmap.manager"),
            service("asset_mapper.importmap.version_checker"),
            param("kernel.project_dir")
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.importmap.command.remove"),
            Some(IMPORT_MAP_REMOVE_COMMAND),
        )?
        .args(php_array![service("asset_mapper.importmap.manager")])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.importmap.command.update"),
            Some(IMPORT_MAP_UPDATE_COMMAND),
        )?
        .args(php_array![
            service("asset_mapper.importmap.manager"),
            service("asset_mapper.importmap.version_checker")
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.importmap.command.install"),
            Some(IMPORT_MAP_INSTALL_COMMAND),
        )?
        .args(php_array![
            service("asset_mapper.importmap.remote_package_downloader"),
            param("kernel.project_dir")
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.importmap.command.audit"),
            Some(IMPORT_MAP_AUDIT_COMMAND),
        )?
        .args(php_array![service("asset_mapper.importmap.auditor")])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.importmap.command.outdated"),
            Some(IMPORT_MAP_OUTDATED_COMMAND),
        )?
        .args(php_array![service("asset_mapper.importmap.update_checker")])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.assets.command.compress"),
            Some(COMPRESS_ASSETS_COMMAND),
        )?
        .args(php_array![service("asset_mapper.compressor")])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}
