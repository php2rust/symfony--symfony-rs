//! Port of Symfony\Component\Translation\Tests\TranslatorTest.php.
//!
//! Not ported: the file loader rows (`testTransWithoutFallbackLocaleFile`,
//! `testTransWithFallbackLocaleFile`, `testFallbackCatalogueResources`
//! need loaders this crate lacks) and the ICU tests (no `IntlFormatter`).
//!
//! Upstream: symfony/translation Tests/TranslatorTest.php

use std::cell::RefCell;
use std::rc::Rc;

use php_intl::Locale;
use php_value::{PhpArray, PhpString, Thrown, Value};
use symfony_translation::{
    ArrayLoader, Class, Error, IntlFormatterInterface, MessageCatalogue, MessageFormatter,
    TranslatableMessage, Translator,
};

use crate::common::{messages, same_catalogue};

const INVALID_ARGUMENT: &str =
    "Symfony\\Component\\Translation\\Exception\\InvalidArgumentException";

/// `setUp()` / `tearDown()`.
struct DefaultLocale(String);

impl DefaultLocale {
    fn set_up() -> Self {
        let default_locale = Locale::get_default();
        Locale::set_default("en");
        Self(default_locale)
    }
}

impl Drop for DefaultLocale {
    fn drop(&mut self) {
        Locale::set_default(&self.0);
    }
}

fn array_translator(locale: &str) -> Translator {
    let translator = Translator::new(locale.as_bytes()).unwrap();
    translator.add_loader(b"array", Rc::new(ArrayLoader));
    translator
}

fn add(translator: &Translator, pairs: &[(&str, &str)], locale: &str, domain: Option<&str>) {
    translator
        .add_resource(
            b"array",
            Value::Array(messages(pairs)),
            locale.as_bytes(),
            domain.map(str::as_bytes),
        )
        .unwrap();
}

fn trans(translator: &Translator, id: &str) -> String {
    trans_in(translator, id, &PhpArray::new(), None, None)
}

