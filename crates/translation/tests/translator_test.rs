//! TranslatorTest.php at symfony/translation v8.2.2. Names, data sets and
//! assertions are PHPUnit's; the fixtures are upstream's, copied to
//! tests/fixtures (the `.mo` one read from `upstream/`).
//!
//! The ICU tests (`testTransICU`, `testIntlFormattedDomain`,
//! `testTransICUWithGlobalParameters`) format with php2rust-intl-format's
//! `MessageFormatter`.
//!
//! Upstream: symfony/translation Tests/TranslatorTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_translation::translatable_message::TranslatableMessage;
use php2rs_rustfony_translation::{
    ArrayLoader, Class, CsvFileLoader, IniFileLoader, IntlFormatterInterface, JsonFileLoader,
    LoaderInterface, MessageCatalogue, MessageFormatter, MoFileLoader, PhpFileLoader, PoFileLoader,
    QtFileLoader, Translator, XliffFileLoader, YamlFileLoader,
};
use rstest::rstest;

use crate::common::{DefaultLocale, fixture, messages, upstream_fixture};
use crate::locale_fallback_provider_test::INVALID_LOCALES;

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

fn translator(locale: &str) -> Translator {
    Translator::new(locale, None, None, false, PhpArray::new()).expect("translator")
}

fn with_array(locale: &str) -> Translator {
    let t = translator(locale);
    t.add_loader("array", Arc::new(ArrayLoader));
    t
}

fn array(pairs: &[(&str, &str)]) -> Value {
    Value::Array(messages(pairs))
}

fn trans(t: &Translator, id: &str) -> String {
    trans_in(t, id, &PhpArray::new(), None, None)
}

fn trans_in(
    t: &Translator,
    id: &str,
    parameters: &PhpArray,
    domain: Option<&str>,
    locale: Option<&str>,
) -> String {
    t.trans_message(Some(id.as_bytes()), parameters, domain, locale)
        .expect("trans")
        .to_string_lossy()
        .into_owned()
}

fn is_invalid_argument(e: &Thrown) -> bool {
    e.class == Class::InvalidArgument.name()
}

#[test]
fn testConstructorInvalidLocale() {
    let _l = DefaultLocale::en();
    for locale in INVALID_LOCALES {
        let e = Translator::new(locale, None, None, false, PhpArray::new()).expect_err(locale);
        assert!(is_invalid_argument(&e), "{locale}");
    }
}

#[test]
fn testConstructorValidLocale() {
    let _l = DefaultLocale::en();
    for locale in VALID_LOCALES {
        let t = translator(locale);
        let expected = if locale.is_empty() { "en" } else { locale };
        assert_eq!(t.get_locale(), expected);
    }
}

#[test]
fn testSetGetLocale() {
    let _l = DefaultLocale::en();
    let t = translator("en");
    assert_eq!(t.get_locale(), "en");
    t.set_locale("fr").expect("locale");
    assert_eq!(t.get_locale(), "fr");
}

#[test]
fn testSetInvalidLocale() {
    let _l = DefaultLocale::en();
    for locale in INVALID_LOCALES {
        let e = translator("fr").set_locale(locale).expect_err(locale);
        assert!(is_invalid_argument(&e), "{locale}");
    }
}

#[test]
fn testSetValidLocale() {
    let _l = DefaultLocale::en();
    for locale in VALID_LOCALES {
        let t = translator(locale);
        t.set_locale(locale).expect("locale");
        let expected = if locale.is_empty() { "en" } else { locale };
        assert_eq!(t.get_locale(), expected);
    }
}

/// `assertEquals(new MessageCatalogue($locale), $catalogue)`.
fn assert_empty_catalogue(catalogue: &MessageCatalogue, locale: &str) {
    assert_eq!(catalogue.get_locale().as_bytes(), locale.as_bytes());
    assert!(catalogue.all(None).is_empty());
    assert!(catalogue.get_resources().is_empty());
    assert!(catalogue.get_fallback_catalogue().is_none());
}

#[test]
fn testGetCatalogue() {
    let _l = DefaultLocale::en();
    let t = translator("en");
    assert_empty_catalogue(&t.get_catalogue(None).expect("catalogue"), "en");
    t.set_locale("fr").expect("locale");
    assert_empty_catalogue(&t.get_catalogue(Some("fr")).expect("catalogue"), "fr");
}

