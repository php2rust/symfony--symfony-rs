//! Port of Tests/AssetMapperBundleTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Tests/AssetMapperBundleTest.php

#![allow(
    clippy::unwrap_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_asset_mapper::AssetMapperInterface;
use php2rs_rustfony_asset_mapper::bundle::AssetMapperBundle;
use php2rs_rustfony_asset_mapper::compressor::DEFAULT_EXTENSIONS;
use php2rs_rustfony_asset_mapper::dependency_injection::register_classes;
use php2rs_rustfony_asset_mapper::service_object::ServiceObject;
use rstest::rstest;
use symfony_asset::bundle::services as asset_services;
use symfony_bundle_test::{
    TestKernel, VarDir, assert_instance_of, assert_invalid_configuration, container, get, load,
    process, public_aliases, registry, try_get,
};
use symfony_cache::array_adapter::ArrayAdapterObject;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface as _, MergeExtensionConfigurationPass,
};
use symfony_dependency_injection::container_builder::GlobalsEnvVarResolver;
use symfony_dependency_injection::kernel::{AbstractKernel, BundleInterface as _};
use symfony_dependency_injection::{
    ContainerBuilder, InvalidBehavior, Reference, Result, logger_object,
};
use symfony_filesystem::Filesystem;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::request_stack_object::{self, RequestStackObject};

const ASSET_MAPPER: &str = "Symfony\\Component\\AssetMapper\\";
const ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter";
const DEV_SERVER_SUBSCRIBER: &str = "asset_mapper.dev_server_subscriber";
const CSS_COMPILER: &str = "asset_mapper.compiler.css_asset_url_compiler";
const JAVASCRIPT_COMPILER: &str = "asset_mapper.compiler.javascript_import_path_compiler";
const CONFIG_READER: &str = "asset_mapper.compiled_asset_mapper_config_reader";
const FILESYSTEM: &str = "asset_mapper.local_public_assets_filesystem";

type Kernel = Arc<AbstractKernel<TestKernel>>;

/// The classes of the test's kernel.
fn classes(registry: &mut ClassRegistry) {
    symfony_cache::dependency_injection::register_classes(registry);
    logger_object::register_classes(registry);
    asset_services::register_classes(registry);
    symfony_http_client::dependency_injection::register_classes(registry);
    registry.add_class(
        ClassMetadata::class(request_stack_object::CLASS)
            .with_constructor(|_| Ok(RequestStackObject::value(RequestStack::default()))),
    );
    register_classes(registry);
}

/// `new TestAssetMapperKernel('test', $debug, $dir, $withHttpClient)`,
/// booted.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the arguments of the test's kernel"
)]
fn kernel(debug: bool, dir: &Arc<VarDir>, with_http_client: bool) -> Kernel {
    let kernel = TestKernel::new(
        "Symfony\\Component\\AssetMapper\\Tests\\TestAssetMapperKernel",
        &registry(classes),
        || [Arc::new(AssetMapperBundle::bundle()) as _],
    )
    .in_dir(dir)
    .with_configuration(move |container| {
        container.parameters().set("kernel.charset", "UTF-8")?;

        let services = container.services()?;
        services.set(Some("logger"), Some(logger_object::NULL_LOGGER))?;
        services.set(Some("request_stack"), Some(request_stack_object::CLASS))?;
        services.set(Some("cache.system"), Some(ARRAY_ADAPTER))?;
        services.set(
            Some("assets.empty_version_strategy"),
            Some("Symfony\\Component\\Asset\\VersionStrategy\\EmptyVersionStrategy"),
        )?;
        services
            .set(
                Some("assets._default_package"),
                Some("Symfony\\Component\\Asset\\Package"),
            )?
            .args(php_array![Reference::new("assets.empty_version_strategy")])?;
        if with_http_client {
            services.set(
                Some("http_client"),
                Some("Symfony\\Component\\HttpClient\\MockHttpClient"),
            )?;
        }
        public_aliases(
            container,
            &[
                ("test.asset_package", "assets._default_package"),
                ("test.asset_mapper", "asset_mapper"),
                ("test.cache", "cache.asset_mapper"),
                ("test.importmap_manager", "asset_mapper.importmap.manager"),
            ],
        )?;
        if debug {
            public_aliases(
                container,
                &[("test.dev_server_subscriber", DEV_SERVER_SUBSCRIBER)],
            )?;
        }
        Ok(())
    });
    if debug {
        kernel.boot()
    } else {
        kernel.without_debug().boot()
    }
}

