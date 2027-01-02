//! FilteringProviderTest.php at symfony/translation v8.2.3. Names and
//! assertions are PHPUnit's; the provider mock records the arguments of
//! `read()`.
//!
//! Upstream: symfony/translation Tests/Provider/FilteringProviderTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, php_array};
use php2rs_rustfony_translation::provider::{FilteringProvider, ProviderInterface};
use php2rs_rustfony_translation::translator_bag::{TranslatorBag, TranslatorBagInterface};
use rstest::rstest;

/// `createMock(ProviderInterface::class)` whose `read()` returns
/// `$expectedBag` and records its arguments.
#[derive(Debug)]
struct ReadMock {
    bag: Arc<TranslatorBag>,
    reads: Mutex<Vec<(PhpArray, PhpArray)>>,
}

impl ProviderInterface for ReadMock {
    fn class(&self) -> &'static str {
        "Mock_ProviderInterface"
    }

    fn to_php_string(&self) -> PhpString {
        PhpString::default()
    }

    fn write(&self, _translator_bag: &dyn TranslatorBagInterface) -> Result<(), Thrown> {
        Ok(())
    }

    fn read(&self, domains: &PhpArray, locales: &PhpArray) -> Result<Arc<TranslatorBag>, Thrown> {
        self.reads
            .lock()
            .unwrap()
            .push((domains.clone(), locales.clone()));
        Ok(self.bag.clone())
    }

    fn delete(&self, _translator_bag: &dyn TranslatorBagInterface) -> Result<(), Thrown> {
        Ok(())
    }
}

#[rstest]
fn testReadDelegatesWithFilteredLocales() {
    let expected_bag = Arc::new(TranslatorBag::new());
    let inner_provider = Arc::new(ReadMock {
        bag: expected_bag.clone(),
        reads: Mutex::new(Vec::new()),
    });

    let filtering_provider = FilteringProvider::new(
        inner_provider.clone(),
        &PhpArray::list([
            Value::from("en"),
            Value::from("fr"),
            Value::Null,
            Value::from(""),
        ]),
        PhpArray::list([Value::from("messages"), Value::from("validators")]),
    );

    let result = filtering_provider
        .read(
            &PhpArray::list([Value::from("messages"), Value::from("custom")]),
            &PhpArray::list([
                Value::from(""),
                Value::Null,
                Value::from("en"),
                Value::from("fr"),
            ]),
        )
        .unwrap();

    // `expects($this->once())->method('read')->with(['messages'], ['en', 'fr'])`.
    assert_eq!(
        *inner_provider.reads.lock().unwrap(),
        [(
            PhpArray::list([Value::from("messages")]),
            PhpArray::list([Value::from("en"), Value::from("fr")]),
        )]
    );
    assert!(Arc::ptr_eq(&expected_bag, &result));
}

/// The reads of the inner provider, and the bag, for `read($domains,
/// $locales)` of a filtering provider.
fn read(
    configured_locales: &[&str],
    configured_domains: PhpArray,
    domains: &[&str],
    locales: &[&str],
) -> (Vec<(PhpArray, PhpArray)>, Arc<TranslatorBag>) {
    let inner_provider = Arc::new(ReadMock {
        bag: Arc::new(TranslatorBag::new()),
        reads: Mutex::new(Vec::new()),
    });
    let filtering_provider = FilteringProvider::new(
        inner_provider.clone(),
        &list(configured_locales),
        configured_domains,
    );
    let bag = filtering_provider
        .read(&list(domains), &list(locales))
        .unwrap();
    let reads = inner_provider.reads.lock().unwrap().clone();
    (reads, bag)
}

fn list(values: &[&str]) -> PhpArray {
    PhpArray::list(values.iter().map(|value| Value::from(*value)))
}

#[rstest]
fn testReadKeepDomainKeys() {
    let (reads, _) = read(
        &["en"],
        php_array!["foo" => "bar", "baz" => "qux"],
        &["bar"],
        &["en"],
    );
    assert_eq!(reads, [(php_array!["foo" => "bar"], list(&["en"]))]);
}

#[rstest]
fn testReadNoLocalesWithoutConfiguredLocales() {
    let (reads, _) = read(&[], list(&["messages"]), &["messages"], &[]);
    assert_eq!(reads, [(list(&["messages"]), list(&[]))]);
}

#[rstest]
fn testReadNoLocalesFallsBackToConfiguredLocales() {
    let (reads, _) = read(&["en", "fr"], list(&["messages"]), &["messages"], &[]);
    assert_eq!(reads, [(list(&["messages"]), list(&["en", "fr"]))]);
}

#[rstest]
fn testReadNoMatchingLocales() {
    let (reads, bag) = read(&["en"], list(&["messages"]), &["messages"], &["fr"]);
    assert_eq!(0, reads.len());
    assert_eq!(0, bag.get_catalogues().len());
}

#[rstest]
fn testReadNoDomainsWithoutConfiguredDomains() {
    let (reads, _) = read(&["en"], list(&[]), &[], &["en"]);
    assert_eq!(reads, [(list(&[]), list(&["en"]))]);
}

#[rstest]
fn testReadNoDomainsFallsBackToConfiguredDomains() {
    let (reads, _) = read(&["en"], list(&["messages", "validators"]), &[], &["en"]);
    assert_eq!(reads, [(list(&["messages", "validators"]), list(&["en"]))]);
}

#[rstest]
fn testReadNoMatchingDomains() {
    let (reads, bag) = read(&["en"], list(&["messages"]), &["validators"], &["en"]);
    assert_eq!(0, reads.len());
    assert_eq!(1, bag.get_catalogues().len());
    let catalogue = bag.get_catalogue(Some("en")).unwrap();
    assert_eq!(0, catalogue.get_domains().len());
}

#[rstest]
fn testReadRequestedLocalesWithoutConfiguredLocales() {
    let (reads, _) = read(&[], list(&["messages"]), &["messages"], &["fr"]);
    assert_eq!(reads, [(list(&["messages"]), list(&["fr"]))]);
}

#[rstest]
fn testReadKeepsRequestedLocalesThatAreConfigured() {
    let (reads, _) = read(
        &["fr", "en"],
        list(&["messages"]),
        &["messages"],
        &["fr", "de"],
    );
    assert_eq!(reads, [(list(&["messages"]), list(&["fr"]))]);
}

#[rstest]
fn testReadNoMatchingDomainsKeepsMatchingLocalesOnly() {
    let (reads, bag) = read(
        &["fr", "en"],
        list(&["messages"]),
        &["validators"],
        &["fr", "de"],
    );
    assert_eq!(0, reads.len());
    let locales: Vec<String> = bag
        .get_catalogues()
        .iter()
        .map(|catalogue| catalogue.get_locale().to_string_lossy().into_owned())
        .collect();
    assert_eq!(["fr"], locales.as_slice());
}
