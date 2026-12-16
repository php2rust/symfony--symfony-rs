//! Port of Tests/Translation/TwigExtractorTest.php. The environment is a
//! `twig` service ([`EnvironmentObject`]) over an empty loader, with the
//! `TranslationExtension`; the test class's `CUSTOM_DOMAIN` constant is
//! one of the environment's constants (PHP finds the class constant).
//! The resources of the file tests are upstream's fixtures
//! (`Tests/Fixtures`).
//!
//! Upstream: symfony/twig-bridge Tests/Translation/TwigExtractorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's extensions are shared as Rc"
)]

use std::rc::Rc;
use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_translation::extractor::{ExtractorInterface, Resource};
use symfony_translation::identity_translator::IdentityTranslator;
use symfony_translation::message_catalogue::MessageCatalogue;
use symfony_twig_bridge::extension::TranslationExtension;
use symfony_twig_bridge::service::{EnvironmentObject, ExtensionObject, FilesystemLoaderObject};
use symfony_twig_bridge::translation::TwigExtractor;

/// `TwigExtractorTest::CUSTOM_DOMAIN`.
const CUSTOM_DOMAIN: &str = "domain";

/// `__DIR__.'/../Fixtures'`, in the upstream checkout.
fn fixtures_dir() -> Option<String> {
    let dir = format!(
        "{}/../../upstream/symfony/twig-bridge/Tests/Fixtures",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::path::Path::new(&dir).is_dir() {
        Some(dir)
    } else {
        eprintln!("skipped: {dir} is not fetched (scripts/fetch-upstream.sh)");
        None
    }
}

/// `new Environment(new ArrayLoader(), $options)` with
/// `addExtension(new TranslationExtension(new IdentityTranslator()))`.
fn environment(options: PhpArray) -> Arc<EnvironmentObject> {
    let loader = FilesystemLoaderObject::new(Vec::new(), None).unwrap();
    let twig = EnvironmentObject::new(Value::Object(Arc::new(loader)), options);
    twig.add_extension(Arc::new(ExtensionObject::new(
        TranslationExtension::CLASS,
        || {
            Ok(Rc::new(TranslationExtension::new(Some(Arc::new(
                IdentityTranslator::default(),
            )))))
        },
    )))
    .unwrap();
    twig.with_environment(|environment| {
        environment.core_options_mut().constants.push((
            b"Symfony\\Bridge\\Twig\\Tests\\Translation\\TwigExtractorTest::CUSTOM_DOMAIN".to_vec(),
            Value::from(CUSTOM_DOMAIN),
        ));
        Ok(())
    })
    .unwrap();
    twig
}

/// The options of `testExtract()` and `testExtractWithFiles()`.
fn options() -> PhpArray {
    php_array![
        "strict_variables" => true,
        "debug" => true,
        "cache" => false,
        "autoescape" => false,
    ]
}

/// `getExtractData()`.
#[rstest]
#[case::trans_filter(r#"{{ "new key" | trans() }}"#, &[("new key", "messages")])]
#[case::trans_filter_upper(r#"{{ "new key" | trans() | upper }}"#, &[("new key", "messages")])]
#[case::trans_filter_domain(r#"{{ "new key" | trans({}, "domain") }}"#, &[("new key", "domain")])]
#[case::trans_tag("{% trans %}new key{% endtrans %}", &[("new key", "messages")])]
#[case::trans_tag_spaces("{% trans %}  new key  {% endtrans %}", &[("new key", "messages")])]
#[case::trans_tag_domain(r#"{% trans from "domain" %}new key{% endtrans %}"#, &[("new key", "domain")])]
#[case::set_trans(r#"{% set foo = "new key" | trans %}"#, &[("new key", "messages")])]
#[case::ternary(
    r#"{{ 1 ? "new key" | trans : "another key" | trans }}"#,
    &[("new key", "messages"), ("another key", "messages")]
)]
#[case::t_trans(r#"{{ t("new key") | trans() }}"#, &[("new key", "messages")])]
#[case::set_t(r#"{% set foo = t("new key") %}"#, &[("new key", "messages")])]
#[case::t_domain(r#"{{ t("new key", {}, "domain") | trans() }}"#, &[("new key", "domain")])]
#[case::t_ternary(
    r#"{{ 1 ? t("new key") | trans : t("another key") | trans }}"#,
    &[("new key", "messages"), ("another key", "messages")]
)]
// make sure 'trans_default_domain' tag is supported
#[case::default_domain_filter(
    r#"{% trans_default_domain "domain" %}{{ "new key"|trans }}"#,
    &[("new key", "domain")]
)]
#[case::default_domain_tag(
    r#"{% trans_default_domain "domain" %}{% trans %}new key{% endtrans %}"#,
    &[("new key", "domain")]
)]
// make sure this works with twig's named arguments
#[case::named_domain(r#"{{ "new key" | trans(domain="domain") }}"#, &[("new key", "domain")])]
// make sure this works with const domain
#[case::constant_domain_filter(
    r#"{{ "new key" | trans({}, constant('Symfony\\Bridge\\Twig\\Tests\\Translation\\TwigExtractorTest::CUSTOM_DOMAIN')) }}"#,
    &[("new key", CUSTOM_DOMAIN)]
)]
#[case::constant_domain_tag(
    r"{% trans from constant('Symfony\\Bridge\\Twig\\Tests\\Translation\\TwigExtractorTest::CUSTOM_DOMAIN') %}new key{% endtrans %}",
    &[("new key", CUSTOM_DOMAIN)]
)]
#[case::constant_domain_t(
    r#"{{ t("new key", {}, constant('Symfony\\Bridge\\Twig\\Tests\\Translation\\TwigExtractorTest::CUSTOM_DOMAIN')) | trans() }}"#,
    &[("new key", CUSTOM_DOMAIN)]
)]
// concat translations
#[case::concat(r#"{{ ("new" ~ " key") | trans() }}"#, &[("new key", "messages")])]
#[case::concat_three(
    r#"{{ ("another " ~ "new " ~ "key") | trans() }}"#,
    &[("another new key", "messages")]
)]
#[case::concat_domain(r#"{{ ("new" ~ " key") | trans(domain="domain") }}"#, &[("new key", "domain")])]
#[case::concat_three_domain(
    r#"{{ ("another " ~ "new " ~ "key") | trans(domain="domain") }}"#,
    &[("another new key", "domain")]
)]
// if it has a variable or other expression, we cannot extract it
#[case::concat_variable(r#"{% set foo = "new" %} {{ ("new " ~ foo ~ "key") | trans() }}"#, &[])]
#[case::concat_trans(r#"{{ ("foo " ~ "new"|trans ~ "key") | trans() }}"#, &[("new", "messages")])]
fn testExtract(#[case] template: &str, #[case] messages: &[(&str, &str)]) {
    let extractor = TwigExtractor::new(environment(options()));
    extractor.set_prefix("prefix");
    let catalogue = MessageCatalogue::new("en", PhpArray::new());

    extractor
        .extract_template(template.as_bytes(), &catalogue)
        .unwrap();

    if messages.is_empty() {
        assert_eq!(PhpArray::new(), catalogue.all(None));
    }

    for (key, domain) in messages {
        assert!(catalogue.has(key.as_bytes(), domain.as_bytes()));
        assert_eq!(
            format!("prefix{key}").as_bytes(),
            catalogue.get(key.as_bytes(), domain.as_bytes()).as_bytes()
        );
    }
}