fn var_dir() -> Arc<VarDir> {
    Arc::new(VarDir::new())
}

fn dump_file(path: &str, content: &str) {
    Filesystem::new()
        .dump_file(path.as_bytes(), content.as_bytes())
        .unwrap();
}

/// `$this->createContainer($config, $debug, $bundles)` for the directory
/// `dir`.
fn create_container(
    dir: &str,
    config: PhpArray,
    debug: bool,
    bundles: PhpArray,
) -> ContainerBuilder {
    let escaped = dir.replace('%', "%%");
    let container = container(
        &registry(classes),
        &php_array![
            "kernel.debug" => debug,
            "kernel.project_dir" => escaped.as_str(),
            "kernel.share_dir" => format!("{escaped}/shared"),
            "kernel.bundles_metadata" => bundles,
        ],
    )
    .unwrap();
    load(
        &AssetMapperBundle::bundle(),
        &[Value::Array(config)],
        container,
    )
    .unwrap()
}

fn configured(config: PhpArray, debug: bool) -> ContainerBuilder {
    create_container(&var_dir().path(), config, debug, PhpArray::new())
}

fn argument(container: &mut ContainerBuilder, id: &str, position: i64) -> Value {
    container
        .get_definition(id)
        .unwrap()
        .argument(position)
        .unwrap()
}

/// `(new Processor())->processConfiguration($this->getConfiguration(), [$config])`.
fn process_configuration(config: PhpArray) -> std::result::Result<PhpArray, symfony_config::Error> {
    process(
        AssetMapperBundle,
        "asset_mapper",
        vec![Value::Array(config)],
    )
}

#[test]
fn testTheServicesAreWiredInAKernel() {
    let kernel = kernel(true, &var_dir(), true);

    for (class, id) in [
        ("MapperAwareAssetPackage", "test.asset_package"),
        (
            "AssetMapperDevServerSubscriber",
            "test.dev_server_subscriber",
        ),
        ("ImportMap\\ImportMapManager", "test.importmap_manager"),
    ] {
        assert_instance_of(&format!("{ASSET_MAPPER}{class}"), &get(&kernel, id));
    }
    assert_instance_of(ARRAY_ADAPTER, &get(&kernel, "test.cache"));
}

#[rstest]
#[case(false)]
#[case(true)]
fn testTheCompiledFilesAreCachedOnlyWhenDebugIsOff(#[case] debug: bool) {
    let dir = var_dir();
    let manifest = format!("{}/public/assets/manifest.json", dir.path());
    dump_file(&manifest, "{\"app.js\": \"/assets/app-abc123.js\"}");
    std::fs::File::options()
        .write(true)
        .open(&manifest)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(10))
        .unwrap();

    let kernel = kernel(debug, &dir, true);

    let mapper =
        ServiceObject::<dyn AssetMapperInterface>::of(&get(&kernel, "test.asset_mapper")).unwrap();
    assert_eq!(
        (!debug).then(|| b"/assets/app-abc123.js".to_vec()),
        mapper.get_public_path(b"app.js").unwrap()
    );
    let cache = get(&kernel, "test.cache");
    let cache = cache
        .as_object()
        .and_then(|object| object.downcast_ref::<ArrayAdapterObject>())
        .unwrap();
    assert_eq!(usize::from(!debug), cache.0.get_values(false).len());
}