#[test]
fn testGetCatalogueReturnsConsolidatedCatalogue() {
    let _l = DefaultLocale::en();
    let locale = "whatever";
    let t = translator(locale);
    t.add_loader("loader-a", Arc::new(ArrayLoader));
    t.add_loader("loader-b", Arc::new(ArrayLoader));
    t.add_resource(
        "loader-a",
        array(&[("foo", "foofoo")]),
        locale,
        Some("domain-a"),
    )
    .expect("resource");
    t.add_resource(
        "loader-b",
        array(&[("bar", "foobar")]),
        locale,
        Some("domain-b"),
    )
    .expect("resource");
    let catalogue = t.get_catalogue(Some(locale)).expect("catalogue");
    assert!(catalogue.defines(b"foo", b"domain-a"));
    assert!(catalogue.defines(b"bar", b"domain-b"));
}

#[test]
fn testSetFallbackLocales() {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    t.add_resource("array", array(&[("foo", "foofoo")]), "en", None)
        .expect("resource");
    t.add_resource("array", array(&[("bar", "foobar")]), "fr", None)
        .expect("resource");
    // force catalogue loading
    trans(&t, "bar");
    t.set_fallback_locales(&["fr"]).expect("fallbacks");
    assert_eq!(trans(&t, "bar"), "foobar");
}

#[test]
fn testSetFallbackLocalesMultiple() {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    t.add_resource("array", array(&[("foo", "foo (en)")]), "en", None)
        .expect("resource");
    t.add_resource("array", array(&[("bar", "bar (fr)")]), "fr", None)
        .expect("resource");
    // force catalogue loading
    trans(&t, "bar");
    t.set_fallback_locales(&["fr_FR", "fr"]).expect("fallbacks");
    assert_eq!(trans(&t, "bar"), "bar (fr)");
}

#[test]
fn testSetFallbackInvalidLocales() {
    let _l = DefaultLocale::en();
    for locale in INVALID_LOCALES {
        let e = translator("fr")
            .set_fallback_locales(&["fr", locale])
            .expect_err(locale);
        assert!(is_invalid_argument(&e), "{locale}");
    }
}

#[test]
fn testSetFallbackValidLocales() {
    let _l = DefaultLocale::en();
    for locale in VALID_LOCALES {
        // no assertion. this method just asserts that no exception is thrown
        translator(locale)
            .set_fallback_locales(&["fr", locale])
            .expect(locale);
    }
}

#[test]
fn testTransWithFallbackLocale() {
    let _l = DefaultLocale::en();
    let t = translator("fr_FR");
    t.set_fallback_locales(&["en"]).expect("fallbacks");
    t.add_loader("array", Arc::new(ArrayLoader));
    t.add_resource("array", array(&[("bar", "foobar")]), "en", None)
        .expect("resource");
    assert_eq!(trans(&t, "bar"), "foobar");
}

#[test]
fn testAddResourceInvalidLocales() {
    let _l = DefaultLocale::en();
    for locale in INVALID_LOCALES {
        let e = translator("fr")
            .add_resource("array", array(&[("foo", "foofoo")]), locale, None)
            .expect_err(locale);
        assert!(is_invalid_argument(&e), "{locale}");
    }
}

#[test]
fn testAddResourceValidLocales() {
    let _l = DefaultLocale::en();
    for locale in VALID_LOCALES {
        // no assertion. this method just asserts that no exception is thrown
        translator("fr")
            .add_resource("array", array(&[("foo", "foofoo")]), locale, None)
            .expect(locale);
    }
}

#[test]
fn testAddResourceAfterTrans() {
    let _l = DefaultLocale::en();
    let t = with_array("fr");
    t.set_fallback_locales(&["en"]).expect("fallbacks");
    t.add_resource("array", array(&[("foo", "foofoo")]), "en", None)
        .expect("resource");
    assert_eq!(trans(&t, "foo"), "foofoo");
    t.add_resource("array", array(&[("bar", "foobar")]), "en", None)
        .expect("resource");
    assert_eq!(trans(&t, "bar"), "foobar");
}

