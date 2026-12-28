//! Port of Symfony\Component\HttpKernel\Tests\MovedClassesTest.php.
//!
//! A type check of a deprecated name is `ClassRegistry::is_a()` with the
//! registry http-kernel fills. The first use of a deprecated name (what
//! PHP's autoloader does) is the name's `trigger_…_deprecation()`.
//!
//! Upstream: symfony/http-kernel Tests/MovedClassesTest.php

use php2rs_rustfony_http_kernel::config::file_locator as legacy_file_locator;
use php2rs_rustfony_http_kernel::dependency_injection::services_resetter as legacy_services_resetter;
use rstest::rstest;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::kernel::file_locator::{self, CLASS as FILE_LOCATOR};
use symfony_dependency_injection::services_resetter::{
    self, SERVICES_RESETTER_CLASS, SERVICES_RESETTER_INTERFACE,
};

fn registry() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    file_locator::register_classes(&mut registry);
    services_resetter::register_classes(&mut registry);
    php2rs_rustfony_http_kernel::services::register_classes(&mut registry);
    registry
}

#[test]
fn testNewInstancesSatisfyLegacyTypes() {
    let registry = registry();

    let ((), deprecations) = symfony_deprecation_contracts::collect(|| {
        for (class, legacy) in [
            (FILE_LOCATOR, legacy_file_locator::CLASS),
            (SERVICES_RESETTER_CLASS, legacy_services_resetter::CLASS),
            (SERVICES_RESETTER_CLASS, legacy_services_resetter::INTERFACE),
        ] {
            assert!(registry.is_a(class, legacy), "{class} is not a {legacy}");
        }
    });
    assert_eq!(0, deprecations.len());
}

#[rstest]
#[case::file_locator(
    legacy_file_locator::CLASS,
    FILE_LOCATOR,
    legacy_file_locator::trigger_class_deprecation,
    r#"The "Symfony\Component\HttpKernel\Config\FileLocator" class is deprecated, use "Symfony\Component\DependencyInjection\Kernel\FileLocator" instead."#
)]
#[case::services_resetter(
    legacy_services_resetter::CLASS,
    SERVICES_RESETTER_CLASS,
    legacy_services_resetter::trigger_class_deprecation,
    r#"The "Symfony\Component\HttpKernel\DependencyInjection\ServicesResetter" class is deprecated, use "Symfony\Component\DependencyInjection\ServicesResetter" from the DependencyInjection component instead."#
)]
#[case::services_resetter_interface(
    legacy_services_resetter::INTERFACE,
    SERVICES_RESETTER_INTERFACE,
    legacy_services_resetter::trigger_interface_deprecation,
    r#"The "Symfony\Component\HttpKernel\DependencyInjection\ServicesResetterInterface" interface is deprecated, use "Symfony\Component\DependencyInjection\ServicesResetterInterface" from the DependencyInjection component instead."#
)]
fn testLoadingTheLegacyNameFirstTriggersADeprecation(
    #[case] legacy_name: &str,
    #[case] name: &str,
    #[case] load: fn(),
    #[case] deprecation: &str,
) {
    let ((), deprecations) = symfony_deprecation_contracts::collect(load);
    let messages: Vec<String> = deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect();
    assert_eq!(
        [format!("Since symfony/http-kernel 8.1: {deprecation}")],
        *messages
    );

    assert_eq!(name, registry().class(legacy_name).unwrap().name);
}
