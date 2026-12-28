//! Port of AssetBundleTest.php.
//!
//! Upstream: symfony/asset Tests/AssetBundleTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_asset::bundle::AssetBundle;
use rstest::rstest;
use symfony_bundle_test::{assert_invalid_configuration, process, reference_id};
use symfony_dependency_injection::bundle_support::config::array;
use symfony_dependency_injection::compiler::{
    CompilerPassInterface as _, MergeExtensionConfigurationPass,
};
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::{ContainerBuilder, Definition};

const PACKAGES_WITHOUT_VERSION: &str = "assets._default_package_without_version";
const CUSTOM_STRATEGY: &str = "assets.custom_version_strategy";
const REMOTE_MANIFEST: &str = "https://cdn.example.com/manifest.json";

/// `self::PACKAGES`.
fn packages() -> PhpArray {
    let urls = |urls: PhpArray| php_array!["base_urls" => urls];
    let manifest = |path: &str| php_array!["json_manifest_path" => path];
    let mut images = urls(php_array![
        "http://images1.example.com",
        "http://images2.example.com"
    ]);
    images.insert("version", Value::from("1.0.0"));
    let bar = urls(php_array!["https://bar2.example.com"]);
    let mut bar_version_strategy = bar.clone();
    bar_version_strategy.insert("version_strategy", Value::from(CUSTOM_STRATEGY));
    let mut strict_manifest = manifest("/path/to/manifest.json");
    strict_manifest.insert("strict_mode", Value::Bool(true));
    php_array![
        "version" => "SomeVersionScheme",
        "base_urls" => "http://cdn.example.com",
        "version_format" => "%%s?version=%%s",
        "packages" => php_array![
            "images_path" => php_array!["base_path" => "/foo"],
            "images" => images,
            "foo" => php_array!["version" => "1.0.0", "version_format" => "%%s-%%s"],
            "bar" => bar,
            "bar_version_strategy" => bar_version_strategy,
            "json_manifest_strategy" => manifest("/path/to/manifest.json"),
            "remote_manifest" => manifest(REMOTE_MANIFEST),
            "var_manifest" => manifest("%var_json_manifest_path%"),
            "env_manifest" => manifest("%env(env_manifest)%"),
            "strict_manifest_strategy" => strict_manifest,
        ],
    ]
}

/// `$this->load($config, $parameters)`, with the parameters of the tests
/// that have some.
fn load(config: PhpArray) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    for (name, value) in [
        ("kernel.debug", Value::Bool(false)),
        ("var_json_manifest_path", Value::from(REMOTE_MANIFEST)),
        ("env(env_manifest)", Value::from(REMOTE_MANIFEST)),
    ] {
        container.set_parameter(name, value).unwrap();
    }
    let extension = AssetBundle::bundle().get_container_extension().unwrap();
    container.register_extension(extension.unwrap());
    container
        .load_from_extension("asset", Some(config))
        .unwrap();
    MergeExtensionConfigurationPass::new()
        .process(&mut container)
        .unwrap();
    container
}

#[track_caller]
fn assert_version_strategy(
    container: &ContainerBuilder,
    package: &Definition,
    version: &str,
    format: &str,
) {
    let id = reference_id(&package.argument(1).unwrap());
    let version_strategy = container.get_definition(&id).unwrap();
    assert_eq!(
        Some("assets.static_version_strategy"),
        version_strategy.parent().as_deref()
    );
    assert_eq!(Value::from(version), version_strategy.argument(0).unwrap());
    assert_eq!(Value::from(format), version_strategy.argument(1).unwrap());
}

/// `assertPathPackage()`, or `assertUrlPackage()` with a list of URLs.
#[track_caller]
fn assert_package(
    container: &ContainerBuilder,
    package: &Definition,
    base: impl Into<Value>,
    version: &str,
    format: &str,
) {
    let base = base.into();
    let parent = if base.as_array().is_some() {
        "assets.url_package"
    } else {
        "assets.path_package"
    };
    assert_eq!(Some(parent), package.parent().as_deref());
    assert_eq!(base, package.argument(0).unwrap());
    assert_version_strategy(container, package, version, format);
}

/// The default package: the first argument of `assets.packages`.
fn default_package(container: &ContainerBuilder) -> Definition {
    let packages = container.get_definition("assets.packages").unwrap();
    container
        .get_definition(&reference_id(&packages.argument(0).unwrap()))
        .unwrap()
}

#[test]
fn testTheDefaultPackageIsRegisteredWithoutConfiguration() {
    let container = load(PhpArray::new());

    assert!(container.has_definition("assets.packages"));
    assert!(container.has_definition("assets._default_package"));
}

#[test]
fn testTheVersionlessPackageKeepsTheBaseUrls() {
    let container = load(packages());

    // the asset mapper uses it for the assets it resolved itself, which already carry a content hash
    let package = container.get_definition(PACKAGES_WITHOUT_VERSION).unwrap();
    assert_eq!(Some("assets.url_package"), package.parent().as_deref());
    assert_eq!(
        Value::Array(php_array!["http://cdn.example.com"]),
        package.argument(0).unwrap()
    );
    assert_eq!(
        "assets.empty_version_strategy",
        reference_id(&package.argument(1).unwrap())
    );
}