#[test]
fn testTheImportMapCannotBeUsedWithoutHttpClient() {
    let kernel = kernel(true, &var_dir(), false);

    let error = try_get(&kernel, "test.importmap_manager").unwrap_err();

    assert!(
        error.message().contains(
            "You cannot use the AssetMapper integration since the HttpClient component is not enabled."
        ),
        "{}",
        error.message()
    );
}

#[rstest]
#[case(true)]
#[case(false)]
fn testTheDevServerFollowsTheDebugMode(#[case] debug: bool) {
    let container = configured(PhpArray::new(), debug);

    assert_eq!(debug, container.has_definition(DEV_SERVER_SUBSCRIBER));
}

#[test]
fn testTheDevServerCanBeTurnedOnInProduction() {
    let container = configured(php_array!["server" => true], false);

    assert!(container.has_definition(DEV_SERVER_SUBSCRIBER));
}

#[rstest]
#[case("true", true)]
#[case("false", false)]
fn testTheEnvVarOfTheServerOptionIsResolvedWhenTheContainerIsCompiled(
    #[case] env: &str,
    #[case] enabled: bool,
) {
    let dir = var_dir().path();
    let mut globals = symfony_dotenv::Globals::default();
    globals.env.insert("ASSET_MAPPER_SERVER", Value::from(env));

    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry(classes));
    container.set_env_var_resolver(Arc::new(GlobalsEnvVarResolver(Arc::new(Mutex::new(
        globals,
    )))));
    let compile = |container: &mut ContainerBuilder| -> Result<()> {
        container.set_parameter("kernel.debug", !enabled)?;
        container.set_parameter("kernel.project_dir", dir.as_str())?;
        container.set_parameter("kernel.share_dir", format!("{dir}/shared"))?;
        container.set_parameter("kernel.bundles_metadata", PhpArray::new())?;
        container.register_extension(
            AssetMapperBundle::bundle()
                .get_container_extension()?
                .unwrap(),
        );
        container.load_from_extension(
            "asset_mapper",
            Some(php_array!["server" => "%env(bool:ASSET_MAPPER_SERVER)%"]),
        )?;

        MergeExtensionConfigurationPass::new().process(container)
    };
    compile(&mut container).unwrap();

    assert_eq!(enabled, container.has_definition(DEV_SERVER_SUBSCRIBER));
}

fn assert_missing_import_mode(expected: &str, container: &mut ContainerBuilder) {
    assert_eq!(Value::from(expected), argument(container, CSS_COMPILER, 0));
    assert_eq!(
        Value::from(expected),
        argument(container, JAVASCRIPT_COMPILER, 1)
    );
}

#[rstest]
#[case(true, "strict")]
#[case(false, "warn")]
fn testTheMissingImportModeFollowsTheDebugMode(#[case] debug: bool, #[case] expected_mode: &str) {
    let mut container = configured(PhpArray::new(), debug);

    assert_missing_import_mode(expected_mode, &mut container);
}

#[rstest]
#[case("warn", true)]
#[case("ignore", true)]
#[case("strict", false)]
#[case("ignore", false)]
fn testAnExplicitMissingImportModeIsKept(#[case] mode: &str, #[case] debug: bool) {
    let mut container = configured(php_array!["missing_import_mode" => mode], debug);

    assert_missing_import_mode(mode, &mut container);
}

#[rstest]
#[case(PhpArray::new(), true, false)]
#[case(PhpArray::new(), false, true)]
#[case(php_array!["server" => true], false, false)]
fn testTheImportMapGeneratorLogsOnlyWhenTheImportMapShouldBeCompiled(
    #[case] config: PhpArray,
    #[case] debug: bool,
    #[case] expected: bool,
) {
    let mut container = configured(config, debug);

    let logger = argument(&mut container, "asset_mapper.importmap.generator", 5);
    if expected {
        assert_null_on_invalid("logger", &logger);
    } else {
        assert_eq!(Value::Null, logger);
    }
}

