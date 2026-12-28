//! The service definitions of `Resources/config/asset_mapper.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Resources/config/asset_mapper.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, service_closure, tagged_iterator,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

const ASSET_MAPPER: &str = "Symfony\\Component\\AssetMapper\\AssetMapper";
const ASSET_MAPPER_COMPILER: &str = "Symfony\\Component\\AssetMapper\\AssetMapperCompiler";
const ASSET_MAPPER_DEV_SERVER_SUBSCRIBER: &str =
    "Symfony\\Component\\AssetMapper\\AssetMapperDevServerSubscriber";
const ASSET_MAPPER_INTERFACE: &str = "Symfony\\Component\\AssetMapper\\AssetMapperInterface";
const ASSET_MAPPER_REPOSITORY: &str = "Symfony\\Component\\AssetMapper\\AssetMapperRepository";
const BROTLI_COMPRESSOR: &str = "Symfony\\Component\\AssetMapper\\Compressor\\BrotliCompressor";
const CACHED_MAPPED_ASSET_FACTORY: &str =
    "Symfony\\Component\\AssetMapper\\Factory\\CachedMappedAssetFactory";
const CHAIN_COMPRESSOR: &str = "Symfony\\Component\\AssetMapper\\Compressor\\ChainCompressor";
const COMPILED_ASSET_MAPPER_CONFIG_READER: &str =
    "Symfony\\Component\\AssetMapper\\CompiledAssetMapperConfigReader";
const COMPRESSOR_INTERFACE: &str =
    "Symfony\\Component\\AssetMapper\\Compressor\\CompressorInterface";
const CSS_ASSET_URL_COMPILER: &str =
    "Symfony\\Component\\AssetMapper\\Compiler\\CssAssetUrlCompiler";
const FILESYSTEM: &str = "Symfony\\Component\\Filesystem\\Filesystem";
const GENERIC_LINK_PROVIDER: &str = "Symfony\\Component\\WebLink\\GenericLinkProvider";
const GZIP_COMPRESSOR: &str = "Symfony\\Component\\AssetMapper\\Compressor\\GzipCompressor";
const IMPORT_MAP_AUDITOR: &str = "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapAuditor";
const IMPORT_MAP_CONFIG_READER: &str =
    "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapConfigReader";
const IMPORT_MAP_GENERATOR: &str = "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapGenerator";
const IMPORT_MAP_MANAGER: &str = "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapManager";
const IMPORT_MAP_RENDERER: &str = "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapRenderer";
const IMPORT_MAP_UPDATE_CHECKER: &str =
    "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapUpdateChecker";
const IMPORT_MAP_VERSION_CHECKER: &str =
    "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapVersionChecker";
const JAVA_SCRIPT_IMPORT_PATH_COMPILER: &str =
    "Symfony\\Component\\AssetMapper\\Compiler\\JavaScriptImportPathCompiler";
const JS_DELIVR_ESM_RESOLVER: &str =
    "Symfony\\Component\\AssetMapper\\ImportMap\\Resolver\\JsDelivrEsmResolver";
const LINK: &str = "Symfony\\Component\\WebLink\\Link";
const LOCAL_PUBLIC_ASSETS_FILESYSTEM: &str =
    "Symfony\\Component\\AssetMapper\\Path\\LocalPublicAssetsFilesystem";
const MAPPED_ASSET_FACTORY: &str = "Symfony\\Component\\AssetMapper\\Factory\\MappedAssetFactory";
const MAPPER_AWARE_ASSET_PACKAGE: &str = "Symfony\\Component\\AssetMapper\\MapperAwareAssetPackage";
const PATH: &str = "Symfony\\Component\\Filesystem\\Path";
const PUBLIC_ASSETS_PATH_RESOLVER: &str =
    "Symfony\\Component\\AssetMapper\\Path\\PublicAssetsPathResolver";
const REMOTE_PACKAGE_DOWNLOADER: &str =
    "Symfony\\Component\\AssetMapper\\ImportMap\\RemotePackageDownloader";
const REMOTE_PACKAGE_STORAGE: &str =
    "Symfony\\Component\\AssetMapper\\ImportMap\\RemotePackageStorage";
const SOURCE_MAPPING_URLS_COMPILER: &str =
    "Symfony\\Component\\AssetMapper\\Compiler\\SourceMappingUrlsCompiler";
