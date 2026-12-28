//! Port of HtmlSanitizerBundleExtensionTest.php and its fixtures.
//!
//! Upstream: symfony/html-sanitizer Tests/DependencyInjection/HtmlSanitizerBundleExtensionTest.php Tests/DependencyInjection/Fixtures/html_sanitizer.php Tests/DependencyInjection/Fixtures/html_sanitizer_default_allowed_link_and_media_hosts.php Tests/DependencyInjection/Fixtures/html_sanitizer_default_config.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_html_sanitizer::bundle::HtmlSanitizerBundle;
use php2rs_rustfony_html_sanitizer::bundle::services::{
    HTML_SANITIZER, HTML_SANITIZER_CONFIG, HTML_SANITIZER_INTERFACE, register_classes,
};
use symfony_bundle_test::{Passes, container, container_from, plain, process, registry};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::bundle_support::config::array;
use symfony_dependency_injection::loader::lock;

/// `$container->loadFromExtension('html_sanitizer', $config)`, compiled
/// without passes.
fn create_container(config: Option<PhpArray>) -> ContainerBuilder {
    let builder = container(
        &registry(register_classes),
        &php_array!["kernel.debug" => false],
    )
    .unwrap();
    container_from(
        &[&HtmlSanitizerBundle::bundle()],
        builder,
        Passes::None,
        move |file| {
            lock(&file.container)
                .load_from_extension("html_sanitizer", config.clone())
                .map(|_| ())
        },
    )
    .unwrap()
}

/// The method calls of `id`, references as `@id` and an enum case as its
/// value.
fn method_calls(container: &ContainerBuilder, id: &str) -> Vec<(String, PhpArray)> {
    let definition = container.get_definition(id).unwrap();
    definition
        .method_calls()
        .values()
        .map(|call| {
            // `[$method, $arguments, true]`: each call returns a clone
            let call = call.as_array().unwrap();
            let at = |i: i64| call.get(&Key::Int(i)).unwrap();
            assert_eq!(&Value::Bool(true), at(2));
            let arguments = plain(at(1).as_array().unwrap());
            let arguments = arguments.iter().map(|(key, value)| {
                let case = value.as_object().and_then(|case| case.property(b"value"));
                (key.clone(), case.unwrap_or_else(|| value.clone()))
            });
            (string(at(0)), arguments.collect())
        })
        .collect()
}

fn string(value: &Value) -> String {
    let string = value.to_php_string().unwrap();
    string.to_string_lossy().into_owned()
}

/// The sanitizer `name` has the class, and its config as its argument.
#[track_caller]
fn assert_sanitizer(container: &ContainerBuilder, name: &str) {
    let sanitizer = container
        .get_definition(&format!("html_sanitizer.sanitizer.{name}"))
        .unwrap();
    assert_eq!(Some(HTML_SANITIZER), sanitizer.class().as_deref());
    let config_id = format!("html_sanitizer.config.{name}");
    assert_eq!(
        php_array![format!("@{config_id}")],
        plain(&sanitizer.arguments())
    );
    let config = container.get_definition(&config_id).unwrap();
    assert_eq!(Some(HTML_SANITIZER_CONFIG), config.class().as_deref());
}

/// Fixtures/html_sanitizer.php
fn html_sanitizer() -> PhpArray {
    let custom = php_array![
        "default_action" => "allow",
        "allow_safe_elements" => true,
        "allow_static_elements" => true,
        "allow_elements" => php_array![
            "iframe" => "src",
            "custom-tag" => php_array!["data-attr", "data-attr-1"],
            "custom-tag-2" => "*",
        ],
        "block_elements" => php_array!["section"],
        "drop_elements" => php_array!["video"],
        "allow_attributes" => php_array!["src" => php_array!["iframe"], "data-attr" => "*"],
        "drop_attributes" => php_array![
            "data-attr" => php_array!["custom-tag"],
            "data-attr-1" => PhpArray::new(),
            "data-attr-2" => "*",
        ],
        "force_attributes" => php_array![
            "a" => php_array!["rel" => "noopener noreferrer"],
            "h1" => php_array!["class" => "bp4-heading"],
        ],
        "force_https_urls" => true,
        "allowed_link_schemes" => php_array!["http", "https", "mailto"],
        "allowed_link_hosts" => php_array!["symfony.com"],
        "allow_relative_links" => true,
        "allowed_media_schemes" => php_array!["http", "https", "data"],
        "allowed_media_hosts" => php_array!["symfony.com"],
        "allow_relative_medias" => true,
        "with_attribute_sanitizers" => php_array!["App\\Sanitizer\\CustomAttributeSanitizer"],
        "without_attribute_sanitizers" => php_array!["App\\Sanitizer\\OtherCustomAttributeSanitizer"],
    ];
    php_array!["sanitizers" => php_array!["custom" => custom, "all.sanitizer" => Value::Null]]
}