/// `$this->assertEquals(new Reference($id, NULL_ON_INVALID_REFERENCE), $value)`.
#[track_caller]
fn assert_null_on_invalid(id: &str, value: &Value) {
    let reference = Reference::from_value(value).unwrap();
    assert_eq!(id, reference.id());
    assert_eq!(InvalidBehavior::Null, reference.invalid_behavior());
}

#[test]
fn testTheAssetPackageSkipsTheVersionOfMappedAssets() {
    let mut container = configured(
        php_array!["server" => false, "public_prefix" => "/assets_path/"],
        true,
    );

    assert_null_on_invalid(
        "assets._default_package_without_version",
        &argument(&mut container, "asset_mapper.asset_package", 4),
    );
    // unlike the dev server prefix, this one is passed whether the server runs or not
    assert_eq!(
        Value::from("/assets_path/"),
        argument(&mut container, "asset_mapper.asset_package", 5)
    );
}

#[test]
fn testThePublicDirectoryIsReadFromComposer() {
    let var_dir = var_dir();
    let dir = var_dir.path();
    dump_file(
        &format!("{dir}/composer.json"),
        "{\"extra\":{\"public-dir\":\"web\"}}",
    );

    let mut container = create_container(
        &dir,
        php_array!["public_prefix" => "/static/"],
        true,
        PhpArray::new(),
    );

    assert_eq!(
        Value::from(format!("{dir}/web")),
        argument(&mut container, FILESYSTEM, 0)
    );
    assert_eq!(
        Value::from(format!("{dir}/web/static")),
        argument(&mut container, CONFIG_READER, 0)
    );
}

#[test]
fn testThePublicDirectoryIsReadFromComposerWhenTheProjectDirContainsAPercentSign() {
    // two percent signs are required: "%2Fother%" is what the parameter bag reads as a reference
    let var_dir = var_dir();
    let dir = format!("{}/my%2Fother%2Fbranch", var_dir.path());
    dump_file(
        &format!("{dir}/composer.json"),
        "{\"extra\":{\"public-dir\":\"web\"}}",
    );

    let mut container = create_container(
        &dir,
        php_array!["public_prefix" => "/static/"],
        true,
        PhpArray::new(),
    );

    let escaped = dir.replace('%', "%%");
    assert_eq!(
        Value::from(format!("{escaped}/web")),
        argument(&mut container, FILESYSTEM, 0)
    );
    assert_eq!(
        Value::from(format!("{escaped}/web/static")),
        argument(&mut container, CONFIG_READER, 0)
    );
}

/// `['AcmeBundle' => ['path' => $this->varDir]]`, whose `public` directory
/// exists.
fn acme_bundle(dir: &str) -> PhpArray {
    std::fs::create_dir_all(format!("{dir}/public")).unwrap();
    php_array!["AcmeBundle" => php_array!["path" => dir]]
}

#[test]
fn testTheBundlePublicDirectoriesAreMapped() {
    let var_dir = var_dir();
    let dir = var_dir.path();

    let mut container = create_container(
        &dir,
        php_array!["paths" => php_array!["assets/"]],
        true,
        acme_bundle(&dir),
    );

    let public = format!("{dir}/public");
    assert_eq!(
        Value::Array(php_array![
            "assets/" => "",
            public.as_str() => "bundles/acme",
        ]),
        argument(&mut container, "asset_mapper.repository", 0)
    );
}

#[test]
fn testNothingIsRegisteredWhenDisabled() {
    let container = configured(php_array!["enabled" => false], true);

    assert!(!container.has_definition("asset_mapper"));
    assert!(!container.has_definition("cache.asset_mapper"));
}