/// `getTransFileTests()`: format, loader, and the `resources.<format>`
/// fixture (`None` when it is the `.mo` one and `upstream/` is not
/// fetched).
/// A row of `getTransFileTests()`.
type TransFileTest = (&'static str, Arc<dyn LoaderInterface>, Option<Vec<u8>>);

fn trans_file_tests() -> Vec<TransFileTest> {
    let local = |format: &str| Some(fixture(&format!("resources.{format}")));
    vec![
        ("csv", Arc::new(CsvFileLoader::new()), local("csv")),
        ("ini", Arc::new(IniFileLoader), local("ini")),
        (
            "mo",
            Arc::new(MoFileLoader),
            upstream_fixture("resources.mo"),
        ),
        ("po", Arc::new(PoFileLoader), local("po")),
        ("php", Arc::new(PhpFileLoader), local("php")),
        ("ts", Arc::new(QtFileLoader), local("ts")),
        ("xlf", Arc::new(XliffFileLoader::default()), local("xlf")),
        ("yml", Arc::new(YamlFileLoader::new()), local("yml")),
        ("json", Arc::new(JsonFileLoader), local("json")),
    ]
}

#[test]
fn testTransWithoutFallbackLocaleFile() {
    let _l = DefaultLocale::en();
    for (format, loader, resource) in trans_file_tests() {
        let Some(resource) = resource else { continue };
        let t = translator("en");
        t.add_loader(format, loader);
        t.add_resource(format, Value::string(fixture("non-existing")), "en", None)
            .expect("resource");
        t.add_resource(format, Value::string(resource), "en", None)
            .expect("resource");
        // force catalogue loading
        let e = t
            .trans_message(Some(b"foo"), &PhpArray::new(), None, None)
            .expect_err(format);
        assert_eq!(e.class, Class::NotFoundResource.name(), "{format}");
    }
}

#[test]
fn testTransWithFallbackLocaleFile() {
    let _l = DefaultLocale::en();
    for (format, loader, resource) in trans_file_tests() {
        let Some(resource) = resource else { continue };
        let t = translator("en_GB");
        t.add_loader(format, loader);
        t.add_resource(
            format,
            Value::string(fixture("non-existing")),
            "en_GB",
            None,
        )
        .expect("resource");
        t.add_resource(format, Value::string(resource), "en", Some("resources"))
            .expect("resource");
        assert_eq!(
            trans_in(&t, "foo", &PhpArray::new(), Some("resources"), None),
            "bar",
            "{format}"
        );
    }
}

#[test]
fn testTransWithIcuFallbackLocale() {
    let _l = DefaultLocale::en();
    let t = with_array("en_GB");
    t.add_resource("array", array(&[("foo", "foofoo")]), "en_GB", None)
        .expect("resource");
    t.add_resource("array", array(&[("bar", "foobar")]), "en_001", None)
        .expect("resource");
    t.add_resource("array", array(&[("baz", "foobaz")]), "en", None)
        .expect("resource");
    assert_eq!(trans(&t, "foo"), "foofoo");
    assert_eq!(trans(&t, "bar"), "foobar");
    assert_eq!(trans(&t, "baz"), "foobaz");
}

#[test]
fn testTransWithIcuVariantFallbackLocale() {
    let _l = DefaultLocale::en();
    let t = with_array("en_GB_scouse");
    for (pairs, locale) in [
        (&[("foo", "foofoo")][..], "en_GB_scouse"),
        (&[("bar", "foobar")][..], "en_GB"),
        (&[("baz", "foobaz")][..], "en_001"),
        (&[("bar", "en"), ("qux", "fooqux")][..], "en"),
        (&[("bar", "nl_NL"), ("fallback", "nl_NL")][..], "nl_NL"),
        (&[("bar", "nl"), ("fallback", "nl")][..], "nl"),
    ] {
        t.add_resource("array", array(pairs), locale, None)
            .expect("resource");
    }
    t.set_fallback_locales(&["nl_NL", "nl"]).expect("fallbacks");
    assert_eq!(trans(&t, "foo"), "foofoo");
    assert_eq!(trans(&t, "bar"), "foobar");
    assert_eq!(trans(&t, "baz"), "foobaz");
    assert_eq!(trans(&t, "qux"), "fooqux");
    assert_eq!(trans(&t, "fallback"), "nl_NL");
}

#[test]
fn testTransWithIcuRootFallbackLocale() {
    let _l = DefaultLocale::en();
    let t = with_array("az_Cyrl");
    t.add_resource("array", array(&[("foo", "foofoo")]), "az_Cyrl", None)
        .expect("resource");
    t.add_resource("array", array(&[("bar", "foobar")]), "az", None)
        .expect("resource");
    assert_eq!(trans(&t, "foo"), "foofoo");
    assert_eq!(trans(&t, "bar"), "bar");
}

#[test]
fn testTransWithFallbackLocaleBis() {
    let _l = DefaultLocale::en();
    // getFallbackLocales(), with locale_parse() (the intl extension)
    for (expected_locale, locale) in [
        ("en", "en_US"),
        ("en", "en-US"),
        ("sl_Latn_IT", "sl_Latn_IT_nedis"),
        ("sl_Latn", "sl_Latn_IT"),
        ("sl_Latn_IT", "sl-Latn-IT-nedis"),
        ("sl_Latn", "sl-Latn-IT"),
    ] {
        let t = with_array(locale);
        t.add_resource("array", array(&[("foo", "foofoo")]), locale, None)
            .expect("resource");
        t.add_resource("array", array(&[("bar", "foobar")]), expected_locale, None)
            .expect("resource");
        assert_eq!(trans(&t, "bar"), "foobar", "{locale}");
    }
}

#[test]
fn testTransWithFallbackLocaleTer() {
    let _l = DefaultLocale::en();
    let t = with_array("fr_FR");
    t.add_resource("array", array(&[("foo", "foo (en_US)")]), "en_US", None)
        .expect("resource");
    t.add_resource(
        "array",
        array(&[("foo", "foo (en)"), ("bar", "bar (en)")]),
        "en",
        None,
    )
    .expect("resource");
    t.set_fallback_locales(&["en_US", "en"]).expect("fallbacks");
    assert_eq!(trans(&t, "foo"), "foo (en_US)");
    assert_eq!(trans(&t, "bar"), "bar (en)");
}

#[test]
fn testTransNonExistentWithFallback() {
    let _l = DefaultLocale::en();
    let t = translator("fr");
    t.set_fallback_locales(&["en"]).expect("fallbacks");
    t.add_loader("array", Arc::new(ArrayLoader));
    assert_eq!(trans(&t, "non-existent"), "non-existent");
}

#[test]
fn testWhenAResourceHasNoRegisteredLoader() {
    let _l = DefaultLocale::en();
    let t = translator("en");
    t.add_resource("array", array(&[("foo", "foofoo")]), "en", None)
        .expect("resource");
    let e = t
        .trans_message(Some(b"foo"), &PhpArray::new(), None, None)
        .expect_err("no loader");
    assert_eq!(e.class, Class::Runtime.name());
}

#[test]
fn testNestedFallbackCatalogueWhenUsingMultipleLocales() {
    let _l = DefaultLocale::en();
    let t = translator("fr");
    t.set_fallback_locales(&["ru", "en"]).expect("fallbacks");
    t.get_catalogue(Some("fr")).expect("catalogue");
    assert!(
        t.get_catalogue(Some("ru"))
            .expect("catalogue")
            .get_fallback_catalogue()
            .is_some()
    );
}

/// The `__toString()` of a catalogue's resources.
fn resource_texts(catalogue: &MessageCatalogue) -> Vec<Vec<u8>> {
    catalogue
        .get_resources()
        .iter()
        .map(|r| r.to_string())
        .collect()
}

#[test]
fn testFallbackCatalogueResources() {
    let _l = DefaultLocale::en();
    let t = translator("en_GB");
    t.add_loader("yml", Arc::new(YamlFileLoader::new()));
    t.add_resource("yml", Value::string(fixture("empty.yml")), "en_GB", None)
        .expect("resource");
    t.add_resource("yml", Value::string(fixture("resources.yml")), "en", None)
        .expect("resource");
    // force catalogue loading
    assert_eq!(trans(&t, "foo"), "bar");

    let real = |name: &str| {
        php2rs_compatibility_tools::value::path::realpath(&fixture(name)).expect("fixture")
    };
    let resources = resource_texts(&t.get_catalogue(Some("en")).expect("catalogue"));
    assert_eq!(resources.len(), 1);
    assert!(resources.contains(&real("resources.yml")));

    let resources = resource_texts(&t.get_catalogue(Some("en_GB")).expect("catalogue"));
    assert_eq!(resources.len(), 2);
    assert!(resources.contains(&real("empty.yml")));
    assert!(resources.contains(&real("resources.yml")));
}

#[test]
fn testTrans() {
    let _l = DefaultLocale::en();
    let what = |value: Value| {
        let mut p = PhpArray::new();
        p.insert("%what%", value);
        p
    };
    let param =
        TranslatableMessage::new("Symfony is %what%!", what(Value::from("awesome")), Some(""));
    // getTransTests(): expected, id, translation, parameters, locale, domain
    let rows: Vec<(&str, Option<&str>, &str, PhpArray)> = vec![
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
            what(Value::from("awesome")),
        ),
        (
            "Symfony est Symfony est awesome ! !",
            Some("Symfony is %what%!"),
            "Symfony est %what% !",
            what(param.value()),
        ),
        // new StringClass('Symfony is great!'): its __toString()
        (
            "Symfony est super !",
            Some("Symfony is great!"),
            "Symfony est super !",
            PhpArray::new(),
        ),
        ("", None, "", PhpArray::new()),
    ];
    for (expected, id, translation, parameters) in rows {
        let t = with_array("en");
        let mut resource = PhpArray::new();
        resource.insert(Key::from(id.unwrap_or("")), Value::from(translation));
        t.add_resource("array", Value::Array(resource), "fr", Some(""))
            .expect("resource");
        let translated = t
            .trans_message(id.map(str::as_bytes), &parameters, Some(""), Some("fr"))
            .expect("trans");
        assert_eq!(translated.to_string_lossy(), expected);
    }
}