#[test]
fn testHtmlSanitizer() {
    let container = create_container(Some(html_sanitizer()));

    assert_sanitizer(&container, "custom");
    let expected: Vec<(&str, PhpArray)> = vec![
        ("defaultAction", php_array!["allow"]),
        ("allowSafeElements", PhpArray::new()),
        ("allowStaticElements", PhpArray::new()),
        ("allowElement", php_array!["iframe", "src"]),
        (
            "allowElement",
            php_array!["custom-tag", php_array!["data-attr", "data-attr-1"]],
        ),
        ("allowElement", php_array!["custom-tag-2", "*"]),
        ("blockElement", php_array!["section"]),
        ("dropElement", php_array!["video"]),
        ("allowAttribute", php_array!["src", php_array!["iframe"]]),
        ("allowAttribute", php_array!["data-attr", "*"]),
        (
            "dropAttribute",
            php_array!["data-attr", php_array!["custom-tag"]],
        ),
        ("dropAttribute", php_array!["data-attr-1", PhpArray::new()]),
        ("dropAttribute", php_array!["data-attr-2", "*"]),
        (
            "forceAttribute",
            php_array!["a", "rel", "noopener noreferrer"],
        ),
        ("forceAttribute", php_array!["h1", "class", "bp4-heading"]),
        ("forceHttpsUrls", php_array![true]),
        (
            "allowLinkSchemes",
            php_array![php_array!["http", "https", "mailto"]],
        ),
        ("allowLinkHosts", php_array![php_array!["symfony.com"]]),
        ("allowRelativeLinks", php_array![true]),
        (
            "allowMediaSchemes",
            php_array![php_array!["http", "https", "data"]],
        ),
        ("allowMediaHosts", php_array![php_array!["symfony.com"]]),
        ("allowRelativeMedias", php_array![true]),
        (
            "withAttributeSanitizer",
            php_array!["@App\\Sanitizer\\CustomAttributeSanitizer"],
        ),
        (
            "withoutAttributeSanitizer",
            php_array!["@App\\Sanitizer\\OtherCustomAttributeSanitizer"],
        ),
    ];
    let expected: Vec<_> = expected
        .into_iter()
        .map(|(method, arguments)| (method.to_owned(), arguments))
        .collect();
    assert_eq!(
        expected,
        method_calls(&container, "html_sanitizer.config.custom")
    );

    // Named alias
    let alias = container
        .get_alias(&format!("{HTML_SANITIZER_INTERFACE} $allSanitizer"))
        .unwrap();
    assert_eq!("html_sanitizer.sanitizer.all.sanitizer", alias.to_string());
    assert!(!container.has_alias(&format!("{HTML_SANITIZER_INTERFACE} $default")));
}

#[test]
fn testSanitizerNamesWithDashesAreNotNormalized() {
    let config = php_array!["sanitizers" => php_array!["my-sanitizer" => PhpArray::new()]];
    let config = process(HtmlSanitizerBundle, "html_sanitizer", vec![config.into()]).unwrap();

    assert_eq!(
        vec![&Key::from("my-sanitizer")],
        array(&config, "sanitizers").keys().collect::<Vec<_>>()
    );
}

#[test]
fn testHtmlSanitizerDefaultNullAllowedLinkMediaHost() {
    let sanitizers = php_array!["custom_default" => Value::Null];
    let container = create_container(Some(php_array!["sanitizers" => sanitizers]));

    let calls = method_calls(&container, "html_sanitizer.config.custom_default");
    for (method, argument) in [
        ("allowLinkHosts", Value::Null),
        ("allowRelativeLinks", Value::Bool(false)),
        ("allowMediaHosts", Value::Null),
        ("allowRelativeMedias", Value::Bool(false)),
    ] {
        let call = (method.to_owned(), php_array![argument]);
        assert!(calls.contains(&call), "{method}");
    }
}

#[test]
fn testHtmlSanitizerDefaultConfig() {
    let container = create_container(None);

    let alias = |id: &str| container.get_alias(id).unwrap().to_string();
    assert_eq!("html_sanitizer.sanitizer.default", alias("html_sanitizer"));
    assert_sanitizer(&container, "default");
    assert_eq!(
        vec![("allowSafeElements".to_owned(), PhpArray::new())],
        method_calls(&container, "html_sanitizer.config.default")
    );

    // Named alias
    assert!(!container.has_alias(&format!("{HTML_SANITIZER_INTERFACE} $default")));

    // Default alias
    assert_eq!("html_sanitizer", alias(HTML_SANITIZER_INTERFACE));
}

#[test]
fn testDisabledSanitizerRegistersNoService() {
    let container = create_container(Some(php_array!["enabled" => false]));

    assert!(!container.has("html_sanitizer"));
}
