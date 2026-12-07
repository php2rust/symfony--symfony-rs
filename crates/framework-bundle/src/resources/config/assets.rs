//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\assets.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/assets.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, tagged_iterator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    container
        .parameters()
        .set("asset.request_context.base_path", Value::Null)?
        .set("asset.request_context.secure", Value::Null)?;
    let services = container.services()?;
    services
        .set(
            Some("assets.packages"),
            Some("Symfony\\Component\\Asset\\Packages"),
        )?
        .args(php_array![
            service("assets._default_package"),
            tagged_iterator("assets.package", Some("package"), PhpArray::new(), true),
        ])?;
    services.alias("Symfony\\Component\\Asset\\Packages", "assets.packages")?;
    services
        .set(
            Some("assets.empty_package"),
            Some("Symfony\\Component\\Asset\\Package"),
        )?
        .args(php_array![service("assets.empty_version_strategy")])?;
    services.alias("assets._default_package", "assets.empty_package")?;
    services
        .set(
            Some("assets.context"),
            Some("Symfony\\Component\\Asset\\Context\\RequestStackContext"),
        )?
        .args(php_array![
            service("request_stack"),
            param("asset.request_context.base_path"),
            param("asset.request_context.secure"),
        ])?;
    services
        .set(
            Some("assets.path_package"),
            Some("Symfony\\Component\\Asset\\PathPackage"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("base path"),
            abstract_arg("version strategy"),
            service("assets.context"),
        ])?;
    services
        .set(
            Some("assets.url_package"),
            Some("Symfony\\Component\\Asset\\UrlPackage"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("base URLs"),
            abstract_arg("version strategy"),
            service("assets.context"),
        ])?;
    services
        .set(
            Some("assets.static_version_strategy"),
            Some("Symfony\\Component\\Asset\\VersionStrategy\\StaticVersionStrategy"),
        )?
        .r#abstract(true)?
        .args(php_array![abstract_arg("version"), abstract_arg("format")])?;
    services.set(
        Some("assets.empty_version_strategy"),
        Some("Symfony\\Component\\Asset\\VersionStrategy\\EmptyVersionStrategy"),
    )?;
    services
        .set(
            Some("assets.json_manifest_version_strategy"),
            Some("Symfony\\Component\\Asset\\VersionStrategy\\JsonManifestVersionStrategy"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("manifest path"),
            service("http_client").null_on_invalid(),
            false,
        ])?;

    Ok(())
}