#[rstest]
#[case("%kernel.share_dir%/assets", "/shared/assets")]
#[case("%kernel.project_dir%/metadata", "/metadata")]
fn testTheMetadataDirectoryIsConfigurable(
    #[case] metadata_dir: &str,
    #[case] expected_suffix: &str,
) {
    let dir = var_dir().path();
    let mut container = create_container(
        &dir,
        php_array!["paths" => php_array!["assets/"], "metadata_dir" => metadata_dir],
        true,
        PhpArray::new(),
    );

    let configured = argument(&mut container, CONFIG_READER, 0);
    assert_eq!(
        Value::from(format!("{dir}{expected_suffix}")),
        container
            .get_parameter_bag()
            .resolve_value(&configured, &[])
            .unwrap()
    );
    assert_eq!(
        Value::from(format!("{dir}/public")),
        argument(&mut container, FILESYSTEM, 0)
    );
}

#[rstest]
#[case(false)]
#[case(true)]
fn testTheMetadataDirectoryFallsBackToThePublicAssetsDirectory(#[case] bundle_assets: bool) {
    let var_dir = var_dir();
    let dir = var_dir.path();
    let (paths, bundles) = if bundle_assets {
        (PhpArray::new(), acme_bundle(&dir))
    } else {
        (php_array!["assets/"], PhpArray::new())
    };

    let mut container = create_container(
        &dir,
        php_array!["paths" => paths, "public_prefix" => "/static/"],
        true,
        bundles,
    );

    assert_eq!(
        Value::from(format!("{dir}/public/static")),
        argument(&mut container, CONFIG_READER, 0)
    );
}

#[test]
fn testDefaultConfig() {
    let config = process_configuration(PhpArray::new()).unwrap();

    assert_eq!(
        php_array![
            "enabled" => true,
            "paths" => PhpArray::new(),
            "excluded_patterns" => PhpArray::new(),
            "exclude_dotfiles" => true,
            "server" => "%kernel.debug%",
            "public_prefix" => "/assets/",
            "metadata_dir" => Value::Null,
            "missing_import_mode" => Value::Null,
            "extensions" => PhpArray::new(),
            "importmap_path" => "%kernel.project_dir%/importmap.php",
            "importmap_polyfill" => "es-module-shims",
            "importmap_entries" => "all",
            "importmap_script_attributes" => PhpArray::new(),
            "importmap_integrity_algorithms" => PhpArray::new(),
            "vendor_dir" => "%kernel.project_dir%/assets/vendor",
            "minimum_release_age" => 0,
            "precompress" => php_array![
                "enabled" => false,
                "formats" => PhpArray::new(),
                "extensions" => PhpArray::list(DEFAULT_EXTENSIONS.map(Value::from)),
            ],
        ],
        config
    );
}

// provideImportmapPolyfillTests()
#[rstest]
#[case(Value::Bool(true), Err("Must be either an importmap name or false."))]
#[case(Value::Null, Ok("es-module-shims".into()))]
#[case("es-module-shims".into(), Ok("es-module-shims".into()))]
#[case("foo".into(), Ok("foo".into()))]
#[case(Value::Bool(false), Ok(Value::Bool(false)))]
fn testImportmapPolyfillValue(
    #[case] polyfill_value: Value,
    #[case] expected: std::result::Result<Value, &str>,
) {
    let config = process_configuration(if polyfill_value.is_null() {
        PhpArray::new()
    } else {
        php_array!["importmap_polyfill" => polyfill_value]
    });

    match expected {
        Ok(expected) => assert_eq!(
            Some(&expected),
            config.unwrap().get(&"importmap_polyfill".into())
        ),
        Err(message) => assert_invalid_configuration(message, config),
    }
}

#[rstest]
#[case(php_array!["sha384"])]
#[case(php_array!["sha256", "sha512"])]
fn testImportmapIntegrityAlgorithms(#[case] algorithms: PhpArray) {
    let config = process_configuration(php_array![
        "importmap_integrity_algorithms" => algorithms.clone(),
    ])
    .unwrap();

    assert_eq!(
        Some(&Value::Array(algorithms)),
        config.get(&"importmap_integrity_algorithms".into())
    );
}
