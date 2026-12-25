//! FilteringProviderTest.php at symfony/translation v8.1.15. Names and
//! assertions are PHPUnit's; the provider mock records the arguments of
//! `read()`.
//!
//! Upstream: symfony/translation Tests/Provider/FilteringProviderTest.php

use std::sync::{Arc, Mutex};

use php_value::{PhpArray, PhpString, Thrown, Value};
use rstest::rstest;
use symfony_translation::provider::{FilteringProvider, ProviderInterface};
use symfony_translation::translator_bag::{TranslatorBag, TranslatorBagInterface};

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