#[test]
fn testTransInvalidLocale() {
    let _l = DefaultLocale::en();
    for locale in INVALID_LOCALES {
        let t = with_array("en");
        t.add_resource("array", array(&[("foo", "foofoo")]), "en", None)
            .expect("resource");
        let e = t
            .trans_message(Some(b"foo"), &PhpArray::new(), Some(""), Some(locale))
            .expect_err(locale);
        assert!(is_invalid_argument(&e), "{locale}");
    }
}

#[test]
fn testTransValidLocale() {
    let _l = DefaultLocale::en();
    for locale in VALID_LOCALES {
        let t = with_array(locale);
        t.add_resource("array", array(&[("test", "OK")]), locale, None)
            .expect("resource");
        assert_eq!(trans(&t, "test"), "OK", "{locale}");
        assert_eq!(
            trans_in(&t, "test", &PhpArray::new(), None, Some(locale)),
            "OK"
        );
    }
}

#[test]
fn testFlattenedTrans() {
    let _l = DefaultLocale::en();
    let nested = |pairs: Vec<(&str, Value)>| {
        let mut a = PhpArray::new();
        for (k, v) in pairs {
            a.insert(k, v);
        }
        Value::Array(a)
    };
    let messages = nested(vec![
        (
            "symfony",
            nested(vec![(
                "is",
                nested(vec![("great", Value::from("Symfony est super!"))]),
            )]),
        ),
        (
            "foo",
            nested(vec![
                ("bar", nested(vec![("baz", Value::from("Foo Bar Baz"))])),
                ("baz", Value::from("Foo Baz")),
            ]),
        ),
    ]);
    for (expected, id) in [
        ("Symfony est super!", "symfony.is.great"),
        ("Foo Bar Baz", "foo.bar.baz"),
        ("Foo Baz", "foo.baz"),
    ] {
        let t = with_array("en");
        t.add_resource("array", messages.clone(), "fr", Some(""))
            .expect("resource");
        assert_eq!(
            trans_in(&t, id, &PhpArray::new(), Some(""), Some("fr")),
            expected
        );
    }
}

