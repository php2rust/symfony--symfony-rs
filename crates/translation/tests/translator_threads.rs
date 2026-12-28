//! A translator that several threads share. PHP has no threads: a
//! catalogue that is still loading is never seen there.
//!
//! Upstream: none

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_translation::{
    ArrayLoader, Error, LoaderInterface, MessageCatalogue, Translator,
};

use crate::common::messages;

/// An `ArrayLoader` that tells when it starts and goes on when it is told.
struct SlowLoader {
    started: Mutex<Sender<()>>,
    go_on: Mutex<Receiver<()>>,
    loads: Arc<AtomicUsize>,
}

impl LoaderInterface for SlowLoader {
    fn load(
        &self,
        resource: &[u8],
        locale: &[u8],
        domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        ArrayLoader.load(resource, locale, domain)
    }

    fn load_value(
        &self,
        resource: &Value,
        locale: &[u8],
        domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        self.started.lock().unwrap().send(()).unwrap();
        self.go_on.lock().unwrap().recv().unwrap();
        ArrayLoader.load_value(resource, locale, domain)
    }
}

/// `$translator->trans('foo', [], null, $locale)`.
fn trans(translator: &Translator, locale: &str) -> String {
    translator
        .trans_message(Some(b"foo"), &PhpArray::new(), None, Some(locale))
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// Translates in `locale` on two threads, the second one while the loader
/// is at work.
fn trans_while_loading(locale: &str, fallbacks: &[&str]) -> (String, String, usize) {
    let (started, has_started) = channel();
    let (go_on, may_go_on) = channel();
    let loads = Arc::new(AtomicUsize::new(0));
    let translator = Translator::new("en", None, None, false, PhpArray::new()).unwrap();
    translator.set_fallback_locales(fallbacks).unwrap();
    translator.add_loader(
        "slow",
        Arc::new(SlowLoader {
            started: Mutex::new(started),
            go_on: Mutex::new(may_go_on),
            loads: Arc::clone(&loads),
        }),
    );
    let resource = Value::Array(messages(&[("foo", "bar")]));
    translator
        .add_resource("slow", resource, "en", None)
        .unwrap();

    let (first, second) = thread::scope(|scope| {
        let first = scope.spawn(|| trans(&translator, locale));
        has_started.recv().unwrap();
        let second = scope.spawn(|| trans(&translator, locale));
        // Time for the second thread to look at the unfinished catalogue.
        thread::sleep(Duration::from_millis(100));
        go_on.send(()).unwrap();
        // Released again, should the second thread load the resource too.
        go_on.send(()).unwrap();
        (first.join().unwrap(), second.join().unwrap())
    });
    (first, second, loads.load(Ordering::SeqCst))
}

#[test]
fn another_thread_waits_for_the_catalogue() {
    let expected = ("bar".to_owned(), "bar".to_owned(), 1);
    assert_eq!(trans_while_loading("en", &[]), expected);
}

#[test]
fn another_thread_waits_for_the_fallback_catalogues() {
    let expected = ("bar".to_owned(), "bar".to_owned(), 1);
    assert_eq!(trans_while_loading("fr", &["en"]), expected);
}
