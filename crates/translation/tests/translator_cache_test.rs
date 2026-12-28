//! TranslatorCacheTest.php at symfony/translation v8.2.2. Names and
//! assertions are PHPUnit's.
//!
//! The test resource classes are registered with the cache factory, as
//! PHP's autoloader would find them when the meta file is read.
//!
//! Upstream: symfony/translation Tests/TranslatorCacheTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_translation::{ArrayLoader, LoaderInterface, MessageCatalogue, Translator};
use rstest::rstest;
use symfony_config::config_cache::ResourceClasses;
use symfony_config::config_cache_factory::ConfigCacheFactory;
use symfony_config::resource::{ResourceInterface, SelfCheckingResourceInterface};

use crate::common::{DefaultLocale, TmpDir, messages};

const STALE_CLASS: &str = "Symfony\\Component\\Translation\\Tests\\StaleResource";

/// `StaleResource`: never fresh.
#[derive(Debug)]
struct StaleResource;

impl ResourceInterface for StaleResource {
    fn class(&self) -> &str {
        STALE_CLASS
    }

    fn to_string(&self) -> Vec<u8> {
        Vec::new()
    }

    fn serialize(&self) -> Result<PhpArray, symfony_config::Error> {
        Ok(PhpArray::new())
    }

    fn as_self_checking(&self) -> Option<&dyn SelfCheckingResourceInterface> {
        Some(self)
    }
}

impl SelfCheckingResourceInterface for StaleResource {
    fn is_fresh(&self, _timestamp: i64) -> Result<bool, symfony_config::Error> {
        Ok(false)
    }
}

/// A `LoaderInterface` mock that returns one catalogue and counts its calls.
struct CountingLoader {
    catalogue: MessageCatalogue,
    calls: AtomicUsize,
}

impl LoaderInterface for CountingLoader {
    fn load(
        &self,
        _resource: &[u8],
        _locale: &[u8],
        _domain: &[u8],
    ) -> Result<MessageCatalogue, php2rs_rustfony_translation::Error> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.catalogue.clone())
    }

    fn load_value(
        &self,
        _resource: &Value,
        locale: &[u8],
        domain: &[u8],
    ) -> Result<MessageCatalogue, php2rs_rustfony_translation::Error> {
        self.load(b"", locale, domain)
    }
}

/// `createFailingLoader()`: `load()` must never be called.
struct FailingLoader;

impl LoaderInterface for FailingLoader {
    fn load(
        &self,
        _resource: &[u8],
        _locale: &[u8],
        _domain: &[u8],
    ) -> Result<MessageCatalogue, php2rs_rustfony_translation::Error> {
        panic!("the failing loader was called");
    }

    fn load_value(
        &self,
        _resource: &Value,
        _locale: &[u8],
        _domain: &[u8],
    ) -> Result<MessageCatalogue, php2rs_rustfony_translation::Error> {
        panic!("the failing loader was called");
    }
}

fn translator(locale: &str, dir: &TmpDir, debug: bool) -> Translator {
    let t = Translator::new(locale, None, Some(&dir.bytes()), debug, PhpArray::new())
        .expect("translator");
    let mut classes = ResourceClasses::default();
    classes.register(STALE_CLASS, Arc::new(|_| Ok(Arc::new(StaleResource) as _)));
    t.set_config_cache_factory(Arc::new(
        ConfigCacheFactory::new(debug).with_classes(classes),
    ));
    t
}

fn trans(t: &Translator, id: &str) -> String {
    t.trans_message(Some(id.as_bytes()), &PhpArray::new(), None, None)
        .expect("trans")
        .to_string_lossy()
        .into_owned()
}

fn array(pairs: &[(&str, &str)]) -> Value {
    Value::Array(messages(pairs))
}

fn trans_in(t: &Translator, id: &str, domain: &str) -> String {
    t.trans_message(Some(id.as_bytes()), &PhpArray::new(), Some(domain), None)
        .expect("trans")
        .to_string_lossy()
        .into_owned()
}

