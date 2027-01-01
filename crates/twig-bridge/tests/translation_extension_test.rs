//! Port of Tests/Extension/TranslationExtensionTest.php.
//!
//! Templates compile to Rust ahead of time: build.rs compiles the
//! templates of these tests (`tests/fixtures/translation/templates.json`,
//! taken from the PHP file) with the translation extension, and
//! [`get_template`] finds a set by the code of its `index` template. The
//! tests of syntax errors and of nodes parse their template here.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/TranslationExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions and loaders as Rc"
)]

use std::collections::HashSet;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::StringableObject;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, php_array};
use rstest::rstest;
use symfony_translation::identity_translator::IdentityTranslator;
use symfony_translation::pseudo_localization_translator::{Options, PseudoLocalizationTranslator};
use symfony_translation::{ArrayLoader, HtmlTranslator, Translator};
use symfony_translation_contracts::translatable_object::TranslatableObject;
use symfony_translation_contracts::{TranslatableInterface, TranslatorInterface};
use symfony_twig_bridge::extension::TranslationExtension;
use symfony_twig_bridge::extension::translation_extension::definition;
use twig::extension::Extension;
use twig::loader::{ArrayLoader as TwigArrayLoader, CompiledLoader};
use twig::{Environment, EnvironmentOptions, Node, NodeClass, Source, compiler};

use crate::engine;

/// The compiled template sets (build.rs).
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::absolute_paths,
    reason = "build.rs output (compiled Twig templates)"
)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/translation_templates.rs"));
}