#[test]
fn testTransNullId() {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    t.add_resource("array", array(&[("foo", "foofoo")]), "en", None)
        .expect("resource");
    let translated = t
        .trans_message(None, &PhpArray::new(), None, None)
        .expect("trans");
    assert_eq!(translated.as_bytes(), b"");
    assert!(t.get_catalogues().is_empty());
}

/// `createMock(IntlFormatterInterface::class)` expecting one
/// `formatIntl('hello intl', 'en', [])`.
#[derive(Default)]
struct IntlFormatterMock {
    calls: Mutex<Vec<(Vec<u8>, String, PhpArray)>>,
}

impl IntlFormatterInterface for IntlFormatterMock {
    fn format_intl(
        &self,
        message: &[u8],
        locale: &str,
        parameters: &PhpArray,
    ) -> Result<PhpString, Thrown> {
        self.calls.lock().expect("calls").push((
            message.to_vec(),
            locale.to_owned(),
            parameters.clone(),
        ));
        Ok(PhpString::from(&b"hello intl"[..]))
    }
}

#[test]
fn testIntlDomainOverlapseWithIntlResourceBefore() {
    let _l = DefaultLocale::en();
    let mock = Arc::new(IntlFormatterMock::default());
    let formatter = MessageFormatter::new(None, Some(mock.clone()));
    let t = Translator::new(
        "en",
        Some(Arc::new(formatter)),
        None,
        false,
        PhpArray::new(),
    )
    .expect("translator");
    t.add_loader("array", Arc::new(ArrayLoader));
    t.add_resource(
        "array",
        array(&[("some_message", "hello intl")]),
        "en",
        Some("messages+intl-icu"),
    )
    .expect("resource");
    t.add_resource(
        "array",
        array(&[("some_message", "hello")]),
        "en",
        Some("messages"),
    )
    .expect("resource");
    assert_eq!(
        trans_in(&t, "some_message", &PhpArray::new(), Some("messages"), None),
        "hello"
    );
    t.add_resource(
        "array",
        array(&[("some_message", "hello intl")]),
        "en",
        Some("messages+intl-icu"),
    )
    .expect("resource");
    assert_eq!(
        trans_in(&t, "some_message", &PhpArray::new(), Some("messages"), None),
        "hello intl"
    );
    let calls = mock.calls.lock().expect("calls");
    assert_eq!(
        *calls,
        vec![(b"hello intl".to_vec(), "en".to_owned(), PhpArray::new())]
    );
}