#[rstest]
#[case::data_set_0(true)]
#[case::data_set_1(false)]
fn testThatACacheIsUsed(#[case] debug: bool) {
    let _l = DefaultLocale::en();
    let dir = TmpDir::new("sf_translation");
    let (locale, format, msgid) = ("any_locale", "some_format", "test");
    let intl = format!("{msgid}+intl");

    // Prime the cache
    let t = translator(locale, &dir, debug);
    t.add_loader(format, Arc::new(ArrayLoader));
    t.add_resource(format, array(&[(msgid, "OK")]), locale, None)
        .expect("resource");
    t.add_resource(
        format,
        array(&[(&intl, "OK")]),
        locale,
        Some("messages+intl-icu"),
    )
    .expect("resource");
    trans(&t, msgid);
    trans_in(&t, &intl, "messages+intl-icu");

    // Try again and see we get a valid result whilst no loader can be used
    let t = translator(locale, &dir, debug);
    t.add_loader(format, Arc::new(FailingLoader));
    t.add_resource(format, array(&[(msgid, "OK")]), locale, None)
        .expect("resource");
    t.add_resource(
        format,
        array(&[(&intl, "OK")]),
        locale,
        Some("messages+intl-icu"),
    )
    .expect("resource");
    assert_eq!(
        trans(&t, msgid),
        "OK",
        "-> caching does not work in {}",
        if debug { "debug" } else { "production" }
    );
    assert_eq!(trans_in(&t, &intl, "messages+intl-icu"), "OK");
}

#[test]
fn testCatalogueIsReloadedWhenResourcesAreNoLongerFresh() {
    let _l = DefaultLocale::en();
    let dir = TmpDir::new("sf_translation");
    let (locale, format, msgid) = ("any_locale", "some_format", "test");
    let catalogue = MessageCatalogue::new(locale, PhpArray::new());
    catalogue.add_resource(Arc::new(StaleResource));
    let loader = Arc::new(CountingLoader {
        catalogue,
        calls: AtomicUsize::new(0),
    });

    // 1st pass
    let t = translator(locale, &dir, true);
    t.add_loader(format, loader.clone());
    t.add_resource(format, Value::Null, locale, None)
        .expect("resource");
    trans(&t, msgid);

    // 2nd pass
    let t = translator(locale, &dir, true);
    t.add_loader(format, loader.clone());
    t.add_resource(format, Value::Null, locale, None)
        .expect("resource");
    trans(&t, msgid);

    assert_eq!(loader.calls.load(Ordering::SeqCst), 2);
}

#[test]
fn testDifferentTranslatorsForSameLocaleDoNotOverwriteEachOthersCache() {
    let _l = DefaultLocale::en();
    for debug in [true, false] {
        let dir = TmpDir::new("sf_translation");
        let (locale, format, msgid) = ("any_locale", "some_format", "test");

        // Create a Translator and prime its cache
        let t = translator(locale, &dir, debug);
        t.add_loader(format, Arc::new(ArrayLoader));
        t.add_resource(format, array(&[(msgid, "OK")]), locale, None)
            .expect("resource");
        trans(&t, msgid);

        // Create another Translator with a different catalogue for the same locale
        let t = translator(locale, &dir, debug);
        t.add_loader(format, Arc::new(ArrayLoader));
        t.add_resource(format, array(&[(msgid, "FAIL")]), locale, None)
            .expect("resource");
        trans(&t, msgid);

        // Now the first translator must still have a usable cache.
        let t = translator(locale, &dir, debug);
        t.add_loader(format, Arc::new(FailingLoader));
        t.add_resource(format, array(&[(msgid, "OK")]), locale, None)
            .expect("resource");
        assert_eq!(trans(&t, msgid), "OK", "debug: {debug}");
    }
}

#[test]
fn testGeneratedCacheFilesAreOnlyBelongRequestedLocales() {
    let _l = DefaultLocale::en();
    let dir = TmpDir::new("sf_translation");
    let t = translator("a", &dir, false);
    t.set_fallback_locales(&["b"]).expect("fallbacks");
    trans(&t, "bar");
    let cached: Vec<_> = std::fs::read_dir(&dir.0)
        .expect("dir")
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().ends_with(".php"))
        .collect();
    assert_eq!(cached.len(), 1);
}

#[test]
fn testDifferentCacheFilesAreUsedForDifferentSetsOfFallbackLocales() {
    let _l = DefaultLocale::en();
    let dir = TmpDir::new("sf_translation");
    let t = translator("a", &dir, false);
    t.set_fallback_locales(&["b"]).expect("fallbacks");
    t.add_loader("array", Arc::new(ArrayLoader));
    t.add_resource("array", array(&[("foo", "foo (a)")]), "a", None)
        .expect("resource");
    t.add_resource("array", array(&[("bar", "bar (b)")]), "b", None)
        .expect("resource");
    assert_eq!(trans(&t, "bar"), "bar (b)");

    // Remove fallback locale
    t.set_fallback_locales(&[]).expect("fallbacks");
    assert_eq!(trans(&t, "bar"), "bar");

    // Use a fresh translator with no fallback locales, result should be the same
    let t = translator("a", &dir, false);
    t.add_loader("array", Arc::new(ArrayLoader));
    t.add_resource("array", array(&[("foo", "foo (a)")]), "a", None)
        .expect("resource");
    t.add_resource("array", array(&[("bar", "bar (b)")]), "b", None)
        .expect("resource");
    assert_eq!(trans(&t, "bar"), "bar");
}

