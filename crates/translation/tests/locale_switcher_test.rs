//! LocaleSwitcherTest.php at symfony/translation v8.2.3. Names and
//! assertions are PHPUnit's. `DummyLocaleAware` is a PHP object here, as
//! the switcher calls its services' `setLocale()` by name; the request
//! context is the routing component's `RequestContextObject`.
//! `\Locale::getDefault()` is per thread, so `setUp()`/`tearDown()`
//! need not restore it.
//!
//! Upstream: symfony/translation Tests/LocaleSwitcherTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use php2rs_rustfony_translation::LocaleSwitcher;
use symfony_routing::request_context::RequestContext;
use symfony_routing::request_context_object::RequestContextObject;

/// `DummyLocaleAware`.
#[derive(Debug)]
struct DummyLocaleAware(Mutex<String>);

impl DummyLocaleAware {
    fn new(locale: &str) -> Arc<Self> {
        Arc::new(Self(Mutex::new(locale.to_owned())))
    }

    fn get_locale(&self) -> String {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl PhpObject for DummyLocaleAware {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Translation\\Tests\\DummyLocaleAware"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name {
            "setLocale" => {
                let locale = arguments.first().and_then(Value::to_php_string)?;
                *self.0.lock().unwrap_or_else(PoisonError::into_inner) =
                    locale.to_string_lossy().into_owned();
                Some(Ok(Value::Null))
            }
            "getLocale" => Some(Ok(Value::String(PhpString::from(self.get_locale())))),
            _ => None,
        }
    }
}

#[test]
fn testCanSwitchLocale() {
    Locale::set_default("en");

    let service = DummyLocaleAware::new("en");
    let switcher = LocaleSwitcher::new("en", vec![Value::Object(service.clone())], None);

    assert_eq!(Locale::get_default(), "en");
    assert_eq!(service.get_locale(), "en");
    assert_eq!(switcher.get_locale(), "en");

    switcher.set_locale("fr").unwrap();

    assert_eq!(Locale::get_default(), "fr");
    assert_eq!(service.get_locale(), "fr");
    assert_eq!(switcher.get_locale(), "fr");
}

#[test]
fn testCanSwitchLocaleForCallback() {
    Locale::set_default("en");

    let service = DummyLocaleAware::new("en");
    let switcher = LocaleSwitcher::new("en", vec![Value::Object(service.clone())], None);

    assert_eq!(Locale::get_default(), "en");
    assert_eq!(service.get_locale(), "en");
    assert_eq!(switcher.get_locale(), "en");

    switcher
        .run_with_locale("fr", |locale| {
            assert_eq!(Locale::get_default(), "fr");
            assert_eq!(service.get_locale(), "fr");
            assert_eq!(switcher.get_locale(), "fr");
            assert_eq!(locale, "fr");
        })
        .unwrap();

    assert_eq!(Locale::get_default(), "en");
    assert_eq!(service.get_locale(), "en");
    assert_eq!(switcher.get_locale(), "en");
}

#[test]
fn testWithRequestContext() {
    let context = RequestContextObject::new(RequestContext::default());
    let service = LocaleSwitcher::new("en", Vec::new(), Some(Value::Object(context.clone())));

    assert_eq!(service.get_locale(), "en");

    service.set_locale("fr").unwrap();

    assert_eq!(service.get_locale(), "fr");
    assert_eq!(
        context.with(|c| c.parameter(b"_locale").cloned()),
        Some(Value::String(PhpString::from("fr")))
    );

    service.reset().unwrap();

    assert_eq!(service.get_locale(), "en");
    assert_eq!(
        context.with(|c| c.parameter(b"_locale").cloned()),
        Some(Value::String(PhpString::from("en")))
    );
}

#[test]
fn testLocaleAwareServicesAreIteratedOnce() {
    let service = DummyLocaleAware::new("en");
    let iterations = Arc::new(AtomicUsize::new(0));
    let switcher = LocaleSwitcher::with_iterable(
        "en",
        {
            let service = service.clone();
            let iterations = iterations.clone();
            move || {
                iterations.fetch_add(1, Ordering::Relaxed);
                Ok(vec![Value::Object(service.clone())])
            }
        },
        None,
    );

    switcher.set_locale("fr").unwrap();
    assert_eq!("fr", service.get_locale());

    switcher.reset().unwrap();
    assert_eq!("en", service.get_locale());

    assert_eq!(1, iterations.load(Ordering::Relaxed));
}