#[test]
fn testMissingLoaderForResourceError() {
    let _l = DefaultLocale::en();
    let t = translator("en");
    t.add_resource("twig", Value::from("messages.en.twig"), "en", None)
        .expect("resource");
    let e = t.get_catalogue(Some("en")).expect_err("no loader");
    assert_eq!(e.class, Class::Runtime.name());
    assert_eq!(
        e.message.as_bytes(),
        b"No loader is registered for the \"twig\" format when loading the \"messages.en.twig\" resource."
    );
}

#[test]
fn testTransWithGlobalParameters() {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    t.add_resource(
        "array",
        array(&[("welcome", "Welcome {name}!")]),
        "en",
        None,
    )
    .expect("resource");
    t.add_resource(
        "array",
        array(&[("welcome", "Bienvenue {name}!")]),
        "fr",
        None,
    )
    .expect("resource");
    t.add_global_parameter("{name}", Value::from("Global name"));
    let name = |n: &str| {
        let mut p = PhpArray::new();
        p.insert("{name}", Value::from(n));
        p
    };
    assert_eq!(trans(&t, "welcome"), "Welcome Global name!");
    assert_eq!(
        trans_in(&t, "welcome", &PhpArray::new(), None, Some("fr")),
        "Bienvenue Global name!"
    );
    assert_eq!(
        trans_in(&t, "welcome", &name("John"), None, None),
        "Welcome John!"
    );
    assert_eq!(
        trans_in(&t, "welcome", &name("Jean"), None, Some("fr")),
        "Bienvenue Jean!"
    );
}

#[test]
fn testTransWithGlobalTranslatableParameters() {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    t.add_resource(
        "array",
        array(&[("welcome", "Welcome on {link}!")]),
        "en",
        None,
    )
    .expect("resource");
    t.add_resource(
        "array",
        array(&[("welcome", "Bienvenue sur {link}!")]),
        "fr",
        None,
    )
    .expect("resource");
    t.add_resource(
        "array",
        array(&[("url", "example.com/admin")]),
        "en",
        Some("globals"),
    )
    .expect("resource");
    t.add_resource(
        "array",
        array(&[("url", "example.fr/admin")]),
        "fr",
        Some("globals"),
    )
    .expect("resource");
    t.add_global_parameter(
        "{link}",
        TranslatableMessage::new("url", PhpArray::new(), Some("globals")).value(),
    );
    let link = |n: &str| {
        let mut p = PhpArray::new();
        p.insert("{link}", Value::from(n));
        p
    };
    assert_eq!(trans(&t, "welcome"), "Welcome on example.com/admin!");
    assert_eq!(
        trans_in(&t, "welcome", &PhpArray::new(), None, Some("fr")),
        "Bienvenue sur example.fr/admin!"
    );
    assert_eq!(
        trans_in(&t, "welcome", &link("other.com"), None, None),
        "Welcome on other.com!"
    );
    assert_eq!(
        trans_in(&t, "welcome", &link("autre.fr"), None, Some("fr")),
        "Bienvenue sur autre.fr!"
    );
}

const APPLES: &str = "{apples, plural, =0 {There are no apples} one {There is one apple} other {There are # apples}}";

fn apples(count: i64) -> PhpArray {
    let mut p = PhpArray::new();
    p.insert("{apples}", Value::Int(count));
    p
}

// getTransICUTests(): expected, id, translation, parameters, locale, domain
#[rstest]
#[case::data_set_0("There are no apples", apples(0))]
#[case::data_set_1("There is one apple", apples(1))]
#[case::data_set_2("There are 3 apples", apples(3))]
fn testTransICU(#[case] expected: &str, #[case] parameters: PhpArray) {
    let _l = DefaultLocale::en();
    let domain = "test+intl-icu";
    let t = with_array("en");
    t.add_resource("array", array(&[(APPLES, APPLES)]), "en", Some(domain))
        .expect("resource");
    let translated = t
        .trans_message(
            Some(APPLES.as_bytes()),
            &parameters,
            Some(domain),
            Some("en"),
        )
        .expect("trans");
    assert_eq!(translated.to_string_lossy(), expected);
}

#[test]
fn testIntlFormattedDomain() {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    let mut bob = PhpArray::new();
    bob.insert("%name%", Value::from("Bob"));

    t.add_resource(
        "array",
        array(&[("some_message", "Hello %name%")]),
        "en",
        None,
    )
    .expect("resource");
    let translated = t
        .trans_message(Some(b"some_message"), &bob, None, None)
        .expect("trans");
    assert_eq!(translated.as_bytes(), b"Hello Bob");

    t.add_resource(
        "array",
        array(&[("some_message", "Hi {name}")]),
        "en",
        Some("messages+intl-icu"),
    )
    .expect("resource");
    let translated = t
        .trans_message(Some(b"some_message"), &bob, None, None)
        .expect("trans");
    assert_eq!(translated.as_bytes(), b"Hi Bob");
}

