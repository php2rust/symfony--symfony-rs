//! The service definitions of `Resources/config/assets.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset Resources/config/assets.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, tagged_iterator,
};

const EMPTY_VERSION_STRATEGY: &str =
    "Symfony\\Component\\Asset\\VersionStrategy\\EmptyVersionStrategy";
const JSON_MANIFEST_VERSION_STRATEGY: &str =
    "Symfony\\Component\\Asset\\VersionStrategy\\JsonManifestVersionStrategy";
const PACKAGE: &str = "Symfony\\Component\\Asset\\Package";
const PACKAGES: &str = "Symfony\\Component\\Asset\\Packages";
const PATH_PACKAGE: &str = "Symfony\\Component\\Asset\\PathPackage";
const REQUEST_STACK_CONTEXT: &str = "Symfony\\Component\\Asset\\Context\\RequestStackContext";
const STATIC_VERSION_STRATEGY: &str =
    "Symfony\\Component\\Asset\\VersionStrategy\\StaticVersionStrategy";
const URL_PACKAGE: &str = "Symfony\\Component\\Asset\\UrlPackage";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    container
        .parameters()
        .set("asset.request_context.base_path", Value::Null)?
        .set("asset.request_context.secure", Value::Null)?;
    services
        .set(Some("assets.packages"), Some(PACKAGES))?
        .args(php_array![
            service("assets._default_package"),
            tagged_iterator("assets.package", Some("package"), PhpArray::new(), true)
        ])?;
    services.alias(PACKAGES, "assets.packages")?;
    services
        .set(Some("assets.empty_package"), Some(PACKAGE))?
        .args(php_array![service("assets.empty_version_strategy")])?;
    services.alias("assets._default_package", "assets.empty_package")?;
    services
        .set(Some("assets.context"), Some(REQUEST_STACK_CONTEXT))?
        .args(php_array![
            service("request_stack"),
            param("asset.request_context.base_path"),
            param("asset.request_context.secure")
        ])?;
    services
        .set(Some("assets.path_package"), Some(PATH_PACKAGE))?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("base path"),
            abstract_arg("version strategy"),
            service("assets.context")
        ])?;
    services
        .set(Some("assets.url_package"), Some(URL_PACKAGE))?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("base URLs"),
            abstract_arg("version strategy"),
            service("assets.context")
        ])?;
    services
        .set(
            Some("assets.static_version_strategy"),
            Some(STATIC_VERSION_STRATEGY),
        )?
        .r#abstract(true)?
        .args(php_array![abstract_arg("version"), abstract_arg("format")])?;
    services.set(
        Some("assets.empty_version_strategy"),
        Some(EMPTY_VERSION_STRATEGY),
    )?;
    services
        .set(
            Some("assets.json_manifest_version_strategy"),
            Some(JSON_MANIFEST_VERSION_STRATEGY),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("manifest path"),
            service("http_client").null_on_invalid(),
            false
        ])?;

    Ok(())
}