#[test]
fn testNothingIsRegisteredWhenDisabled() {
    let container = load(php_array!["enabled" => false]);

    assert!(!container.has_definition("assets.packages"));
}

#[test]
fn testAssets() {
    let mut container = load(packages());
    let format = "%%s?version=%%s";
    assert_package(
        &container,
        &default_package(&container),
        php_array!["http://cdn.example.com"],
        "SomeVersionScheme",
        format,
    );

    let tagged = container
        .find_tagged_service_ids("assets.package", false)
        .unwrap();
    assert_eq!(10, tagged.iter().count());
    let package = |name: &str| {
        let tag = Value::Array(php_array!["package" => name]);
        let (id, _) = tagged
            .iter()
            .find(|(_, tags)| tags.values().next() == Some(&tag))
            .unwrap();
        container.get_definition(id).unwrap()
    };

    assert_package(
        &container,
        &package("images_path"),
        "/foo",
        "SomeVersionScheme",
        format,
    );
    assert_package(
        &container,
        &package("images"),
        php_array!["http://images1.example.com", "http://images2.example.com"],
        "1.0.0",
        format,
    );
    assert_package(&container, &package("foo"), "", "1.0.0", "%%s-%%s");
    assert_package(
        &container,
        &package("bar"),
        php_array!["https://bar2.example.com"],
        "SomeVersionScheme",
        format,
    );
    assert_eq!(
        CUSTOM_STRATEGY,
        reference_id(&package("bar_version_strategy").argument(1).unwrap())
    );

    for (name, path, strict_mode) in [
        ("json_manifest_strategy", "/path/to/manifest.json", false),
        ("remote_manifest", REMOTE_MANIFEST, false),
        ("var_manifest", REMOTE_MANIFEST, false),
        ("env_manifest", "env_", false),
        ("strict_manifest_strategy", "/path/to/manifest.json", true),
    ] {
        let id = reference_id(&package(name).argument(1).unwrap());
        let version_strategy = container.get_definition(&id).unwrap();
        assert_eq!(
            Some("assets.json_manifest_version_strategy"),
            version_strategy.parent().as_deref()
        );
        let manifest_path = version_strategy.argument(0).unwrap();
        if name == "env_manifest" {
            let manifest_path = manifest_path.to_php_string().unwrap();
            assert!(manifest_path.to_string_lossy().starts_with(path));
        } else {
            assert_eq!(Value::from(path), manifest_path, "{name}");
        }
        assert_eq!(
            Value::Bool(strict_mode),
            version_strategy.argument(2).unwrap(),
            "{name}"
        );
    }
}

#[test]
fn testAssetsDefaultVersionStrategyAsService() {
    let container = load(php_array![
        "version_strategy" => CUSTOM_STRATEGY,
        "base_urls" => "http://cdn.example.com",
    ]);

    let default_package = default_package(&container);
    assert_eq!(
        CUSTOM_STRATEGY,
        reference_id(&default_package.argument(1).unwrap())
    );
}

fn process_config(config: PhpArray) -> Result<PhpArray, symfony_config::Error> {
    process(AssetBundle, "asset", vec![config.into()])
}

#[test]
fn testAssetsCanBeEnabled() {
    let mut config = process_config(PhpArray::new()).unwrap();
    let mut default_config = php_array![
        "enabled" => true,
        "version_strategy" => Value::Null,
        "version" => Value::Null,
        "version_format" => "%%s?%%s",
        "base_path" => "",
        "base_urls" => PhpArray::new(),
        "packages" => PhpArray::new(),
        "json_manifest_path" => Value::Null,
        "strict_mode" => false,
    ];
    // assertEquals() does not compare the order of the keys.
    config.ksort();
    default_config.ksort();

    assert_eq!(default_config, config);
}

#[rstest]
#[case("foobar")]
#[case("foo-bar")]
#[case("foo_bar")]
fn testValidAssetsPackageNameConfiguration(#[case] package_name: &str) {
    let packages = php_array![package_name => PhpArray::new()];
    let config = process_config(php_array!["packages" => packages]).unwrap();

    assert!(array(&config, "packages").contains_key(&package_name.into()));
}

/// `$createPackageConfig($packageConfig)`.
fn create_package_config(package_config: &PhpArray) -> PhpArray {
    php_array![
        "base_urls" => "//example.com",
        "version" => 1,
        "packages" => php_array!["foo" => package_config.clone()],
    ]
}

#[rstest]
#[case(
    php_array!["version" => 1, "version_strategy" => "foo"],
    "You cannot use both \"version_strategy\" and \"version\" at the same time under \"assets\""
)]
#[case(
    php_array!["json_manifest_path" => "/foo.json", "version_strategy" => "foo"],
    "You cannot use both \"version_strategy\" and \"json_manifest_path\" at the same time under \"assets\""
)]
#[case(
    php_array!["json_manifest_path" => "/foo.json", "version" => "1"],
    "You cannot use both \"version\" and \"json_manifest_path\" at the same time under \"assets\""
)]
fn testInvalidAssetsConfiguration(#[case] config: PhpArray, #[case] message: &str) {
    let package_config = create_package_config(&config);
    assert_invalid_configuration(&format!("{message}."), process_config(config));
    assert_invalid_configuration(
        &format!("{message} packages."),
        process_config(package_config),
    );
}