#[test]
fn testTransICUWithGlobalParameters() {
    let _l = DefaultLocale::en();
    let domain = "test+intl-icu";
    let t = with_array("en");
    t.add_resource("array", array(&[("apples", APPLES)]), "en", Some(domain))
        .expect("resource");
    t.add_global_parameter("{apples}", Value::Int(42));

    let translated = t
        .trans_message(Some(b"apples"), &PhpArray::new(), Some(domain), None)
        .expect("trans");
    assert_eq!(translated.as_bytes(), b"There are 42 apples");
    let translated = t
        .trans_message(Some(b"apples"), &apples(1), Some(domain), None)
        .expect("trans");
    assert_eq!(translated.as_bytes(), b"There is one apple");
}

/// `new TranslatableMessage($message, $parameters)`.
fn translatable(message: &str, parameters: &[(&str, Value)]) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in parameters {
        array.insert(*key, value.clone());
    }
    TranslatableMessage::new(message, array, None).value()
}

#[test]
fn testAddingAResourceRefreshesTranslatedGlobalParameters() {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    t.add_resource(
        "array",
        array(&[("welcome", "Hello {team}"), ("team", "Blue")]),
        "en",
        None,
    )
    .expect("resource");
    t.add_global_parameter("{team}", translatable("team", &[]));

    assert_eq!("Hello Blue", trans(&t, "welcome"));
    t.add_resource("array", array(&[("team", "Green")]), "en", None)
        .expect("resource");
    assert_eq!("Hello Green", trans(&t, "welcome"));
}

#[test]
fn testAddingAResourceRefreshesImplicitFallbacks() {
    let _l = DefaultLocale::en();
    let t = with_array("fr_CA");
    t.add_resource("array", array(&[("tea", "thé")]), "fr", None)
        .expect("resource");

    assert_eq!("thé", trans(&t, "tea"));
    t.add_resource("array", array(&[("tea", "thé vert")]), "fr", None)
        .expect("resource");
    assert_eq!("thé vert", trans(&t, "tea"));
}

#[test]
fn testChangingFallbacksRefreshesTranslatedGlobalParameters() {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    t.add_resource("array", array(&[("welcome", "Hello {team}")]), "en", None)
        .expect("resource");
    t.add_resource("array", array(&[("team", "Bleu")]), "fr", None)
        .expect("resource");
    t.add_resource("array", array(&[("team", "Blau")]), "de", None)
        .expect("resource");
    t.add_global_parameter("{team}", translatable("team", &[]));

    t.set_fallback_locales(&["fr"]).expect("fallback");
    assert_eq!("Hello Bleu", trans(&t, "welcome"));
    t.set_fallback_locales(&["de"]).expect("fallback");
    assert_eq!("Hello Blau", trans(&t, "welcome"));
}

#[test]
fn testNestedTranslatableGlobalParameters() {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    t.add_resource(
        "array",
        array(&[
            ("title", "Report %brand%"),
            ("brand", "%color% Team"),
            ("color", "Blue"),
        ]),
        "en",
        None,
    )
    .expect("resource");
    t.add_global_parameter("%brand%", translatable("brand", &[]));
    t.add_global_parameter("%color%", translatable("color", &[]));

    assert_eq!("Report Blue Team", trans(&t, "title"));
    let other = messages(&[("%brand%", "Other")]);
    assert_eq!("Report Other", trans_in(&t, "title", &other, None, None));
    assert_eq!("Report Blue Team", trans(&t, "title"));
}

#[test]
fn testNestedIcuGlobalParameters() {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    t.add_resource(
        "array",
        array(&[
            ("title", "Report {brand}"),
            ("brand", "{count, plural, other {{color} Team}}"),
            ("color", "Blue"),
        ]),
        "en",
        Some("messages+intl-icu"),
    )
    .expect("resource");
    t.add_global_parameter(
        "{brand}",
        translatable("brand", &[("count", Value::from(2))]),
    );
    t.add_global_parameter("%color%", translatable("color", &[]));

    assert_eq!("Report Blue Team", trans(&t, "title"));
}

#[test]
fn testCircularGlobalParameterKeepsTheUnresolvedPlaceholder() {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    t.add_resource(
        "array",
        array(&[("title", "Report %name%"), ("name", "%name%")]),
        "en",
        None,
    )
    .expect("resource");
    t.add_global_parameter("%name%", translatable("name", &[]));

    assert_eq!("Report %name%", trans(&t, "title"));
}