fn trans_in(
    translator: &Translator,
    id: &str,
    parameters: &PhpArray,
    domain: Option<&str>,
    locale: Option<&str>,
) -> String {
    translator
        .trans(
            Some(id.as_bytes()),
            parameters,
            domain.map(str::as_bytes),
            locale.map(str::as_bytes),
        )
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn params(pairs: Vec<(&str, Value)>) -> PhpArray {
    let mut a = PhpArray::new();
    for (k, v) in pairs {
        a.insert(k, v);
    }
    a
}

fn assert_invalid_argument(e: &Error) {
    assert_eq!(*e.class(), Class::InvalidArgument, "{e}");
}

/// `getInvalidLocalesTests()`.
const INVALID_LOCALES: [&str; 11] = [
    "fr FR",
    "français",
    "fr+en",
    "utf#8",
    "fr&en",
    "fr~FR",
    " fr",
    "fr ",
    "fr*",
    "fr/FR",
    "fr\\FR",
];

/// `getValidLocalesTests()`.
const VALID_LOCALES: [&str; 10] = [
    "",
    "fr",
    "francais",
    "FR",
    "frFR",
    "fr-FR",
    "fr_FR",
    "fr.FR",
    "fr-FR.UTF8",
    "sr@latin",
];

/// `$locale ?: \Locale::getDefault()`.
fn or_default(locale: &str) -> String {
    if locale.is_empty() {
        Locale::get_default()
    } else {
        locale.to_owned()
    }
}

#[test]
fn testConstructorInvalidLocale() {
    let _locale = DefaultLocale::set_up();
    for locale in INVALID_LOCALES {
        assert_invalid_argument(&Translator::new(locale.as_bytes()).unwrap_err());
    }
}

#[test]
fn testConstructorValidLocale() {
    let _locale = DefaultLocale::set_up();
    for locale in VALID_LOCALES {
        let translator = Translator::new(locale.as_bytes()).unwrap();

        assert_eq!(
            translator.get_locale().as_bytes(),
            or_default(locale).as_bytes()
        );
    }
}

#[test]
fn testSetGetLocale() {
    let _locale = DefaultLocale::set_up();
    let translator = Translator::new(b"en").unwrap();

    assert_eq!(translator.get_locale().as_bytes(), b"en");

    translator.set_locale(b"fr").unwrap();
    assert_eq!(translator.get_locale().as_bytes(), b"fr");
}

#[test]
fn testSetInvalidLocale() {
    let _locale = DefaultLocale::set_up();
    for locale in INVALID_LOCALES {
        let translator = Translator::new(b"fr").unwrap();

        assert_invalid_argument(&translator.set_locale(locale.as_bytes()).unwrap_err());
    }
}

#[test]
fn testSetValidLocale() {
    let _locale = DefaultLocale::set_up();
    for locale in VALID_LOCALES {
        let translator = Translator::new(locale.as_bytes()).unwrap();
        translator.set_locale(locale.as_bytes()).unwrap();

        assert_eq!(
            translator.get_locale().as_bytes(),
            or_default(locale).as_bytes()
        );
    }
}

#[test]
fn testGetCatalogue() {
    let _locale = DefaultLocale::set_up();
    let translator = Translator::new(b"en").unwrap();

    same_catalogue(
        &MessageCatalogue::new("en", PhpArray::new()),
        &translator.get_catalogue(None).unwrap(),
    );

    translator.set_locale(b"fr").unwrap();
    same_catalogue(
        &MessageCatalogue::new("fr", PhpArray::new()),
        &translator.get_catalogue(Some(b"fr")).unwrap(),
    );
}

#[test]
fn testGetCatalogueReturnsConsolidatedCatalogue() {
    let _locale = DefaultLocale::set_up();
    let locale = "whatever";
    let translator = Translator::new(locale.as_bytes()).unwrap();
    translator.add_loader(b"loader-a", Rc::new(ArrayLoader));
    translator.add_loader(b"loader-b", Rc::new(ArrayLoader));
    translator
        .add_resource(
            b"loader-a",
            Value::Array(messages(&[("foo", "foofoo")])),
            locale.as_bytes(),
            Some(b"domain-a"),
        )
        .unwrap();
    translator
        .add_resource(
            b"loader-b",
            Value::Array(messages(&[("bar", "foobar")])),
            locale.as_bytes(),
            Some(b"domain-b"),
        )
        .unwrap();

    // Test that we get a single catalogue comprising messages
    // from different loaders and different domains
    let catalogue = translator.get_catalogue(Some(locale.as_bytes())).unwrap();
    assert!(catalogue.defines(b"foo", b"domain-a"));
    assert!(catalogue.defines(b"bar", b"domain-b"));
}

#[test]
fn testSetFallbackLocales() {
    let _locale = DefaultLocale::set_up();
    let translator = array_translator("en");
    add(&translator, &[("foo", "foofoo")], "en", None);
    add(&translator, &[("bar", "foobar")], "fr", None);

    // force catalogue loading
    trans(&translator, "bar");

    translator
        .set_fallback_locales(vec![PhpString::from("fr")])
        .unwrap();
    assert_eq!(trans(&translator, "bar"), "foobar");
}

#[test]
fn testSetFallbackLocalesMultiple() {
    let _locale = DefaultLocale::set_up();
    let translator = array_translator("en");
    add(&translator, &[("foo", "foo (en)")], "en", None);
    add(&translator, &[("bar", "bar (fr)")], "fr", None);

    // force catalogue loading
    trans(&translator, "bar");

    translator
        .set_fallback_locales(vec![PhpString::from("fr_FR"), PhpString::from("fr")])
        .unwrap();
    assert_eq!(trans(&translator, "bar"), "bar (fr)");
}

#[test]
fn testSetFallbackInvalidLocales() {
    let _locale = DefaultLocale::set_up();
    for locale in INVALID_LOCALES {
        let translator = Translator::new(b"fr").unwrap();
        let e = translator
            .set_fallback_locales(vec![PhpString::from("fr"), PhpString::from(locale)])
            .unwrap_err();
        assert_invalid_argument(&e);
    }
}

#[test]
fn testSetFallbackValidLocales() {
    let _locale = DefaultLocale::set_up();
    for locale in VALID_LOCALES {
        let translator = Translator::new(locale.as_bytes()).unwrap();
        // no assertion. this method just asserts that no exception is thrown
        translator
            .set_fallback_locales(vec![PhpString::from("fr"), PhpString::from(locale)])
            .unwrap();
    }
}

#[test]
fn testTransWithFallbackLocale() {
    let _locale = DefaultLocale::set_up();
    let translator = Translator::new(b"fr_FR").unwrap();
    translator
        .set_fallback_locales(vec![PhpString::from("en")])
        .unwrap();

    translator.add_loader(b"array", Rc::new(ArrayLoader));
    add(&translator, &[("bar", "foobar")], "en", None);

    assert_eq!(trans(&translator, "bar"), "foobar");
}

#[test]
fn testAddResourceInvalidLocales() {
    let _locale = DefaultLocale::set_up();
    for locale in INVALID_LOCALES {
        let translator = Translator::new(b"fr").unwrap();

        let e = translator
            .add_resource(
                b"array",
                Value::Array(messages(&[("foo", "foofoo")])),
                locale.as_bytes(),
                None,
            )
            .unwrap_err();
        assert_invalid_argument(&e);
    }
}

#[test]
fn testAddResourceValidLocales() {
    let _locale = DefaultLocale::set_up();
    for locale in VALID_LOCALES {
        let translator = Translator::new(b"fr").unwrap();
        // no assertion. this method just asserts that no exception is thrown
        translator
            .add_resource(
                b"array",
                Value::Array(messages(&[("foo", "foofoo")])),
                locale.as_bytes(),
                None,
            )
            .unwrap();
    }
}

#[test]
fn testAddResourceAfterTrans() {
    let _locale = DefaultLocale::set_up();
    let translator = array_translator("fr");

    translator
        .set_fallback_locales(vec![PhpString::from("en")])
        .unwrap();

    add(&translator, &[("foo", "foofoo")], "en", None);
    assert_eq!(trans(&translator, "foo"), "foofoo");

    add(&translator, &[("bar", "foobar")], "en", None);
    assert_eq!(trans(&translator, "bar"), "foobar");
}

#[test]
fn testTransWithIcuFallbackLocale() {
    let _locale = DefaultLocale::set_up();
    let translator = array_translator("en_GB");
    add(&translator, &[("foo", "foofoo")], "en_GB", None);
    add(&translator, &[("bar", "foobar")], "en_001", None);
    add(&translator, &[("baz", "foobaz")], "en", None);
    assert_eq!(trans(&translator, "foo"), "foofoo");
    assert_eq!(trans(&translator, "bar"), "foobar");
    assert_eq!(trans(&translator, "baz"), "foobaz");
}

#[test]
fn testTransWithIcuVariantFallbackLocale() {
    let _locale = DefaultLocale::set_up();
    let translator = array_translator("en_GB_scouse");
    add(&translator, &[("foo", "foofoo")], "en_GB_scouse", None);
    add(&translator, &[("bar", "foobar")], "en_GB", None);
    add(&translator, &[("baz", "foobaz")], "en_001", None);
    add(&translator, &[("bar", "en"), ("qux", "fooqux")], "en", None);
    add(
        &translator,
        &[("bar", "nl_NL"), ("fallback", "nl_NL")],
        "nl_NL",
        None,
    );
    add(
        &translator,
        &[("bar", "nl"), ("fallback", "nl")],
        "nl",
        None,
    );

    translator
        .set_fallback_locales(vec![PhpString::from("nl_NL"), PhpString::from("nl")])
        .unwrap();

    assert_eq!(trans(&translator, "foo"), "foofoo");
    assert_eq!(trans(&translator, "bar"), "foobar");
    assert_eq!(trans(&translator, "baz"), "foobaz");
    assert_eq!(trans(&translator, "qux"), "fooqux");
    assert_eq!(trans(&translator, "fallback"), "nl_NL");
}

#[test]
fn testTransWithIcuRootFallbackLocale() {
    let _locale = DefaultLocale::set_up();
    let translator = array_translator("az_Cyrl");
    add(&translator, &[("foo", "foofoo")], "az_Cyrl", None);
    add(&translator, &[("bar", "foobar")], "az", None);
    assert_eq!(trans(&translator, "foo"), "foofoo");
    assert_eq!(trans(&translator, "bar"), "bar");
}

#[test]
fn testTransWithFallbackLocaleBis() {
    let _locale = DefaultLocale::set_up();
    // getFallbackLocales(), with locale_parse()
    for (expected_locale, locale) in [
        ("en", "en_US"),
        ("en", "en-US"),
        ("sl_Latn_IT", "sl_Latn_IT_nedis"),
        ("sl_Latn", "sl_Latn_IT"),
        ("sl_Latn_IT", "sl-Latn-IT-nedis"),
        ("sl_Latn", "sl-Latn-IT"),
    ] {
        let translator = array_translator(locale);
        add(&translator, &[("foo", "foofoo")], locale, None);
        add(&translator, &[("bar", "foobar")], expected_locale, None);
        assert_eq!(trans(&translator, "bar"), "foobar", "{locale}");
    }
}

#[test]
fn testTransWithFallbackLocaleTer() {
    let _locale = DefaultLocale::set_up();
    let translator = array_translator("fr_FR");
    add(&translator, &[("foo", "foo (en_US)")], "en_US", None);
    add(
        &translator,
        &[("foo", "foo (en)"), ("bar", "bar (en)")],
        "en",
        None,
    );

    translator
        .set_fallback_locales(vec![PhpString::from("en_US"), PhpString::from("en")])
        .unwrap();

    assert_eq!(trans(&translator, "foo"), "foo (en_US)");
    assert_eq!(trans(&translator, "bar"), "bar (en)");
}

#[test]
fn testTransNonExistentWithFallback() {
    let _locale = DefaultLocale::set_up();
    let translator = Translator::new(b"fr").unwrap();
    translator
        .set_fallback_locales(vec![PhpString::from("en")])
        .unwrap();
    translator.add_loader(b"array", Rc::new(ArrayLoader));
    assert_eq!(trans(&translator, "non-existent"), "non-existent");
}

#[test]
fn testWhenAResourceHasNoRegisteredLoader() {
    let _locale = DefaultLocale::set_up();
    let translator = Translator::new(b"en").unwrap();
    add(&translator, &[("foo", "foofoo")], "en", None);

    let e = translator
        .trans(Some(b"foo"), &PhpArray::new(), None, None)
        .unwrap_err();
    assert_eq!(
        e.class,
        "Symfony\\Component\\Translation\\Exception\\RuntimeException"
    );
}

#[test]
fn testNestedFallbackCatalogueWhenUsingMultipleLocales() {
    let _locale = DefaultLocale::set_up();
    let translator = Translator::new(b"fr").unwrap();
    translator
        .set_fallback_locales(vec![PhpString::from("ru"), PhpString::from("en")])
        .unwrap();

    translator.get_catalogue(Some(b"fr")).unwrap();

    assert!(
        translator
            .get_catalogue(Some(b"ru"))
            .unwrap()
            .get_fallback_catalogue()
            .is_some()
    );
}

#[test]
fn testTrans() {
    let _locale = DefaultLocale::set_up();
    let param = TranslatableMessage::new(
        "Symfony is %what%!",
        params(vec![("%what%", Value::from("awesome"))]),
        Some(PhpString::from("")),
    );
    // getTransTests(); the StringClass id is its string
    let cases = [
        (
            "Symfony est super !",
            Some("Symfony is great!"),
            "Symfony est super !",
            PhpArray::new(),
        ),
        (
            "Symfony est awesome !",
            Some("Symfony is %what%!"),
            "Symfony est %what% !",
            params(vec![("%what%", Value::from("awesome"))]),
        ),
        (
            "Symfony est Symfony est awesome ! !",
            Some("Symfony is %what%!"),
            "Symfony est %what% !",
            params(vec![("%what%", param.into_value())]),
        ),
        (
            "Symfony est super !",
            Some("Symfony is great!"),
            "Symfony est super !",
            PhpArray::new(),
        ),
        ("", None, "", PhpArray::new()),
    ];
    for (expected, id, translation, parameters) in cases {
        let translator = array_translator("en");
        add(
            &translator,
            &[(id.unwrap_or(""), translation)],
            "fr",
            Some(""),
        );

        let translated = translator
            .trans(id.map(str::as_bytes), &parameters, Some(b""), Some(b"fr"))
            .unwrap();
        assert_eq!(translated.as_bytes(), expected.as_bytes());
    }
}

#[test]
fn testTransInvalidLocale() {
    let _locale = DefaultLocale::set_up();
    for locale in INVALID_LOCALES {
        let translator = array_translator("en");
        add(&translator, &[("foo", "foofoo")], "en", None);

        let e = translator
            .trans(
                Some(b"foo"),
                &PhpArray::new(),
                Some(b""),
                Some(locale.as_bytes()),
            )
            .unwrap_err();
        assert_eq!(e.class, INVALID_ARGUMENT);
    }
}

#[test]
fn testTransValidLocale() {
    let _locale = DefaultLocale::set_up();
    for locale in VALID_LOCALES {
        let translator = array_translator(locale);
        add(&translator, &[("test", "OK")], locale, None);

        assert_eq!(trans(&translator, "test"), "OK");
        assert_eq!(
            trans_in(&translator, "test", &PhpArray::new(), None, Some(locale)),
            "OK"
        );
    }
}

#[test]
fn testFlattenedTrans() {
    let _locale = DefaultLocale::set_up();
    let flattened = params(vec![
        (
            "symfony",
            Value::Array(params(vec![(
                "is",
                Value::Array(messages(&[("great", "Symfony est super!")])),
            )])),
        ),
        (
            "foo",
            Value::Array(params(vec![
                ("bar", Value::Array(messages(&[("baz", "Foo Bar Baz")]))),
                ("baz", Value::from("Foo Baz")),
            ])),
        ),
    ]);
    // getFlattenedTransTests()
    for (expected, id) in [
        ("Symfony est super!", "symfony.is.great"),
        ("Foo Bar Baz", "foo.bar.baz"),
        ("Foo Baz", "foo.baz"),
    ] {
        let translator = array_translator("en");
        translator
            .add_resource(b"array", Value::Array(flattened.clone()), b"fr", Some(b""))
            .unwrap();

        assert_eq!(
            trans_in(&translator, id, &PhpArray::new(), Some(""), Some("fr")),
            expected
        );
    }
}

#[test]
fn testTransNullId() {
    let _locale = DefaultLocale::set_up();
    let translator = array_translator("en");
    add(&translator, &[("foo", "foofoo")], "en", None);

    assert_eq!(
        translator
            .trans(None, &PhpArray::new(), None, None)
            .unwrap()
            .as_bytes(),
        b""
    );

    assert!(translator.get_catalogues().is_empty());
}

/// A `formatIntl()` call: message, locale and parameters.
type Call = (Vec<u8>, Vec<u8>, PhpArray);

/// The intl formatter mock: `formatIntl()` once, with `'hello intl', 'en',
/// []`, returning `'hello intl'`.
#[derive(Default)]
struct IntlFormatterMock {
    calls: RefCell<Vec<Call>>,
}

impl IntlFormatterInterface for IntlFormatterMock {
    fn format_intl(
        &self,
        message: &[u8],
        locale: &[u8],
        parameters: &PhpArray,
    ) -> Result<PhpString, Thrown> {
        self.calls
            .borrow_mut()
            .push((message.to_vec(), locale.to_vec(), parameters.clone()));
        Ok(PhpString::from("hello intl"))
    }
}

#[test]
fn testIntlDomainOverlapseWithIntlResourceBefore() {
    let _locale = DefaultLocale::set_up();
    let intl_formatter_mock = Rc::new(IntlFormatterMock::default());

    let message_formatter = MessageFormatter::new(None, Some(intl_formatter_mock.clone()));

    let translator = Translator::with_formatter(b"en", Some(Rc::new(message_formatter))).unwrap();
    translator.add_loader(b"array", Rc::new(ArrayLoader));

    add(
        &translator,
        &[("some_message", "hello intl")],
        "en",
        Some("messages+intl-icu"),
    );
    add(
        &translator,
        &[("some_message", "hello")],
        "en",
        Some("messages"),
    );

    assert_eq!(
        trans_in(
            &translator,
            "some_message",
            &PhpArray::new(),
            Some("messages"),
            None
        ),
        "hello"
    );

    add(
        &translator,
        &[("some_message", "hello intl")],
        "en",
        Some("messages+intl-icu"),
    );

    assert_eq!(
        trans_in(
            &translator,
            "some_message",
            &PhpArray::new(),
            Some("messages"),
            None
        ),
        "hello intl"
    );

    let calls = intl_formatter_mock.calls.borrow();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, b"hello intl");
    assert_eq!(calls[0].1, b"en");
    assert!(calls[0].2.is_empty());
}