#[test]
fn testPrimaryAndFallbackCataloguesContainTheSameMessagesRegardlessOfCaching() {
    let _l = DefaultLocale::en();
    let dir = TmpDir::new("sf_translation");
    let build = || {
        let t = translator("a", &dir, false);
        t.set_fallback_locales(&["b"]).expect("fallbacks");
        t.add_loader("array", Arc::new(ArrayLoader));
        t.add_resource("array", array(&[("foo", "foo (a)")]), "a", None)
            .expect("resource");
        t.add_resource("array", array(&[("foo", "foo (b)")]), "b", None)
            .expect("resource");
        t.add_resource("array", array(&[("bar", "bar (b)")]), "b", None)
            .expect("resource");
        t.add_resource(
            "array",
            array(&[("baz", "baz (b)")]),
            "b",
            Some("messages+intl-icu"),
        )
        .expect("resource");
        t
    };

    let catalogue = build().get_catalogue(Some("a")).expect("catalogue");
    assert!(!catalogue.defines(b"bar", b"messages"));
    let fallback = catalogue.get_fallback_catalogue().expect("fallback");
    assert!(fallback.defines(b"foo", b"messages"));

    // Behind the scenes, the cache is used.
    let catalogue = build().get_catalogue(Some("a")).expect("catalogue");
    assert!(!catalogue.defines(b"bar", b"messages"));
    let fallback = catalogue.get_fallback_catalogue().expect("fallback");
    assert!(fallback.defines(b"foo", b"messages"));
    assert!(fallback.defines(b"baz", b"messages+intl-icu"));
}

#[test]
fn testRefreshCacheWhenResourcesAreNoLongerFresh() {
    let _l = DefaultLocale::en();
    let dir = TmpDir::new("sf_translation");
    // createStub(SelfCheckingResourceInterface::class): isFresh() false
    let catalogue = MessageCatalogue::new("fr", PhpArray::new());
    catalogue.add_resource(Arc::new(StaleResource));
    let loader = Arc::new(CountingLoader {
        catalogue,
        calls: AtomicUsize::new(0),
    });

    // prime the cache
    let t = translator("fr", &dir, true);
    t.add_loader("loader", loader.clone());
    t.add_resource("loader", Value::from("foo"), "fr", None)
        .expect("resource");
    trans(&t, "foo");

    // prime the cache second time
    let t = translator("fr", &dir, true);
    t.add_loader("loader", loader.clone());
    t.add_resource("loader", Value::from("foo"), "fr", None)
        .expect("resource");
    trans(&t, "foo");

    assert_eq!(loader.calls.load(Ordering::SeqCst), 2);
}

#[test]
fn testCachedCatalogueIsReDumpedWhenCacheVaryChange() {
    let _l = DefaultLocale::en();
    let dir = TmpDir::new("sf_translation");
    let t =
        Translator::new("a", None, Some(&dir.bytes()), false, PhpArray::new()).expect("translator");
    t.add_loader("array", Arc::new(ArrayLoader));
    t.add_resource("array", array(&[("foo", "bar")]), "a", Some("messages"))
        .expect("resource");
    // Cached catalogue is dumped
    let translated = t
        .trans_message(Some(b"foo"), &PhpArray::new(), Some("messages"), Some("a"))
        .expect("trans");
    assert_eq!(translated.as_bytes(), b"bar");

    let vary = PhpArray::list([Value::from("vary")]);
    let t = Translator::new("a", None, Some(&dir.bytes()), false, vary).expect("translator");
    t.add_loader("array", Arc::new(ArrayLoader));
    t.add_resource("array", array(&[("foo", "ccc")]), "a", Some("messages"))
        .expect("resource");
    let translated = t
        .trans_message(Some(b"foo"), &PhpArray::new(), Some("messages"), Some("a"))
        .expect("trans");
    assert_eq!(translated.as_bytes(), b"ccc");
}
