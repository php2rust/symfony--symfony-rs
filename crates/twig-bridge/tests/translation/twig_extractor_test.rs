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

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_translation::extractor::{ExtractorInterface, Resource};
use symfony_translation::identity_translator::IdentityTranslator;
use symfony_translation::message_catalogue::MessageCatalogue;
use symfony_twig_bridge::extension::translation_extension::definition::TranslationNodeVisitor;
use symfony_twig_bridge::extension::{FormExtension, TranslationExtension};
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
    environment_with(options, Vec::new())
}

/// [`environment`] with more extensions.
fn environment_with(options: PhpArray, extensions: Vec<ExtensionObject>) -> Arc<EnvironmentObject> {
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
    for extension in extensions {
        twig.add_extension(Arc::new(extension)).unwrap();
    }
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
#[case::trans_tag_percent("{% trans %}100%% new{% endtrans %}", &[("100% new", "messages")])]
#[case::trans_tag_value("{% trans %}%value%%% new{% endtrans %}", &[("%value%% new", "messages")])]
#[case::trans_tag_with(
    r#"{% trans with {"%value%": 5} from "domain" %}%value%%% new{% endtrans %}"#,
    &[("%value%% new", "domain")]
)]
#[case::trans_filter_percent(r#"{{ "100%% new" | trans }}"#, &[("100%% new", "messages")])]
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
// trans_html filter
#[case::trans_html(r#"{{ "new key" | trans_html({}) }}"#, &[("new key", "messages")])]
#[case::trans_html_domain(r#"{{ "new key" | trans_html({}, {}, "domain") }}"#, &[("new key", "domain")])]
#[case::trans_html_named_domain(
    r#"{{ "new key" | trans_html(domain="domain", tags={b: {tag: "strong"}}) }}"#,
    &[("new key", "domain")]
)]
#[case::trans_html_named_tags(
    r#"{{ "new key" | trans_html(tags={b: {tag: "strong"}}) }}"#,
    &[("new key", "messages")]
)]
#[case::trans_html_default_domain(
    r#"{% trans_default_domain "domain" %}{{ "new key" | trans_html({b: {tag: "strong"}}) }}"#,
    &[("new key", "domain")]
)]
#[case::trans_html_concat(
    r#"{{ ("new" ~ " key") | trans_html({}, domain="domain") }}"#,
    &[("new key", "domain")]
)]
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

/// `getExtractFormLabelsAndHelpData()`.
#[expect(clippy::too_many_lines, reason = "upstream's data provider")]
fn get_extract_form_labels_and_help_data() -> Vec<(&'static str, PhpArray)> {
    vec![
        (
            r#"{{ form_label(form.name, "new key", {label_attr: {class: "form-label"}}) }}"#,
            php_array!["messages" => php_array!["new key" => "new key"]],
        ),
        (
            r#"{{ form_label(form.name, "new key", {translation_domain: "domain"}) }}"#,
            php_array!["domain" => php_array!["new key" => "new key"]],
        ),
        (
            r#"{{ form_label(form.name, "new key", {translation_domain: null}) }}"#,
            php_array!["messages" => php_array!["new key" => "new key"]],
        ),
        (
            r#"{{ form_label(form.name, "new key", {translation_domain: domain}) }}"#,
            php_array![TranslationNodeVisitor::UNDEFINED_DOMAIN => php_array!["new key" => "new key"]],
        ),
        (
            r#"{{ form_label(form.name, "new key", {translation_domain: false}) }}"#,
            PhpArray::new(),
        ),
        (
            r#"{% trans_default_domain "domain" %}{{ form_label(form.name, "new key") }}"#,
            php_array!["messages" => php_array!["new key" => "new key"]],
        ),
        (
            r#"{{ form_label(form.name, null, {label: "new key"}) }}"#,
            php_array!["messages" => php_array!["new key" => "new key"]],
        ),
        (
            r#"{{ form_label(form.name, "", {label: "new key"}) }}"#,
            php_array!["messages" => php_array!["new key" => "new key"]],
        ),
        (
            r#"{{ form_label(form.name, label, {label: "new key"}) }}"#,
            php_array!["messages" => php_array!["new key" => "new key"]],
        ),
        (
            r#"{{ form_label(form.name, "new key", {label: "other key"}) }}"#,
            php_array!["messages" => php_array!["new key" => "new key"]],
        ),
        ("{{ form_label(form.name, label) }}", PhpArray::new()),
        ("{{ form_label(form.name, false) }}", PhpArray::new()),
        (
            r#"{{ form_row(form.name, {label: "new key"}) }}"#,
            php_array!["messages" => php_array!["new key" => "new key"]],
        ),
        (
            r#"{{ form_row(form.name, {label: "new key", translation_domain: "domain"}) }}"#,
            php_array!["domain" => php_array!["new key" => "new key"]],
        ),
        ("{{ form_row(form.name, {label: false}) }}", PhpArray::new()),
        (
            r#"{{ form_row(form.name, options|merge({label: "new key"})) }}"#,
            PhpArray::new(),
        ),
        (
            r#"{{ form_widget(form.save, {label: "new key"}) }}"#,
            php_array!["messages" => php_array!["new key" => "new key"]],
        ),
        (
            r#"{{ form_help(form.name, {label: "new key"}) }}"#,
            PhpArray::new(),
        ),
        (
            r#"{{ form_help(form.name, {help: "new key"}) }}"#,
            php_array!["messages" => php_array!["new key" => "new key"]],
        ),
        (
            r#"{{ form_help(form.name, {help: "new key", translation_domain: "domain"}) }}"#,
            php_array!["domain" => php_array!["new key" => "new key"]],
        ),
        (
            r#"{{ form_help(form.name, {help: "new key", translation_domain: false}) }}"#,
            PhpArray::new(),
        ),
        (
            r#"{% trans_default_domain "domain" %}{{ form_help(form.name, {help: "new key"}) }}"#,
            php_array!["messages" => php_array!["new key" => "new key"]],
        ),
        ("{{ form_help(form.name, {help: help}) }}", PhpArray::new()),
        (
            r#"{{ form_row(form.name, {label: "new key", help: "another key"}) }}"#,
            php_array!["messages" => php_array!["new key" => "new key", "another key" => "another key"]],
        ),
        (
            r#"{{ form_row(form.name, {label: "new key", help: "another key", translation_domain: "domain"}) }}"#,
            php_array!["domain" => php_array!["new key" => "new key", "another key" => "another key"]],
        ),
        (
            r#"{{ form_row(form.name, {help: "new key", translation_domain: false}) }}"#,
            PhpArray::new(),
        ),
        (
            r#"{{ form_label(form.name, null, {help: "new key"}) }}"#,
            PhpArray::new(),
        ),
        (
            r#"{{ form_widget(form.name, {help: "new key"}) }}"#,
            PhpArray::new(),
        ),
        (
            r#"{{ form_errors(form.name, {label: "new key", help: "another key"}) }}"#,
            PhpArray::new(),
        ),
    ]
}

#[test]
fn testExtractFormLabelsAndHelp() {
    for (template, messages) in get_extract_form_labels_and_help_data() {
        let form = ExtensionObject::new(FormExtension::CLASS, || {
            Ok(Rc::new(FormExtension::new(None)))
        });
        let twig = environment_with(options(), vec![form]);

        let extractor = TwigExtractor::new(twig);
        let catalogue = MessageCatalogue::new("en", PhpArray::new());

        extractor
            .extract_template(template.as_bytes(), &catalogue)
            .unwrap();

        assert_eq!(messages, catalogue.all(None), "{template}");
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