/// `new Environment($loader, ['debug' => true, 'cache' => false])` with
/// `new TranslationExtension($translator)`.
fn environment(translator: Option<Arc<dyn TranslatorInterface>>) -> Environment {
    let translator =
        translator.unwrap_or_else(|| Arc::new(translator_en()) as Arc<dyn TranslatorInterface>);
    let extensions: Vec<Rc<dyn Extension>> =
        vec![Rc::new(TranslationExtension::new(Some(translator)))];
    Environment::with_options(
        extensions,
        EnvironmentOptions {
            debug: true,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap()
}

/// `new Translator('en')`.
fn translator_en() -> Translator {
    Translator::new("en", None, None, false, PhpArray::new()).unwrap()
}

/// `getTemplate($template, $translator)`: the environment with the
/// compiled set whose `index` template is `templates[0]` (`index`, then
/// `base`).
fn get_template(
    templates: &[(&'static str, &'static str)],
    translator: Option<Arc<dyn TranslatorInterface>>,
) -> Environment {
    let twig = environment(translator);
    set_template(&twig, templates);
    twig
}

/// Gives the environment the compiled set of `templates`.
fn set_template(twig: &Environment, templates: &[(&'static str, &'static str)]) {
    let index = templates
        .iter()
        .find(|(name, _)| *name == "index")
        .map(|(_, code)| *code)
        .unwrap();
    let compiled = generated::SETS
        .iter()
        .find(|(code, _)| *code == index)
        .map_or_else(
            || panic!("not compiled by build.rs (templates.json): {index}"),
            |(_, compiled)| compiled.to_vec(),
        );
    let loader = TwigArrayLoader::new(templates.to_vec());
    engine::set_loader(
        twig,
        Rc::new(CompiledLoader::new(Rc::new(loader), compiled)),
    );
}

/// `$this->getTemplate($template)->render($variables)`.
fn render(template: &'static str, variables: PhpArray) -> String {
    render_with(&[("index", template)], None, variables)
}

fn render_with(
    templates: &[(&'static str, &'static str)],
    translator: Option<Arc<dyn TranslatorInterface>>,
    variables: PhpArray,
) -> String {
    let twig = get_template(templates, translator);
    let output = twig
        .render(b"index", variables)
        .unwrap_or_else(|e| panic!("{templates:?}: {e}"));
    String::from_utf8(output).unwrap()
}

/// The message of the error of compiling `template` as `index`.
fn compile_error(template: &str) -> String {
    let twig = environment(None);
    let error = compiler::compile_set(&twig, &[(b"index".to_vec(), template.as_bytes().to_vec())])
        .expect_err(template);
    String::from_utf8_lossy(error.message()).into_owned()
}

#[test]
fn testEscaping() {
    let output = render(
        "{% trans %}Percent: %value%%% (%msg%){% endtrans %}",
        php_array! { "value" => 12, "msg" => "approx." },
    );

    assert_eq!("Percent: 12% (approx.)", output);
}

/// `getTransTests()`.
#[expect(clippy::too_many_lines, reason = "upstream's data provider")]
fn get_trans_tests() -> Vec<(&'static str, &'static str, PhpArray)> {
    vec![
        // trans tag
        ("{% trans %}Hello{% endtrans %}", "Hello", PhpArray::new()),
        (
            "{% trans %}%name%{% endtrans %}",
            "Symfony",
            php_array! { "name" => "Symfony" },
        ),
        (
            "{% trans from elsewhere %}Hello{% endtrans %}",
            "Hello",
            PhpArray::new(),
        ),
        (
            "{% trans %}Hello %name%{% endtrans %}",
            "Hello Symfony",
            php_array! { "name" => "Symfony" },
        ),
        (
            "{% trans with { '%name%': 'Symfony' } %}Hello %name%{% endtrans %}",
            "Hello Symfony",
            PhpArray::new(),
        ),
        (
            "{% set vars = { '%name%': 'Symfony' } %}{% trans with vars %}Hello %name%{% endtrans %}",
            "Hello Symfony",
            PhpArray::new(),
        ),
        (
            "{% trans into \"fr\"%}Hello{% endtrans %}",
            "Hello",
            PhpArray::new(),
        ),
        // trans with count
        (
            "{% trans from \"messages\" %}{0} There is no apples|{1} There is one apple|]1,Inf] There is %count% apples{% endtrans %}",
            "There is no apples",
            php_array! { "count" => 0 },
        ),
        (
            "{% trans %}{0} There is no apples|{1} There is one apple|]1,Inf] There is %count% apples{% endtrans %}",
            "There is 5 apples",
            php_array! { "count" => 5 },
        ),
        (
            "{% trans %}{0} There is no apples|{1} There is one apple|]1,Inf] There is %count% apples (%name%){% endtrans %}",
            "There is 5 apples (Symfony)",
            php_array! { "count" => 5, "name" => "Symfony" },
        ),
        (
            "{% trans with { '%name%': 'Symfony' } %}{0} There is no apples|{1} There is one apple|]1,Inf] There is %count% apples (%name%){% endtrans %}",
            "There is 5 apples (Symfony)",
            php_array! { "count" => 5 },
        ),
        (
            "{% trans into \"fr\"%}{0} There is no apples|{1} There is one apple|]1,Inf] There is %count% apples{% endtrans %}",
            "There is no apples",
            php_array! { "count" => 0 },
        ),
        (
            "{% trans count 5 into \"fr\"%}{0} There is no apples|{1} There is one apple|]1,Inf] There is %count% apples{% endtrans %}",
            "There is 5 apples",
            PhpArray::new(),
        ),
        // trans filter
        ("{{ \"Hello\"|trans }}", "Hello", PhpArray::new()),
        (
            "{{ name|trans }}",
            "Symfony",
            php_array! { "name" => "Symfony" },
        ),
        (
            "{{ hello|trans({ '%name%': 'Symfony' }) }}",
            "Hello Symfony",
            php_array! { "hello" => "Hello %name%" },
        ),
        (
            "{% set vars = { '%name%': 'Symfony' } %}{{ hello|trans(vars) }}",
            "Hello Symfony",
            php_array! { "hello" => "Hello %name%" },
        ),
        (
            "{{ \"Hello\"|trans({}, \"messages\", \"fr\") }}",
            "Hello",
            PhpArray::new(),
        ),
        // trans filter with count
        (
            "{{ \"{0} There is no apples|{1} There is one apple|]1,Inf] There is %count% apples\"|trans(count=count) }}",
            "There is 5 apples",
            php_array! { "count" => 5 },
        ),
        (
            "{{ text|trans(count=5, arguments={'%name%': 'Symfony'}) }}",
            "There is 5 apples (Symfony)",
            php_array! { "text" => "{0} There is no apples|{1} There is one apple|]1,Inf] There is %count% apples (%name%)" },
        ),
        (
            "{{ \"{0} There is no apples|{1} There is one apple|]1,Inf] There is %count% apples\"|trans({}, \"messages\", \"fr\", count) }}",
            "There is 5 apples",
            php_array! { "count" => 5 },
        ),
        // trans filter with null message
        ("{{ null|trans }}", "", PhpArray::new()),
        ("{{ foo|trans }}", "", php_array! { "foo" => Value::Null }),
        // trans object
        ("{{ t(\"\")|trans }}", "", PhpArray::new()),
        ("{{ t(\"Hello\")|trans }}", "Hello", PhpArray::new()),
        (
            "{{ t(name)|trans }}",
            "Symfony",
            php_array! { "name" => "Symfony" },
        ),
        (
            "{{ t(hello, { '%name%': 'Symfony' })|trans }}",
            "Hello Symfony",
            php_array! { "hello" => "Hello %name%" },
        ),
        (
            "{% set vars = { '%name%': 'Symfony' } %}{{ t(hello, vars)|trans }}",
            "Hello Symfony",
            php_array! { "hello" => "Hello %name%" },
        ),
        ("{{ t(\"Hello\")|trans(\"fr\") }}", "Hello", PhpArray::new()),
        (
            "{{ t(\"Hello\")|trans(locale=\"fr\") }}",
            "Hello",
            PhpArray::new(),
        ),
        (
            "{{ t(\"Hello\", {}, \"messages\")|trans(locale=\"fr\") }}",
            "Hello",
            PhpArray::new(),
        ),
        // trans object with count
        (
            "{{ t(\"{0} There is no apples|{1} There is one apple|]1,Inf] There is %count% apples\", {'%count%': count})|trans }}",
            "There is 5 apples",
            php_array! { "count" => 5 },
        ),
    ]
}

#[test]
fn testTrans() {
    for (template, expected, variables) in get_trans_tests() {
        assert_eq!(expected, render(template, variables), "{template}");
    }
}

#[test]
fn testTransUnknownKeyword() {
    assert_eq!(
        "Unexpected token. Twig was looking for the \"with\", \"from\", or \"into\" keyword in \"index\" at line 3.",
        compile_error("{% trans \n\nfoo %}{% endtrans %}")
    );
}

#[test]
fn testTransComplexBody() {
    assert_eq!(
        "A message inside a trans tag must be a simple text in \"index\" at line 2.",
        compile_error("{% trans %}\n{{ 1 + 2 }}{% endtrans %}")
    );
}

/// The translator of the default domain tests: `foo` in the `messages`,
/// `custom` and `foo` domains (and `extra`).
fn domain_translator(extra: &[(&str, &str, &str)]) -> Arc<dyn TranslatorInterface> {
    let translator = translator_en();
    translator.add_loader("array", Arc::new(ArrayLoader));
    let resources = [
        ("foo (messages)", "en", None),
        ("foo (custom)", "en", Some("custom")),
        ("foo (foo)", "en", Some("foo")),
    ];
    for (message, locale, domain) in resources {
        translator
            .add_resource(
                "array",
                Value::Array(php_array! { "foo" => message }),
                locale,
                domain,
            )
            .unwrap();
    }
    for (message, locale, domain) in extra {
        translator
            .add_resource(
                "array",
                Value::Array(php_array! { "foo" => *message }),
                locale,
                Some(domain),
            )
            .unwrap();
    }
    Arc::new(translator)
}

/// The translator of the `for _self` tests: `key` in each domain.
fn key_translator(resources: &[(&str, Option<&str>)]) -> Arc<dyn TranslatorInterface> {
    let translator = translator_en();
    translator.add_loader("array", Arc::new(ArrayLoader));
    for (message, domain) in resources {
        translator
            .add_resource(
                "array",
                Value::Array(php_array! { "key" => *message }),
                "en",
                *domain,
            )
            .unwrap();
    }
    Arc::new(translator)
}

const BASE: &str = "
                {%- block content \"\" %}
            ";

#[test]
fn testDefaultTranslationDomain() {
    let templates = [
        (
            "index",
            "
                {%- extends \"base\" %}

                {%- trans_default_domain \"foo\" %}

                {%- block content %}
                    {%- trans %}foo{% endtrans %}
                    {%- trans from \"custom\" %}foo{% endtrans %}
                    {{- \"foo\"|trans }}
                    {{- \"foo\"|trans({}, \"custom\") }}
                    {{- \"foo\"|trans(count=1) }}
                    {{- \"foo\"|trans({\"%count%\":1}, \"custom\") }}
                {% endblock %}
            ",
        ),
        ("base", BASE),
    ];

    let output = render_with(&templates, Some(domain_translator(&[])), PhpArray::new());

    assert_eq!(
        "foo (foo)foo (custom)foo (foo)foo (custom)foo (foo)foo (custom)",
        output.trim()
    );
}

#[test]
fn testDefaultTranslationDomainWithNamedArguments() {
    let templates = [
        (
            "index",
            "
                {%- trans_default_domain \"foo\" %}

                {%- block content %}
                    {{- \"foo\"|trans(arguments = {}, domain = \"custom\") }}
                    {{- \"foo\"|trans(count = 1) }}
                    {{- \"foo\"|trans(count = 1, arguments = {}, domain = \"custom\") }}
                    {{- \"foo\"|trans({}, domain = \"custom\") }}
                    {{- \"foo\"|trans({}, \"custom\", locale = \"fr\") }}
                    {{- \"foo\"|trans(arguments = {\"%count%\":1}, domain = \"custom\") }}
                    {{- \"foo\"|trans({\"%count%\":1}, \"custom\", locale = \"fr\") }}
                {% endblock %}
            ",
        ),
        ("base", BASE),
    ];

    let translator = domain_translator(&[("foo (fr)", "fr", "custom")]);
    let output = render_with(&templates, Some(translator), PhpArray::new());

    assert_eq!(
        "foo (custom)foo (foo)foo (custom)foo (custom)foo (fr)foo (custom)foo (fr)",
        output.trim()
    );
}

#[test]
fn testDefaultTranslationDomainWithExpression() {
    let templates = [
        (
            "index",
            "
                {%- extends \"base\" %}

                {%- trans_default_domain custom_domain %}

                {%- block content %}
                    {{- \"foo\"|trans }}
                {%- endblock %}
            ",
        ),
        ("base", BASE),
    ];

    let output = render_with(
        &templates,
        Some(domain_translator(&[])),
        php_array! { "custom_domain" => "foo" },
    );

    assert_eq!("foo (foo)", output.trim());
}

#[test]
fn testDefaultTranslationDomainWithExpressionAndInheritance() {
    let templates = [
        (
            "index",
            "
                {%- extends \"base\" %}

                {%- trans_default_domain foo_domain %}

                {%- block content %}
                    {{- \"foo\"|trans }}
                {%- endblock %}
            ",
        ),
        (
            "base",
            "
                {%- trans_default_domain custom_domain %}

                {{- \"foo\"|trans }}
                {%- block content \"\" %}
                {{- \"foo\"|trans }}
            ",
        ),
    ];

    let output = render_with(
        &templates,
        Some(domain_translator(&[])),
        php_array! { "foo_domain" => "foo", "custom_domain" => "custom" },
    );

    assert_eq!("foo (custom)foo (foo)foo (custom)", output.trim());
}

#[test]
fn testForSelfDefaultTranslationDomain() {
    // another template, with its own "for _self" that applies to its own trans calls only
    let templates = [
        (
            "index",
            r#"
                {%- trans_default_domain "foo" for _self -%}
                1. {{ "key"|trans -}}{{" "-}}
                2. {% trans %}key{% endtrans %}{{" "-}}
                {%- embed "embedded.html.twig" -%}
                    {%- block content -%}
                    3. {{ "key"|trans }}{{" "-}}
                    {%- endblock -%}
                {%- endembed %}
            "#,
        ),
        (
            "embedded.html.twig",
            r#"
                {%- trans_default_domain "bar" for _self -%}
                {%- block content "" -%}
                4. {{ "key"|trans -}}
            "#,
        ),
    ];
    let translator = key_translator(&[
        ("key-messages", None),
        ("key-foo", Some("foo")),
        ("key-bar", Some("bar")),
    ]);

    let output = render_with(&templates, Some(translator), PhpArray::new());

    assert_eq!("1. key-foo 2. key-foo 3. key-foo 4. key-bar", output.trim());
}

#[test]
fn testForSelfDefaultTranslationDomainWithNestedEmbed() {
    // the trans call below is written in another template and must not be affected
    let templates = [
        (
            "index",
            r#"
                {%- trans_default_domain "foo" for _self -%}
                {%- embed "outer_embed.html.twig" -%}
                    {%- block content -%}
                        1. {{ "key"|trans -}}{{" "-}}
                        {%- embed "inner_embed.html.twig" -%}
                            {%- block inner -%}
                            2. {{ "key"|trans }}{{" "-}}
                            {%- endblock -%}
                        {%- endembed -%}
                    {%- endblock -%}
                {%- endembed -%}
            "#,
        ),
        (
            "outer_embed.html.twig",
            r#"
                {%- block content "" -%}
            "#,
        ),
        (
            "inner_embed.html.twig",
            r#"
                {%- block inner "" -%}
                3. {{ "key"|trans -}}
            "#,
        ),
    ];
    let translator = key_translator(&[("key-messages", None), ("key-foo", Some("foo"))]);

    let output = render_with(&templates, Some(translator), PhpArray::new());

    assert_eq!("1. key-foo 2. key-foo 3. key-messages", output.trim());
}

#[test]
fn testForSelfDefaultTranslationDomainAppliesToMacros() {
    let templates = [(
        "index",
        r#"
            {%- trans_default_domain "foo" for _self -%}
            {{- _self.one() }} {{ _self.two() -}}
            {%- macro one() -%}
                1. {{ "key"|trans -}}
            {%- endmacro -%}
            {%- macro two() -%}
                2. {{ "key"|trans -}}
            {%- endmacro -%}
        "#,
    )];
    let translator = key_translator(&[("key-messages", None), ("key-foo", Some("foo"))]);

    let output = render_with(&templates, Some(translator), PhpArray::new());

    assert_eq!("1. key-foo 2. key-foo", output.trim());
}

#[test]
fn testForSelfDefaultTranslationDomainAppliesToInheritedBlocks() {
    let templates = [
        (
            "index",
            r#"
                {%- extends "layout.html.twig" -%}
                {%- trans_default_domain "foo" for _self -%}
                {%- block content -%}{{ "key"|trans }}{%- endblock -%}
            "#,
        ),
        ("layout.html.twig", r#"{% block content "" %}"#),
    ];
    let translator = key_translator(&[("key-messages", None), ("key-foo", Some("foo"))]);

    let output = render_with(&templates, Some(translator), PhpArray::new());

    assert_eq!("key-foo", output.trim());
}

#[test]
fn testForSelfDefaultTranslationDomainDoesNotLeakIntoIncludedTemplates() {
    let templates = [
        (
            "index",
            r#"{% trans_default_domain "foo" for _self %}{% include "included.html.twig" %}"#,
        ),
        ("included.html.twig", r#"{{ "key"|trans }}"#),
    ];
    let translator = key_translator(&[("key-messages", None), ("key-foo", Some("foo"))]);

    let output = render_with(&templates, Some(translator), PhpArray::new());

    assert_eq!("key-messages", output.trim());
}

#[test]
fn testForSelfDefaultTranslationDomainPrecedence() {
    // a scoped trans_default_domain wins over "for _self", an explicit domain wins over both
    let templates = [(
        "index",
        r#"
            {%- trans_default_domain "foo" for _self -%}
            1. {{ "key"|trans -}}{{" "-}}
            2. {{ "key"|trans({}, "explicit") -}}{{" "-}}
            {%- trans_default_domain "bar" -%}
            3. {{ "key"|trans -}}{{" "-}}
            4. {{ "key"|trans({}, "explicit") -}}{{" "-}}
            {%- trans_default_domain "baz" -%}
            5. {{ "key"|trans -}}{{" "-}}
            6. {{ "key"|trans({}, "explicit") -}}
        "#,
    )];
    let translator = key_translator(&[
        ("key-messages", None),
        ("key-foo", Some("foo")),
        ("key-bar", Some("bar")),
        ("key-baz", Some("baz")),
        ("key-explicit", Some("explicit")),
    ]);

    let output = render_with(&templates, Some(translator), PhpArray::new());

    assert_eq!(
        "1. key-foo 2. key-explicit 3. key-bar 4. key-explicit 5. key-baz 6. key-explicit",
        output.trim()
    );
}

#[test]
fn testForSelfDefaultTranslationDomainCanBeOverriddenInsideAnEmbed() {
    let templates = [
        (
            "index",
            r#"
                {%- trans_default_domain "foo" for _self -%}
                {%- embed "embedded.html.twig" -%}
                    {%- block content -%}
                        {%- trans_default_domain "bar" -%}
                        {{- "key"|trans -}}
                    {%- endblock -%}
                {%- endembed -%}
            "#,
        ),
        ("embedded.html.twig", r#"{% block content "" %}"#),
    ];
    let translator = key_translator(&[("key-foo", Some("foo")), ("key-bar", Some("bar"))]);

    let output = render_with(&templates, Some(translator), PhpArray::new());

    assert_eq!("key-bar", output.trim());
}

#[test]
fn testForSelfDefaultTranslationDomainAppliesToCallsBeforeDeclaration() {
    let templates = [(
        "index",
        r#"
            1. {{ "key"|trans -}}{{" "-}}
            {%- trans_default_domain "foo" for _self -%}
            2. {{ "key"|trans -}}
        "#,
    )];
    let translator = key_translator(&[("key-messages", None), ("key-foo", Some("foo"))]);

    let output = render_with(&templates, Some(translator), PhpArray::new());

    assert_eq!("1. key-foo 2. key-foo", output.trim());
}

/// The environment of `$twig->parse($twig->tokenize(...))`: the nodes of
/// `index`, and the extension.
fn parse(templates: &[(&str, &str)]) -> (Rc<TranslationExtension>, Result<Node, twig::Error>) {
    let extension = Rc::new(TranslationExtension::new(Some(Arc::new(translator_en()))));
    let twig = Environment::with_options(
        vec![Rc::clone(&extension) as Rc<dyn Extension>],
        EnvironmentOptions {
            debug: true,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();
    extension.get_translation_node_visitor().enable();
    let result = parse_with(&twig, templates[0].1);
    (extension, result)
}

fn parse_with(twig: &Environment, code: &str) -> Result<Node, twig::Error> {
    twig.parse(twig.tokenize(Source::new(code, "index"))?)
}

#[test]
fn testForSelfDefaultTranslationDomainIsExtracted() {
    let (extension, module) = parse(&[(
        "index",
        r#"
                {%- trans_default_domain "foo" for _self -%}
                {{ "outer"|trans }}
                {%- embed "embedded.html.twig" -%}
                    {%- block content -%}{{ "embedded"|trans }}{%- endblock -%}
                {%- endembed -%}
            "#,
    )]);
    module.unwrap();

    let message = |message: &str| (Some(message.as_bytes().to_vec()), Some(b"foo".to_vec()));
    assert_eq!(
        vec![message("embedded"), message("outer")],
        extension.get_translation_node_visitor().get_messages()
    );
}

#[test]
fn testForSelfWithNonConstantDomainThrows() {
    assert!(
        compile_error("{% trans_default_domain domain for _self %}").contains(
            "The \"for _self\" modifier of the \"trans_default_domain\" tag requires a constant domain"
        )
    );
}

#[rstest]
#[case("42", "int")]
#[case("false", "bool")]
#[case("null", "null")]
fn testForSelfWithNonStringDomainThrows(#[case] domain: &str, #[case] r#type: &str) {
    assert!(
        compile_error(&format!(
            "{{% trans_default_domain {domain} for _self %}}{{{{ \"key\"|trans }}}}"
        ))
        .contains(&format!(
            "The \"for _self\" modifier of the \"trans_default_domain\" tag requires a string domain, \"{type}\" given"
        ))
    );
}

#[rstest]
#[case::block(r#"{% block content %}{% trans_default_domain "foo" for _self %}{{ "key"|trans }}{% endblock %}"#)]
#[case::macro_(
    r#"{% macro m() %}{% trans_default_domain "foo" for _self %}{{ "key"|trans }}{% endmacro %}"#
)]
#[case::if_(
    r#"{% if true %}{% trans_default_domain "foo" for _self %}{{ "key"|trans }}{% endif %}"#
)]
#[case::for_(
    r#"{% for i in 1..2 %}{% trans_default_domain "foo" for _self %}{{ "key"|trans }}{% endfor %}"#
)]
fn testForSelfOutsideTheRoot(#[case] template: &str) {
    let ((_, module), deprecations) =
        symfony_deprecation_contracts::collect(|| parse(&[("index", template)]));
    module.unwrap();

    assert!(deprecations.iter().any(|deprecation| {
        String::from_utf8_lossy(&deprecation.message)
            == "Since twig/twig 3.28: Using the \"trans_default_domain\" tag outside the root of a template is deprecated in index at line 1."
    }));
}

#[test]
fn testForSelfDeclaredTwiceThrows() {
    assert!(
        compile_error(
            "{% trans_default_domain \"foo\" for _self %}{% trans_default_domain \"bar\" for _self %}"
        )
        .contains(
            "The \"trans_default_domain\" tag can be used with \"for _self\" only once per template"
        )
    );
}

#[test]
fn testForSelfStoresTheDomainOnItsNode() {
    let (_, module) = parse(&[(
        "index",
        "{% trans_default_domain \"foo\" for _self %}{{ \"key\"|trans }}",
    )]);
    let module = module.unwrap();
    let node = module
        .get_node("body")
        .unwrap()
        .get_node(0i64)
        .unwrap()
        .get_node(0i64)
        .unwrap();

    assert!(!module.has_attr("trans_default_domain_for_self"));
    // assertInstanceOf(TransDefaultDomainForSelfNode::class, $node)
    assert!(node.is(NodeClass::ConfigNode));
    assert_eq!(
        Some(definition::TRANS_DEFAULT_DOMAIN_FOR_SELF_NODE.as_bytes()),
        node.attr_bytes("class").as_deref()
    );
    assert_eq!(
        Some(b"foo".as_slice()),
        node.attr_bytes("domain").as_deref()
    );
}

#[test]
fn testAFailingTemplateDoesNotLeakItsDomainIntoTheNextOne() {
    let twig = environment(None);

    compiler::compile_set(
        &twig,
        &[(
            b"broken".to_vec(),
            b"{% trans_default_domain \"foo\" for _self %}{% trans_default_domain \"foo\" for _self %}"
                .to_vec(),
        )],
    )
    .expect_err("The template is expected to fail.");

    let source = compiler::compile_set(
        &twig,
        &[(b"other".to_vec(), b"{{ \"key\"|trans }}".to_vec())],
    )
    .unwrap();

    assert!(!source.contains("foo"));
}

#[test]
fn testForSelfInsideEmbedThrows() {
    assert!(
        compile_error(
            "{% embed \"layout.html.twig\" %}{% trans_default_domain \"foo\" for _self %}{% block content %}{% endblock %}{% endembed %}"
        )
        .contains(
            "The \"trans_default_domain\" tag cannot be used with \"for _self\" inside an \"embed\" tag"
        )
    );
}

#[test]
fn testForSelfAfterEmbedThrows() {
    assert!(
        compile_error(
            "{% embed \"layout.html.twig\" %}{% block content %}{% endblock %}{% endembed %}{% trans_default_domain \"foo\" for _self %}"
        )
        .contains(
            "The \"trans_default_domain\" tag must be used with \"for _self\" before any \"embed\" tag"
        )
    );
}

/// `getTransHtmlTranslator()`.
fn trans_html_translator() -> Arc<dyn TranslatorInterface> {
    let translator = translator_en();
    translator.add_loader("array", Arc::new(ArrayLoader));
    let resources = [
        (
            php_array! {
                "hello" => "Hello <strong>%name%</strong>!",
                "plain" => "Tom & Jerry <3",
                "xss" => "<script>alert(1)</script> and <b>bold</b>",
                "outer" => "Outer: %inner%",
                "inner" => "<b>%name%</b>",
                "two_params" => "%first% %second%",
                "unclosed" => "Hello <strong>%name%",
                "apples" => "{1} <b>one</b> apple|]1,Inf[ <b>%count%</b> apples",
            },
            "en",
            None,
        ),
        (
            php_array! { "hello" => "Hi <strong>%name%</strong>!" },
            "en",
            Some("custom"),
        ),
        (
            php_array! { "hello" => "Bonjour <strong>%name%</strong> !" },
            "fr",
            None,
        ),
    ];
    for (messages, locale, domain) in resources {
        translator
            .add_resource("array", Value::Array(messages), locale, domain)
            .unwrap();
    }
    Arc::new(translator)
}

type Trans = fn(&dyn TranslatorInterface, Option<&str>) -> Result<PhpString, Thrown>;

/// `new class implements TranslatableInterface`.
struct OtherTranslatable(Trans);

impl TranslatableInterface for OtherTranslatable {
    fn trans(
        &self,
        translator: &dyn TranslatorInterface,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        (self.0)(translator, locale)
    }
}

fn other_translatable(trans: Trans) -> Value {
    TranslatableObject::new(
        "Symfony\\Contracts\\Translation\\TranslatableInterface@anonymous",
        Arc::new(OtherTranslatable(trans)),
    )
    .value()
}

/// `getTransHtmlTests()`.
fn get_trans_html_tests() -> Vec<(&'static str, &'static str, PhpArray)> {
    vec![
        // tag with attributes
        (
            "{{ 'hello'|trans_html({ strong: { tag: 'span', attr: { class: 'underline' } } }, { '%name%': 'Fabien' }) }}",
            r#"Hello <span class="underline">Fabien</span>!"#,
            PhpArray::new(),
        ),
        // attribute value from a variable is escaped
        (
            "{{ 'hello'|trans_html({ strong: { tag: 'a', attr: { href: url } } }, { '%name%': 'Fabien' }) }}",
            r#"Hello <a href="&quot; onclick=&quot;alert(1)">Fabien</a>!"#,
            php_array! { "url" => "\" onclick=\"alert(1)" },
        ),
        // HTML in the translation is escaped
        (
            "{{ 'xss'|trans_html(tags: { b: { tag: 'strong' } }) }}",
            "&lt;script&gt;alert(1)&lt;/script&gt; and <strong>bold</strong>",
            PhpArray::new(),
        ),
        // no arguments
        (
            "{{ 'plain'|trans_html({}) }}",
            "Tom &amp; Jerry &lt;3",
            PhpArray::new(),
        ),
        // empty message
        ("{{ ''|trans_html({}) }}", "", PhpArray::new()),
        // null message
        ("{{ null|trans_html({}) }}", "", PhpArray::new()),
        // stringable message
        (
            "{{ message|trans_html({ strong: { tag: 'b' } }, { '%name%': 'Fabien' }) }}",
            "Hello <b>Fabien</b>!",
            php_array! { "message" => StringableObject::object("class@anonymous", "hello") },
        ),
        // markup parameter is not escaped
        (
            "{% set inner %}{{ 'inner'|trans_html({ b: { tag: 'em' } }, { '%name%': '<x>' }) }}{% endset %}{{ 'outer'|trans_html({}, { '%inner%': inner }) }}",
            "Outer: <em>&lt;x&gt;</em>",
            PhpArray::new(),
        ),
        // nested trans_html result is escaped
        (
            "{{ 'outer'|trans_html({}, { '%inner%': 'inner'|trans_html({ b: { tag: 'em' } }, { '%name%': 'x' }) }) }}",
            "Outer: &lt;em&gt;x&lt;/em&gt;",
            PhpArray::new(),
        ),
        // markup parameter with a declared tag is kept as is
        (
            "{% set inner %}<b>x</b>{% endset %}{{ 'outer'|trans_html({ b: { tag: 'strong' } }, { '%inner%': inner }) }}",
            "Outer: <b>x</b>",
            PhpArray::new(),
        ),
        // markup parameter is kept as is in an unbalanced message
        (
            "{% set name %}<i>x</i>{% endset %}{{ 'unclosed'|trans_html({ strong: { tag: 'b' } }, { '%name%': name }) }}",
            "Hello &lt;strong&gt;<i>x</i>",
            PhpArray::new(),
        ),
        // several markup parameters
        (
            "{% set first %}<i>1</i>{% endset %}{% set second %}<i>2</i>{% endset %}{{ 'two_params'|trans_html({}, { '%first%': first, '%second%': second }) }}",
            "<i>1</i> <i>2</i>",
            PhpArray::new(),
        ),
        // parameter cannot inject a markup parameter
        (
            "{% set first %}<em>x</em>{% endset %}{{ 'two_params'|trans_html({}, { '%first%': first, '%second%': second }) }}",
            "<em>x</em> \u{E000}0\u{E001}",
            php_array! { "second" => "\u{E000}0\u{E001}" },
        ),
        // translatable message
        (
            "{{ t('hello', { '%name%': '<i>' })|trans_html(tags: { strong: { tag: 'b' } }) }}",
            "Hello <b>&lt;i&gt;</b>!",
            PhpArray::new(),
        ),
        // translatable message with a domain
        (
            "{{ t('hello', { '%name%': 'Fabien' }, 'custom')|trans_html(tags: { strong: { tag: 'b' } }) }}",
            "Hi <b>Fabien</b>!",
            PhpArray::new(),
        ),
        // translatable message with a locale
        (
            "{{ t('hello', { '%name%': 'Fabien' })|trans_html({ strong: { tag: 'b' } }, 'fr') }}",
            "Bonjour <b>Fabien</b> !",
            PhpArray::new(),
        ),
        // empty translatable message
        ("{{ t('')|trans_html({}) }}", "", PhpArray::new()),
        // other translatable is escaped
        (
            "{{ message|trans_html({}) }}",
            "&lt;b&gt;x&lt;/b&gt;",
            php_array! { "message" => other_translatable(|_, _| Ok(PhpString::from("<b>x</b>"))) },
        ),
        // domain
        (
            "{{ 'hello'|trans_html({ strong: { tag: 'b' } }, { '%name%': '<i>' }, 'custom') }}",
            "Hi <b>&lt;i&gt;</b>!",
            PhpArray::new(),
        ),
        // count
        (
            "{{ 'apples'|trans_html(count: 3, tags: { b: { tag: 'strong' } }) }}",
            "<strong>3</strong> apples",
            PhpArray::new(),
        ),
        // locale
        (
            "{{ 'hello'|trans_html({ strong: { tag: 'b' } }, { '%name%': 'Fabien' }, locale: 'fr') }}",
            "Bonjour <b>Fabien</b> !",
            PhpArray::new(),
        ),
        // trans filter is still escaped
        (
            "{{ 'hello'|trans({ '%name%': 'Fabien' }) }}",
            "Hello &lt;strong&gt;Fabien&lt;/strong&gt;!",
            PhpArray::new(),
        ),
    ]
}

#[test]
fn testTransHtml() {
    for (template, expected, variables) in get_trans_html_tests() {
        let output = render_with(
            &[("index", template)],
            Some(trans_html_translator()),
            variables,
        );
        assert_eq!(expected, output, "{template}");
    }
}

#[test]
fn testTransHtmlRequiresTags() {
    assert!(
        compile_error("{{ 'hello'|trans_html }}")
            .contains("Value for argument \"tags\" is required for filter \"trans_html\"")
    );
}

/// The message of the exception of rendering the template.
fn render_error(template: &'static str, variables: PhpArray) -> String {
    let twig = get_template(&[("index", template)], Some(trans_html_translator()));
    let error = twig.render(b"index", variables).expect_err(template);
    String::from_utf8_lossy(error.message()).into_owned()
}

#[test]
fn testTransHtmlRequiresArrayArgumentsForStrings() {
    let error = render_error(
        "{{ 'hello'|trans_html({ b: { tag: 'strong' } }, 'fr') }}",
        PhpArray::new(),
    );

    assert!(error.contains("Unless the message is a \"Symfony\\Contracts\\Translation\\TranslatableInterface\", the arguments of the \"trans_html\" filter must be an array of parameters, \"string\" given."), "{error}");
}

#[test]
fn testTransHtmlRequiresALocaleForTranslatables() {
    let error = render_error(
        "{{ t('hello')|trans_html({ b: { tag: 'strong' } }, { '%name%': 'x' }) }}",
        PhpArray::new(),
    );

    assert!(error.contains("The arguments of the \"trans_html\" filter must be a locale passed as a string when the message is a \"Symfony\\Contracts\\Translation\\TranslatableInterface\", \"array\" given."), "{error}");
}

#[test]
fn testTransHtmlRefusesTheTagsOfOtherTranslatables() {
    let message = other_translatable(|translator, locale| {
        translator.trans(
            Some(b"hello"),
            &php_array! { "%name%" => "<x>" },
            None,
            locale,
        )
    });
    let error = render_error(
        "{{ message|trans_html(tags: { b: { tag: 'strong' } }) }}",
        php_array! { "message" => message },
    );

    assert!(error.contains("The \"trans_html\" filter cannot render the tags of a \"Symfony\\Contracts\\Translation\\TranslatableInterface@anonymous\": only strings and \"Symfony\\Component\\Translation\\TranslatableMessage\" messages are supported."), "{error}");
}

#[test]
fn testTransHtmlIsEscapedInJavaScript() {
    let output = render_with(
        &[(
            "index",
            "{% autoescape 'js' %}{{ 'hello'|trans_html({ strong: { tag: 'b' } }, { '%name%': 'Fabien' }) }}|{{ html }}{% endautoescape %}",
        )],
        Some(trans_html_translator()),
        php_array! { "html" => "Hello <b>Fabien</b>!" },
    );
    let (trans_html, expected) = output.split_once('|').unwrap();

    assert!(!trans_html.contains("<b>"));
    assert_eq!(expected, trans_html);
}

#[test]
fn testTransHtmlKeepsMarkupParametersWithPseudoLocalization() {
    let translator = PseudoLocalizationTranslator::with_translator(
        Arc::new(IdentityTranslator::new()),
        "Symfony\\Component\\Translation\\IdentityTranslator",
        Options {
            accents: Some(true),
            expansion_factor: Some(1.0),
            brackets: Some(false),
            parse_html: Some(false),
            ..Options::default()
        },
    )
    .unwrap();
    let output = render_with(
        &[(
            "index",
            "{% set name %}<i>x</i>{% endset %}{{ 'Hi %name%'|trans_html({}, { '%name%': name }) }}",
        )],
        Some(Arc::new(translator)),
        PhpArray::new(),
    );

    assert_eq!("Ĥî\u{2003}<i>x</i>", output);
}

/// `getPlaceholderSpyTranslator()`.
#[derive(Default)]
struct PlaceholderSpyTranslator {
    placeholders: Mutex<Vec<String>>,
}

/// `\p{Co}`.
const fn is_private_use(c: char) -> bool {
    matches!(c, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{FFFFD}' | '\u{100000}'..='\u{10FFFD}')
}

impl TranslatorInterface for PlaceholderSpyTranslator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        _domain: Option<&str>,
        _locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        let mut message = String::from_utf8(id.unwrap_or_default().to_vec()).unwrap();
        for (key, value) in parameters.iter() {
            let value = value
                .to_php_string()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if value.starts_with(is_private_use) {
                self.placeholders.lock().unwrap().push(value.clone());
            }
            message = message.replace(&*String::from_utf8_lossy(&key.bytes()), &value);
        }

        Ok(PhpString::from(message.as_str()))
    }

    fn get_locale(&self) -> String {
        "en".to_owned()
    }
}

#[test]
fn testTransHtmlUsesUniquePrivateUsePlaceholdersForMarkupParameters() {
    let translator = Arc::new(PlaceholderSpyTranslator::default());
    let twig = get_template(
        &[(
            "index",
            "{% set first %}<i>1</i>{% endset %}{% set second %}<i>2</i>{% endset %}{{ '%first% %second%'|trans_html({}, { '%first%': first, '%second%': second }) }}",
        )],
        Some(translator.clone()),
    );

    for _ in 0..2 {
        assert_eq!(
            b"<i>1</i> <i>2</i>",
            twig.render(b"index", PhpArray::new()).unwrap().as_slice()
        );
    }

    let placeholders = translator.placeholders.lock().unwrap().clone();
    assert_eq!(4, placeholders.len());
    assert_eq!(4, placeholders.iter().collect::<HashSet<_>>().len());
    for placeholder in &placeholders {
        assert!(placeholder.chars().all(is_private_use), "{placeholder:?}");
    }
}

#[test]
fn testTransHtmlIgnoresAMarkupPlaceholderCopiedFromAnotherRender() {
    let translator = Arc::new(PlaceholderSpyTranslator::default());
    let twig = get_template(
        &[(
            "index",
            "{% set first %}<i>1</i>{% endset %}{{ '%first% %second%'|trans_html({}, { '%first%': first, '%second%': second }) }}",
        )],
        Some(translator.clone()),
    );

    twig.render(b"index", php_array! { "second" => "x" })
        .unwrap();
    let copied = translator.placeholders.lock().unwrap()[0].clone();

    let output = twig
        .render(b"index", php_array! { "second" => copied.as_str() })
        .unwrap();
    assert_eq!(
        format!("<i>1</i> {copied}"),
        String::from_utf8(output).unwrap()
    );
}

#[test]
fn testTransHtmlUsesTheCharsetOfTheEnvironment() {
    const TEMPLATE: &str = "{{ 'hello'|trans_html({ b: { tag: 'strong', attr: { title: name } } }, { '%name%': name }) }}";
    let translator = translator_en();
    translator.add_loader("array", Arc::new(ArrayLoader));
    translator
        .add_resource(
            "array",
            Value::Array(
                php_array! { "hello" => Value::string(b"Caf\xE9 <b>%name%</b>".to_vec()) },
            ),
            "en",
            None,
        )
        .unwrap();
    let twig = Environment::with_options(
        vec![Rc::new(TranslationExtension::new(Some(Arc::new(
            translator,
        ))))],
        EnvironmentOptions {
            charset: b"ISO-8859-1".to_vec(),
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();
    set_template(&twig, &[("index", TEMPLATE)]);

    assert_eq!(
        b"Caf\xE9 <strong title=\"Jos\xE9 &amp; co\">Jos\xE9 &amp; co</strong>",
        twig.render(
            b"index",
            php_array! { "name" => Value::string(b"Jos\xE9 & co".to_vec()) }
        )
        .unwrap()
        .as_slice()
    );
}

/// `new class($translator) extends HtmlTranslator`, whose `trans()` puts
/// what the parent class gives between brackets: here its translator does.
struct BracketTranslator(Arc<dyn TranslatorInterface>);

impl TranslatorInterface for BracketTranslator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        domain: Option<&str>,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        let translated = self.0.trans(id, parameters, domain, locale)?;
        Ok(PhpString::new(
            [b"[".as_slice(), translated.as_bytes(), b"]"].concat(),
        ))
    }

    fn get_locale(&self) -> String {
        self.0.get_locale()
    }
}

#[test]
fn testTransHtmlUsesTheGivenHtmlTranslator() {
    let translator = trans_html_translator();
    let html_translator =
        HtmlTranslator::with_translator(Arc::new(BracketTranslator(Arc::clone(&translator))));

    let twig = Environment::new(vec![Rc::new(
        TranslationExtension::new(Some(translator)).with_html_translator(Arc::new(html_translator)),
    )])
    .unwrap();
    set_template(
        &twig,
        &[(
            "index",
            "{{ 'hello'|trans_html({ strong: { tag: 'b' } }, { '%name%': 'Fabien' }) }}",
        )],
    );

    assert_eq!(
        b"[Hello <b>Fabien</b>!]",
        twig.render(b"index", PhpArray::new()).unwrap().as_slice()
    );
}

#[test]
fn testTransHtmlWithDefaultTranslationDomain() {
    let translator = translator_en();
    translator.add_loader("array", Arc::new(ArrayLoader));
    for (message, domain) in [
        ("<b>foo</b> (messages)", None),
        ("<b>foo</b> (custom)", Some("custom")),
        ("<b>foo</b> (foo)", Some("foo")),
    ] {
        translator
            .add_resource(
                "array",
                Value::Array(php_array! { "foo" => message }),
                "en",
                domain,
            )
            .unwrap();
    }

    let output = render_with(
        &[(
            "index",
            r#"
            {%- trans_default_domain "foo" %}
            {{- "foo"|trans_html({}) }}
            {{- "foo"|trans_html({}, {}, "custom") }}
            {{- "foo"|trans_html({ b: { tag: "i" } }) }}
            {{- "foo"|trans_html(tags: { b: { tag: "i" } }) }}
            {{- "foo"|trans_html(domain: "custom", tags: { b: { tag: "i" } }) }}
        "#,
        )],
        Some(Arc::new(translator)),
        PhpArray::new(),
    );

    assert_eq!(
        "&lt;b&gt;foo&lt;/b&gt; (foo)&lt;b&gt;foo&lt;/b&gt; (custom)<i>foo</i> (foo)<i>foo</i> (foo)<i>foo</i> (custom)",
        output.trim()
    );
}