const ZSTANDARD_COMPRESSOR: &str =
    "Symfony\\Component\\AssetMapper\\Compressor\\ZstandardCompressor";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("asset_mapper"), Some(ASSET_MAPPER))?
        .args(php_array![
            service("asset_mapper.repository"),
            service("asset_mapper.mapped_asset_factory"),
            service("asset_mapper.compiled_asset_mapper_config_reader")
        ])?;
    services.alias(ASSET_MAPPER_INTERFACE, "asset_mapper")?;
    services.alias("asset_mapper.http_client", "http_client")?;
    services
        .set(
            Some("asset_mapper.mapped_asset_factory"),
            Some(MAPPED_ASSET_FACTORY),
        )?
        .args(php_array![
            service("asset_mapper.public_assets_path_resolver"),
            service("asset_mapper_compiler"),
            abstract_arg("vendor directory")
        ])?;
    services
        .set(
            Some("asset_mapper.cached_mapped_asset_factory"),
            Some(CACHED_MAPPED_ASSET_FACTORY),
        )?
        .args(php_array![
            service(".inner"),
            "%kernel.cache_dir%/asset_mapper",
            param("kernel.debug")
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
            Some(ASSET_MAPPER_REPOSITORY),
        )?
        .args(php_array![
            abstract_arg("array of asset mapper paths"),
            param("kernel.project_dir"),
            abstract_arg("array of excluded path patterns"),
            abstract_arg("exclude dot files"),
            param("kernel.debug")
        ])?;
    services
        .set(
            Some("asset_mapper.public_assets_path_resolver"),
            Some(PUBLIC_ASSETS_PATH_RESOLVER),
        )?
        .args(php_array![abstract_arg("asset public prefix")])?;
    services
        .set(
            Some("asset_mapper.local_public_assets_filesystem"),
            Some(LOCAL_PUBLIC_ASSETS_FILESYSTEM),
        )?
        .args(php_array![abstract_arg("public directory")])?;
    services
        .set(
            Some("asset_mapper.compiled_asset_mapper_config_reader"),
            Some(COMPILED_ASSET_MAPPER_CONFIG_READER),
        )?
        .args(php_array![
            abstract_arg("metadata directory"),
            param("kernel.debug"),
            service("cache.asset_mapper").null_on_invalid()
        ])?
        .tag("container.preload", php_array!["class" => FILESYSTEM])?
        .tag("container.preload", php_array!["class" => PATH])?;
    services
        .set(
            Some("asset_mapper.asset_package"),
            Some(MAPPER_AWARE_ASSET_PACKAGE),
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
            abstract_arg("asset public prefix")
        ])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "assets._default_package"],
        )?;
    services
        .set(Some("cache.asset_mapper"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?;
    services
        .set(
            Some("asset_mapper.dev_server_subscriber"),
            Some(ASSET_MAPPER_DEV_SERVER_SUBSCRIBER),
        )?
        .args(php_array![
            service("asset_mapper"),
            abstract_arg("asset public prefix"),
            abstract_arg("extensions map"),
            service("cache.asset_mapper").null_on_invalid()
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(Some("asset_mapper_compiler"), Some(ASSET_MAPPER_COMPILER))?
        .args(php_array![
            tagged_iterator("asset_mapper.compiler", None, PhpArray::new(), true),
            service_closure("asset_mapper")
        ])?;
    services
        .set(
            Some("asset_mapper.compiler.css_asset_url_compiler"),
            Some(CSS_ASSET_URL_COMPILER),
        )?
        .args(php_array![
            abstract_arg("missing import mode"),
            service("logger")
        ])?
        .tag("asset_mapper.compiler", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "asset_mapper"])?;
    services
        .set(
            Some("asset_mapper.compiler.source_mapping_urls_compiler"),
            Some(SOURCE_MAPPING_URLS_COMPILER),
        )?
        .tag("asset_mapper.compiler", PhpArray::new())?;
    services
        .set(
            Some("asset_mapper.compiler.javascript_import_path_compiler"),
            Some(JAVA_SCRIPT_IMPORT_PATH_COMPILER),
        )?
        .args(php_array![
            service("asset_mapper.importmap.config_reader"),
            abstract_arg("missing import mode"),
            service("logger")
        ])?
        .tag("asset_mapper.compiler", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "asset_mapper"])?;
    services
        .set(
            Some("asset_mapper.importmap.config_reader"),
            Some(IMPORT_MAP_CONFIG_READER),
        )?
        .args(php_array![
            abstract_arg("importmap.php path"),
            service("asset_mapper.importmap.remote_package_storage")
        ])?;
    services
        .set(
            Some("asset_mapper.importmap.manager"),
            Some(IMPORT_MAP_MANAGER),
        )?
        .args(php_array![
            service("asset_mapper"),
            service("asset_mapper.importmap.config_reader"),
            service("asset_mapper.importmap.remote_package_downloader"),
            service("asset_mapper.importmap.resolver"),
            service("asset_mapper.importmap.update_checker")
        ])?;
    services.alias(IMPORT_MAP_MANAGER, "asset_mapper.importmap.manager")?;
    services
        .set(
            Some("asset_mapper.importmap.generator"),
            Some(IMPORT_MAP_GENERATOR),
        )?
        .args(php_array![
            service("asset_mapper"),
            service("asset_mapper.compiled_asset_mapper_config_reader"),
            service("asset_mapper.importmap.config_reader"),
            abstract_arg("integrity hash algorithms")
        ])?
        .tag("monolog.logger", php_array!["channel" => "asset_mapper"])?;
    services
        .set(
            Some("asset_mapper.importmap.remote_package_storage"),
            Some(REMOTE_PACKAGE_STORAGE),
        )?
        .args(php_array![abstract_arg("vendor directory")])?;
    services
        .set(
            Some("asset_mapper.importmap.remote_package_downloader"),
            Some(REMOTE_PACKAGE_DOWNLOADER),
        )?
        .args(php_array![
            service("asset_mapper.importmap.remote_package_storage"),
            service("asset_mapper.importmap.config_reader"),
            service("asset_mapper.importmap.resolver")
        ])?;
    services
        .set(
            Some("asset_mapper.importmap.version_checker"),
            Some(IMPORT_MAP_VERSION_CHECKER),
        )?
        .args(php_array![
            service("asset_mapper.importmap.config_reader"),
            service("asset_mapper.importmap.remote_package_downloader")
        ])?;
    services
        .set(
            Some("asset_mapper.importmap.resolver"),
            Some(JS_DELIVR_ESM_RESOLVER),
        )?
        .args(php_array![service("asset_mapper.http_client")])?;
    services
        .set(
            Some("asset_mapper.importmap.renderer"),
            Some(IMPORT_MAP_RENDERER),
        )?
        .args(php_array![
            service("asset_mapper.importmap.generator"),
            service("assets.packages").null_on_invalid(),
            param("kernel.charset"),
            abstract_arg("polyfill URL"),
            abstract_arg("script HTML attributes"),
            service("request_stack")
        ])?
        .tag("container.preload", php_array!["class" => LINK])?
        .tag(
            "container.preload",
            php_array!["class" => GENERIC_LINK_PROVIDER],
        )?;
    services
        .set(
            Some("asset_mapper.importmap.auditor"),
            Some(IMPORT_MAP_AUDITOR),
        )?
        .args(php_array![
            service("asset_mapper.importmap.config_reader"),
            service("asset_mapper.http_client")
        ])?;
    services
        .set(
            Some("asset_mapper.importmap.update_checker"),
            Some(IMPORT_MAP_UPDATE_CHECKER),
        )?
        .args(php_array![
            service("asset_mapper.importmap.config_reader"),
            service("asset_mapper.http_client"),
            service("clock").null_on_invalid(),
            abstract_arg("minimum release age"),
            service("logger").null_on_invalid()
        ])?
        .tag("monolog.logger", php_array!["channel" => "asset_mapper"])?;
    services.set(
        Some("asset_mapper.compressor.brotli"),
        Some(BROTLI_COMPRESSOR),
    )?;
    services.set(
        Some("asset_mapper.compressor.zstandard"),
        Some(ZSTANDARD_COMPRESSOR),
    )?;
    services.set(Some("asset_mapper.compressor.gzip"), Some(GZIP_COMPRESSOR))?;
    services
        .set(Some("asset_mapper.compressor"), Some(CHAIN_COMPRESSOR))?
        .args(php_array![abstract_arg("compressor"), service("logger")])?;
    services.alias(COMPRESSOR_INTERFACE, "asset_mapper.compressor")?;

    Ok(())
}
