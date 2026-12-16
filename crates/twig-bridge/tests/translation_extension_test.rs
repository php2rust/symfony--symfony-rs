//! Port of Tests/Extension/TranslationExtensionTest.php.
//!
//! Templates compile to Rust ahead of time: build.rs compiles the
//! templates of these tests (`tests/fixtures/translation/templates.json`,
//! taken from the PHP file) with the translation extension, and
//! [`get_template`] finds a set by the code of its `index` template. The
//! two tests of syntax errors compile their template here.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/TranslationExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions and loaders as Rc"
)]

use std::rc::Rc;
use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use symfony_translation::{ArrayLoader, Translator};
use symfony_translation_contracts::TranslatorInterface;
use symfony_twig_bridge::extension::TranslationExtension;
use twig::extension::Extension;
use twig::loader::{ArrayLoader as TwigArrayLoader, CompiledLoader};
use twig::{Environment, EnvironmentOptions, compiler};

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
    let twig = environment(translator);
    let loader = TwigArrayLoader::new(templates.to_vec());
    twig.set_loader(Rc::new(CompiledLoader::new(Rc::new(loader), compiled)));
    twig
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