/// `resourcesWithSyntaxErrorsProvider()` (the `\SplFileInfo` case is the
/// path).
#[rstest]
#[case::directory("", php_array!["messages" => php_array!["Hi!" => "Hi!"]])]
#[case::syntax_error_file("/extractor/syntax_error.twig", PhpArray::new())]
#[case::syntax_error_file_info("/extractor/syntax_error.twig", PhpArray::new())]
fn testExtractSyntaxError(#[case] resource: &str, #[case] messages: PhpArray) {
    let Some(fixtures) = fixtures_dir() else {
        return;
    };
    let extractor = TwigExtractor::new(environment(PhpArray::new()));
    let catalogue = MessageCatalogue::new("en", PhpArray::new());

    extractor
        .extract(
            &Resource::Path(format!("{fixtures}{resource}").into_bytes()),
            &catalogue,
        )
        .unwrap();

    assert_eq!(messages, catalogue.all(None));
}

/// `resourceProvider()`: a path, or a list of one (the `\SplFileInfo`
/// and `\ArrayObject` cases are these).
#[rstest]
#[case::path(false)]
#[case::list(true)]
#[case::list_of_file_info(true)]
#[case::array_object(true)]
#[case::array_object_of_file_info(true)]
fn testExtractWithFiles(#[case] list: bool) {
    let Some(fixtures) = fixtures_dir() else {
        return;
    };
    let file = format!("{fixtures}/extractor/with_translations.html.twig").into_bytes();
    let resource = if list {
        Resource::Paths(vec![file])
    } else {
        Resource::Path(file)
    };
    let extractor = TwigExtractor::new(environment(options()));
    let catalogue = MessageCatalogue::new("en", PhpArray::new());

    extractor.extract(&resource, &catalogue).unwrap();

    assert!(catalogue.has(b"Hi!", b"messages"));
    assert_eq!(b"Hi!", catalogue.get(b"Hi!", b"messages").as_bytes());
}
