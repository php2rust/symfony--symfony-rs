//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\asset_mapper.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/asset_mapper.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, service_closure, tagged_iterator,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("asset_mapper"),
            Some("Symfony\\Component\\AssetMapper\\AssetMapper"),
        )?
        .args(php_array![
            service("asset_mapper.repository"),
            service("asset_mapper.mapped_asset_factory"),
            service("asset_mapper.compiled_asset_mapper_config_reader"),
        ])?;
    services.alias(
        "Symfony\\Component\\AssetMapper\\AssetMapperInterface",
        "asset_mapper",
    )?;
    services.alias("asset_mapper.http_client", "http_client")?;
    services
        .set(
            Some("asset_mapper.mapped_asset_factory"),
            Some("Symfony\\Component\\AssetMapper\\Factory\\MappedAssetFactory"),
        )?
        .args(php_array![
            service("asset_mapper.public_assets_path_resolver"),
            service("asset_mapper_compiler"),
            abstract_arg("vendor directory"),
        ])?;
    services
        .set(
            Some("asset_mapper.cached_mapped_asset_factory"),
            Some("Symfony\\Component\\AssetMapper\\Factory\\CachedMappedAssetFactory"),
        )?
        .args(php_array![
            service(".inner"),
            "%kernel.cache_dir%/asset_mapper",
            param("kernel.debug"),
        ])?
        .decorate(
            Some("asset_mapper.mapped_asset_factory"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_invalid" => "ignore"],
        )?;
    services
        .set(
            Some("asset_mapper.repository"),
            Some("Symfony\\Component\\AssetMapper\\AssetMapperRepository"),
        )?
        .args(php_array![
            abstract_arg("array of asset mapper paths"),
            param("kernel.project_dir"),
            abstract_arg("array of excluded path patterns"),
            abstract_arg("exclude dot files"),
            param("kernel.debug"),
        ])?;
    services
        .set(
            Some("asset_mapper.public_assets_path_resolver"),
            Some("Symfony\\Component\\AssetMapper\\Path\\PublicAssetsPathResolver"),
        )?
        .args(php_array![abstract_arg("asset public prefix")])?;
    services
        .set(
            Some("asset_mapper.local_public_assets_filesystem"),
            Some("Symfony\\Component\\AssetMapper\\Path\\LocalPublicAssetsFilesystem"),
        )?
        .args(php_array![abstract_arg("public directory")])?;
    services
        .set(
            Some("asset_mapper.compiled_asset_mapper_config_reader"),
            Some("Symfony\\Component\\AssetMapper\\CompiledAssetMapperConfigReader"),
        )?
        .args(php_array![abstract_arg("public assets directory")])?;
    services
        .set(
            Some("asset_mapper.asset_package"),
            Some("Symfony\\Component\\AssetMapper\\MapperAwareAssetPackage"),
        )?
        .decorate(
            Some("assets._default_package"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service(".inner"),
            service("asset_mapper"),
            service("request_stack"),
            abstract_arg("dev server public prefix"),
            service("assets._default_package_without_version").null_on_invalid(),
            abstract_arg("asset public prefix"),
        ])?;
    services
        .set(
            Some("asset_mapper.dev_server_subscriber"),
            Some("Symfony\\Component\\AssetMapper\\AssetMapperDevServerSubscriber"),
        )?
        .args(php_array![
            service("asset_mapper"),
            abstract_arg("asset public prefix"),
            abstract_arg("extensions map"),
            service("cache.asset_mapper"),
            service("profiler").null_on_invalid(),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.command.compile"),
            Some("Symfony\\Component\\AssetMapper\\Command\\AssetMapperCompileCommand"),
        )?
        .args(php_array![
            service("asset_mapper.compiled_asset_mapper_config_reader"),
            service("asset_mapper"),
            service("asset_mapper.importmap.generator"),
            service("asset_mapper.local_public_assets_filesystem"),
            param("kernel.project_dir"),
            param("kernel.debug"),
            service("event_dispatcher").null_on_invalid(),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.command.debug"),
            Some("Symfony\\Component\\AssetMapper\\Command\\DebugAssetMapperCommand"),
        )?
        .args(php_array![
            service("asset_mapper"),
            service("asset_mapper.repository"),
            param("kernel.project_dir"),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper_compiler"),
            Some("Symfony\\Component\\AssetMapper\\AssetMapperCompiler"),
        )?
        .args(php_array![
            tagged_iterator("asset_mapper.compiler", None, PhpArray::new(), true),
            service_closure("asset_mapper"),
        ])?;
    services
        .set(
            Some("asset_mapper.compiler.css_asset_url_compiler"),
            Some("Symfony\\Component\\AssetMapper\\Compiler\\CssAssetUrlCompiler"),
        )?
        .args(php_array![
            abstract_arg("missing import mode"),
            service("logger"),
        ])?
        .tag("asset_mapper.compiler", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "asset_mapper"])?;
    services
        .set(
            Some("asset_mapper.compiler.source_mapping_urls_compiler"),
            Some("Symfony\\Component\\AssetMapper\\Compiler\\SourceMappingUrlsCompiler"),
        )?
        .tag("asset_mapper.compiler", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.compiler.javascript_import_path_compiler"),
            Some("Symfony\\Component\\AssetMapper\\Compiler\\JavaScriptImportPathCompiler"),
        )?
        .args(php_array![
            service("asset_mapper.importmap.config_reader"),
            abstract_arg("missing import mode"),
            service("logger"),
        ])?
        .tag("asset_mapper.compiler", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "asset_mapper"])?;
    services
        .set(
            Some("asset_mapper.importmap.config_reader"),
            Some("Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapConfigReader"),
        )?
        .args(php_array![
            abstract_arg("importmap.php path"),
            service("asset_mapper.importmap.remote_package_storage"),
        ])?;
    services
        .set(
            Some("asset_mapper.importmap.manager"),
            Some("Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapManager"),
        )?
        .args(php_array![
            service("asset_mapper"),
            service("asset_mapper.importmap.config_reader"),
            service("asset_mapper.importmap.remote_package_downloader"),
            service("asset_mapper.importmap.resolver"),
        ])?;
    services.alias(
        "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapManager",
        "asset_mapper.importmap.manager",
    )?;
    services
        .set(
            Some("asset_mapper.importmap.generator"),
            Some("Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapGenerator"),
        )?
        .args(php_array![
            service("asset_mapper"),
            service("asset_mapper.compiled_asset_mapper_config_reader"),
            service("asset_mapper.importmap.config_reader"),
        ])?;
    services
        .set(
            Some("asset_mapper.importmap.remote_package_storage"),
            Some("Symfony\\Component\\AssetMapper\\ImportMap\\RemotePackageStorage"),
        )?
        .args(php_array![abstract_arg("vendor directory")])?;
    services
        .set(
            Some("asset_mapper.importmap.remote_package_downloader"),
            Some("Symfony\\Component\\AssetMapper\\ImportMap\\RemotePackageDownloader"),
        )?
        .args(php_array![
            service("asset_mapper.importmap.remote_package_storage"),
            service("asset_mapper.importmap.config_reader"),
            service("asset_mapper.importmap.resolver"),
        ])?;
    services
        .set(
            Some("asset_mapper.importmap.version_checker"),
            Some("Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapVersionChecker"),
        )?
        .args(php_array![
            service("asset_mapper.importmap.config_reader"),
            service("asset_mapper.importmap.remote_package_downloader"),
        ])?;
    services
        .set(
            Some("asset_mapper.importmap.resolver"),
            Some("Symfony\\Component\\AssetMapper\\ImportMap\\Resolver\\JsDelivrEsmResolver"),
        )?
        .args(php_array![service("asset_mapper.http_client")])?;
    services
        .set(
            Some("asset_mapper.importmap.renderer"),
            Some("Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapRenderer"),
        )?
        .args(php_array![
            service("asset_mapper.importmap.generator"),
            service("assets.packages").null_on_invalid(),
            param("kernel.charset"),
            abstract_arg("polyfill URL"),
            abstract_arg("script HTML attributes"),
            service("request_stack"),
        ])?;
    services
        .set(
            Some("asset_mapper.importmap.auditor"),
            Some("Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapAuditor"),
        )?
        .args(php_array![
            service("asset_mapper.importmap.config_reader"),
            service("asset_mapper.http_client"),
        ])?;
    services
        .set(
            Some("asset_mapper.importmap.update_checker"),
            Some("Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapUpdateChecker"),
        )?
        .args(php_array![
            service("asset_mapper.importmap.config_reader"),
            service("asset_mapper.http_client"),
        ])?;
    services
        .set(
            Some("asset_mapper.importmap.command.require"),
            Some("Symfony\\Component\\AssetMapper\\Command\\ImportMapRequireCommand"),
        )?
        .args(php_array![
            service("asset_mapper.importmap.manager"),
            service("asset_mapper.importmap.version_checker"),
            param("kernel.project_dir"),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.importmap.command.remove"),
            Some("Symfony\\Component\\AssetMapper\\Command\\ImportMapRemoveCommand"),
        )?
        .args(php_array![service("asset_mapper.importmap.manager")])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.importmap.command.update"),
            Some("Symfony\\Component\\AssetMapper\\Command\\ImportMapUpdateCommand"),
        )?
        .args(php_array![
            service("asset_mapper.importmap.manager"),
            service("asset_mapper.importmap.version_checker"),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.importmap.command.install"),
            Some("Symfony\\Component\\AssetMapper\\Command\\ImportMapInstallCommand"),
        )?
        .args(php_array![
            service("asset_mapper.importmap.remote_package_downloader"),
            param("kernel.project_dir"),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.importmap.command.audit"),
            Some("Symfony\\Component\\AssetMapper\\Command\\ImportMapAuditCommand"),
        )?
        .args(php_array![service("asset_mapper.importmap.auditor")])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.importmap.command.outdated"),
            Some("Symfony\\Component\\AssetMapper\\Command\\ImportMapOutdatedCommand"),
        )?
        .args(php_array![service("asset_mapper.importmap.update_checker")])?
        .tag("console.command", PhpArray::new())?;
    services.set(
        Some("asset_mapper.compressor.brotli"),
        Some("Symfony\\Component\\AssetMapper\\Compressor\\BrotliCompressor"),
    )?;
    services.set(
        Some("asset_mapper.compressor.zstandard"),
        Some("Symfony\\Component\\AssetMapper\\Compressor\\ZstandardCompressor"),
    )?;
    services.set(
        Some("asset_mapper.compressor.gzip"),
        Some("Symfony\\Component\\AssetMapper\\Compressor\\GzipCompressor"),
    )?;
    services
        .set(
            Some("asset_mapper.compressor"),
            Some("Symfony\\Component\\AssetMapper\\Compressor\\ChainCompressor"),
        )?
        .args(php_array![abstract_arg("compressor"), service("logger")])?;
    services.alias(
        "Symfony\\Component\\AssetMapper\\Compressor\\CompressorInterface",
        "asset_mapper.compressor",
    )?;
    services
        .set(
            Some("asset_mapper.assets.command.compress"),
            Some("Symfony\\Component\\AssetMapper\\Command\\CompressAssetsCommand"),
        )?
        .args(php_array![service("asset_mapper.compressor")])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}