#[test]
fn testMissingLoaderForResourceError() {
    let _locale = DefaultLocale::set_up();
    let translator = Translator::new(b"en").unwrap();
    translator
        .add_resource(b"twig", Value::from("messages.en.twig"), b"en", None)
        .unwrap();

    let e = translator.get_catalogue(Some(b"en")).unwrap_err();
    assert_eq!(*e.class(), Class::Runtime);
    assert_eq!(
        e.get_message(),
        b"No loader is registered for the \"twig\" format when loading the \"messages.en.twig\" resource."
    );
}

#[test]
fn testTransWithGlobalParameters() {
    let _locale = DefaultLocale::set_up();
    let translator = array_translator("en");
    add(&translator, &[("welcome", "Welcome {name}!")], "en", None);
    add(&translator, &[("welcome", "Bienvenue {name}!")], "fr", None);
    translator.add_global_parameter(b"{name}", Value::from("Global name"));

    assert_eq!(trans(&translator, "welcome"), "Welcome Global name!");
    assert_eq!(
        trans_in(&translator, "welcome", &PhpArray::new(), None, Some("fr")),
        "Bienvenue Global name!"
    );
    assert_eq!(
        trans_in(
            &translator,
            "welcome",
            &params(vec![("{name}", Value::from("John"))]),
            None,
            None
        ),
        "Welcome John!"
    );
    assert_eq!(
        trans_in(
            &translator,
            "welcome",
            &params(vec![("{name}", Value::from("Jean"))]),
            None,
            Some("fr")
        ),
        "Bienvenue Jean!"
    );
}