#[rstest]
#[case(["a", "b"])]
#[case(["b", "a"])]
fn testMutuallyRecursiveGlobalParametersKeepTheirOwnPlaceholders(#[case] order: [&str; 2]) {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    t.add_resource(
        "array",
        array(&[
            ("title", "%a% / %b% / %color%"),
            ("a", "%b%"),
            ("b", "%a%"),
            ("color", "Blue"),
        ]),
        "en",
        None,
    )
    .expect("resource");
    for key in order {
        t.add_global_parameter(&format!("%{key}%"), translatable(key, &[]));
    }
    t.add_global_parameter("%color%", translatable("color", &[]));

    assert_eq!("%a% / %b% / Blue", trans(&t, "title"));
}

#[test]
fn testLiteralTextIsNotAnIcuGlobalReference() {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    t.add_resource(
        "array",
        array(&[
            ("title", "{a} / {b}"),
            ("a", "beta '{b}' {count, plural, other {b}}"),
            ("b", "{a} Team"),
        ]),
        "en",
        Some("messages+intl-icu"),
    )
    .expect("resource");
    t.add_global_parameter("{a}", translatable("a", &[("count", Value::from(2))]));
    t.add_global_parameter("{b}", translatable("b", &[]));

    assert_eq!("beta {b} b / beta {b} b Team", trans(&t, "title"));
}

#[test]
fn testLocalParameterBreaksACycle() {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    t.add_resource(
        "array",
        array(&[("title", "%a% / %b%"), ("a", "%b%"), ("b", "%a%")]),
        "en",
        None,
    )
    .expect("resource");
    t.add_global_parameter("%a%", translatable("a", &[("%b%", Value::from("Blue"))]));
    t.add_global_parameter("%b%", translatable("b", &[]));

    assert_eq!("Blue / Blue", trans(&t, "title"));
}

#[test]
fn testCircularGlobalParametersAroundTextKeepTheirPlaceholders() {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    t.add_resource(
        "array",
        array(&[
            ("title", "%a% / %b% / %c%"),
            ("a", "A(%b%)"),
            ("b", "B(%a%)"),
            ("c", "C(%c%)"),
        ]),
        "en",
        None,
    )
    .expect("resource");
    t.add_global_parameter("%a%", translatable("a", &[]));
    t.add_global_parameter("%b%", translatable("b", &[]));
    t.add_global_parameter("%c%", translatable("c", &[]));

    assert_eq!("%a% / %b% / %c%", trans(&t, "title"));
}

#[rstest]
#[case::plural(None, "one {b}|many", "%count%")]
#[case::icu_plural(
    Some("messages+intl-icu"),
    "{count, plural, one {{b}} other {many}}",
    "count"
)]
fn testGlobalParameterReferencedInAnUnselectedBranchIsNotACycle(
    #[case] domain: Option<&str>,
    #[case] a: &str,
    #[case] count: &str,
    #[values(["a", "b"], ["b", "a"])] order: [&str; 2],
) {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    let resource = array(&[("title", "{a} / {b}"), ("a", a), ("b", "{a}")]);
    t.add_resource("array", resource, "en", domain)
        .expect("resource");
    for key in order {
        let count = [(count, Value::Int(5))];
        let parameters: &[(&str, Value)] = if key == "a" { &count } else { &[] };
        t.add_global_parameter(&format!("{{{key}}}"), translatable(key, parameters));
    }

    assert_eq!("many / many", trans(&t, "title"));
}

#[test]
fn testTranslatableGlobalParameterWithIcuMessage() {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    t.add_resource(
        "array",
        array(&[("welcome", "Welcome on {url}!")]),
        "en",
        None,
    )
    .expect("resource");
    t.add_resource(
        "array",
        array(&[("url", "{scheme}example.com")]),
        "en",
        Some("global+intl-icu"),
    )
    .expect("resource");
    let scheme = messages(&[("scheme", "https://")]);
    let url = TranslatableMessage::new("url", scheme, Some("global"));
    t.add_global_parameter("{url}", url.value());

    assert_eq!("Welcome on https://example.com!", trans(&t, "welcome"));
}

#[test]
fn testGlobalParameterFailureIsNotCached() {
    let _l = DefaultLocale::en();
    let t = with_array("en");
    t.add_resource("array", array(&[("title", "Report %a%")]), "en", None)
        .expect("resource");
    t.add_resource(
        "array",
        array(&[("a", "{invalid")]),
        "en",
        Some("messages+intl-icu"),
    )
    .expect("resource");
    t.add_global_parameter("%a%", translatable("a", &[]));

    for _ in 0..2 {
        let error = t
            .trans_message(Some(b"title"), &PhpArray::new(), None, None)
            .expect_err("an exception");
        assert!(is_invalid_argument(&error), "{error:?}");
    }
}
