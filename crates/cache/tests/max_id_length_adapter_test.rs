//! MaxIdLengthAdapterTest.php at symfony/cache: an `AbstractAdapter` whose
//! ids are at most 50 bytes long. The anonymous subclasses are
//! [`MaxIdLength`] backends; upstream's reflection on `getId()` and
//! `versioningIsEnabled` is `AbstractAdapter::id()` and
//! `enable_versioning()` (which also forgets the namespace version and the
//! ids, as `getId()` does when versioning is on and no version is known).
//!
//! Upstream: symfony/cache Tests/Adapter/MaxIdLengthAdapterTest.php

use std::collections::VecDeque;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::abstract_adapter::Backend;
use php2rs_rustfony_cache::exception::Kind;
use php2rs_rustfony_cache::value_wrapper::Packed;
use php2rs_rustfony_cache::{AbstractAdapter, Exception};
use psr_cache::{CacheItemPoolInterface, Throwable};

/// `abstract class MaxIdLengthAdapter extends AbstractAdapter`, with
/// `doHave()` checking the ids it is given against `series` (`None`:
/// not expected to be called) and `doFetch()` giving `fetch` (`None`:
/// not expected to be called).
struct MaxIdLength {
    series: Option<Mutex<VecDeque<&'static str>>>,
    fetch: Option<&'static str>,
}

impl MaxIdLength {
    fn not_expected(method: &str) -> Throwable {
        Exception::new(
            Kind::Logic,
            format!("\"{method}()\" was not expected to be called."),
        )
        .thrown()
    }
}

const CLASS: &str = "Symfony\\Component\\Cache\\Tests\\Adapter\\MaxIdLengthAdapter";

impl Backend for MaxIdLength {
    const CLASS: &'static str = CLASS;

    fn max_id_length(&self) -> Option<usize> {
        Some(50)
    }

    fn do_fetch(&self, _ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        match self.fetch {
            // return ['2:']
            Some(version) => Ok(vec![(b"0".to_vec(), Packed::Value(Value::from(version)))]),
            None => Err(Self::not_expected(&format!("{CLASS}::doFetch"))),
        }
    }

    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        let Some(series) = &self.series else {
            return Err(Self::not_expected(&format!("{CLASS}::doHave")));
        };
        let expected = series.lock().unwrap().pop_front();
        assert_eq!(expected.map(str::as_bytes), Some(id));
        Ok(false)
    }

    fn do_clear(&self, _namespace: &[u8]) -> Result<bool, Throwable> {
        Err(Self::not_expected(&format!("{CLASS}::doClear")))
    }

    fn do_delete(&self, _ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        Err(Self::not_expected(&format!("{CLASS}::doDelete")))
    }

    fn do_save(&self, _values: &[(Vec<u8>, Packed)], _lifetime: i64) -> Result<bool, Throwable> {
        Err(Self::not_expected(&format!("{CLASS}::doSave")))
    }

    fn duplicate(&self) -> Self {
        Self {
            series: self
                .series
                .as_ref()
                .map(|series| Mutex::new(series.lock().unwrap().clone())),
            fetch: self.fetch,
        }
    }
}

#[test]
fn testLongKey() {
    let cache = AbstractAdapter::new(
        MaxIdLength {
            series: Some(Mutex::new(VecDeque::from([
                "----------:0GTYWa9n4ed8vqNlOT2iEg:",
                "----------:---------------------------------------",
            ]))),
            fetch: None,
        },
        "-".repeat(10).as_bytes(),
        0,
    )
    .unwrap();

    cache.has_item("-".repeat(40).as_bytes()).unwrap();
    cache.has_item("-".repeat(39).as_bytes()).unwrap();
}

#[test]
fn testLongKeyVersioning() {
    let cache = AbstractAdapter::new(
        MaxIdLength {
            series: None,
            fetch: Some("2:"),
        },
        "-".repeat(26).as_bytes(),
        0,
    )
    .unwrap();

    let id = |n: usize| cache.id("-".repeat(n).as_bytes()).unwrap();

    // No versioning enabled
    assert_eq!(id(12), b"--------------------------:------------");
    assert!(id(12).len() <= 50);
    assert!(id(23).len() <= 50);
    assert!(id(40).len() <= 50);

    cache.enable_versioning(true);

    // Versioning enabled
    assert_eq!(id(12), b"--------------------------:2:------------");
    assert!(id(12).len() <= 50);
    assert!(id(23).len() <= 50);
    assert!(id(40).len() <= 50);
}

#[test]
fn testTooLongNamespace() {
    let error = AbstractAdapter::new(
        MaxIdLength {
            series: None,
            fetch: None,
        },
        "-".repeat(40).as_bytes(),
        0,
    )
    .unwrap_err();
    let exception = Exception::of(&*error).unwrap();
    assert_eq!(exception.kind, Kind::InvalidArgument);
    assert!(exception.message.contains(
        "Namespace must be 26 chars max, 40 given (\"----------------------------------------\")"
    ));
}