#[test]
fn testTransWithGlobalTranslatableParameters() {
    let _locale = DefaultLocale::set_up();
    let translator = array_translator("en");
    add(
        &translator,
        &[("welcome", "Welcome on {link}!")],
        "en",
        None,
    );
    add(
        &translator,
        &[("welcome", "Bienvenue sur {link}!")],
        "fr",
        None,
    );

    add(
        &translator,
        &[("url", "example.com/admin")],
        "en",
        Some("globals"),
    );
    add(
        &translator,
        &[("url", "example.fr/admin")],
        "fr",
        Some("globals"),
    );

    translator.add_global_parameter(
        b"{link}",
        TranslatableMessage::new("url", PhpArray::new(), Some(PhpString::from("globals")))
            .into_value(),
    );

    assert_eq!(
        trans(&translator, "welcome"),
        "Welcome on example.com/admin!"
    );
    assert_eq!(
        trans_in(&translator, "welcome", &PhpArray::new(), None, Some("fr")),
        "Bienvenue sur example.fr/admin!"
    );
    assert_eq!(
        trans_in(
            &translator,
            "welcome",
            &params(vec![("{link}", Value::from("other.com"))]),
            None,
            None
        ),
        "Welcome on other.com!"
    );
    assert_eq!(
        trans_in(
            &translator,
            "welcome",
            &params(vec![("{link}", Value::from("autre.fr"))]),
            None,
            Some("fr")
        ),
        "Bienvenue sur autre.fr!"
    );
}
