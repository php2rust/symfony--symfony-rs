//! Tests/Loader/UndefinedExtensionHandlerTest.php at
//! symfony/dependency-injection v8.2.2. Names and assertions are
//! PHPUnit's.
//!
//! Upstream: symfony/dependency-injection Tests/Loader/UndefinedExtensionHandlerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::ContainerBuilder;
use php2rs_rustfony_dependency_injection::loader::UndefinedExtensionHandler;

/// `self::PACKAGES`.
fn packages() -> PhpArray {
    php_array![
        "notifier" => "symfony/notifier",
        "html_sanitizer" => "symfony/html-sanitizer",
    ]
}

fn message(
    extension: &str,
    file: Option<&str>,
    namespace: &str,
    found: &[&str],
    packages: &PhpArray,
) -> String {
    let found: Vec<String> = found.iter().map(|f| (*f).to_owned()).collect();
    UndefinedExtensionHandler::get_error_message(extension, file, namespace, &found, packages)
}

#[test]
fn testADeclaredKeyNamesThePackageToInstall() {
    assert_eq!(
        " Try running \"composer require symfony/notifier\".",
        UndefinedExtensionHandler::get_package_suggestion("notifier", &packages())
    );
    assert_eq!(
        " Try running \"composer require symfony/html-sanitizer\".",
        UndefinedExtensionHandler::get_package_suggestion("html_sanitizer", &packages())
    );
}

#[test]
fn testAnUndeclaredKeyIsNotGuessedAt() {
    // guessing "symfony/acme-foo" here would send the reader after a package that does not exist
    assert_eq!(
        "",
        UndefinedExtensionHandler::get_package_suggestion("acme_foo", &packages())
    );
    assert_eq!(
        "",
        UndefinedExtensionHandler::get_package_suggestion("notifier", &PhpArray::new())
    );
}

#[test]
fn testTheSuggestionIsAppendedToTheErrorMessage() {
    assert_eq!(
        "There is no extension able to load the configuration for \"notifier\" (in \"/app/config.yaml\"). Looked for namespace \"notifier\", found \"framework\". Try running \"composer require symfony/notifier\".",
        message(
            "notifier",
            Some("/app/config.yaml"),
            "notifier",
            &["framework"],
            &packages()
        )
    );
}

#[test]
fn testTheMessageIsUnchangedWithoutADeclaredPackage() {
    assert_eq!(
        "There is no extension able to load the configuration for \"notifier\" (in \"/app/config.yaml\"). Looked for namespace \"notifier\", found \"framework\".",
        message(
            "notifier",
            Some("/app/config.yaml"),
            "notifier",
            &["framework"],
            &PhpArray::new()
        )
    );
}

#[test]
fn testPackagesAccumulateSoSeveralBundlesCanDeclareTheirOwn() {
    let mut container = ContainerBuilder::new();
    assert_eq!(
        PhpArray::new(),
        UndefinedExtensionHandler::get_packages(&container).unwrap()
    );

    UndefinedExtensionHandler::add_packages(&mut container, &[("notifier", "symfony/notifier")])
        .unwrap();
    UndefinedExtensionHandler::add_packages(&mut container, &[("acme", "acme/bundle")]).unwrap();

    let expected = php_array!["notifier" => "symfony/notifier", "acme" => "acme/bundle"];
    let actual = UndefinedExtensionHandler::get_packages(&container).unwrap();
    assert!(Value::Array(expected).identical(&Value::Array(actual)));
}

#[test]
fn testTheForwardedAliasExceptionNamesThePackage() {
    let mut container = ContainerBuilder::new();
    UndefinedExtensionHandler::add_packages(&mut container, &[("notifier", "symfony/notifier")])
        .unwrap();

    let e = UndefinedExtensionHandler::create_undefined_alias_exception(
        "framework",
        "notifier",
        "notifier",
        &container,
    );

    assert!(e.instance_of("Symfony\\Component\\DependencyInjection\\Exception\\LogicException"));
    assert_eq!(
        "The \"framework.notifier\" configuration is handled by the \"notifier\" extension, which is not registered. Try running \"composer require symfony/notifier\".",
        e.message()
    );
}

#[test]
fn testTheForwardedAliasExceptionIsUnchangedWithoutADeclaredPackage() {
    let e = UndefinedExtensionHandler::create_undefined_alias_exception(
        "framework",
        "acme",
        "acme",
        &ContainerBuilder::new(),
    );

    assert_eq!(
        "The \"framework.acme\" configuration is handled by the \"acme\" extension, which is not registered.",
        e.message()
    );
}

#[test]
fn testAKnownBundleStillReportsItsBundle() {
    let message = message("twig", None, "twig", &[], &PhpArray::new());

    assert!(message.starts_with("Did you forget to install or enable the TwigBundle? "));
    assert!(message.ends_with("found \"none\"."));
}
