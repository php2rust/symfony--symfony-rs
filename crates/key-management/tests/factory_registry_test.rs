//! `FactoryRegistry`.
//!
//! Upstream: symfony/key-management Tests/Factory/FactoryRegistryTest.php

use std::sync::Arc;

use php2rs_rustfony_key_management::exception::{Result, UNSUPPORTED_SCHEME};
use php2rs_rustfony_key_management::factory::{Factory, FactoryRegistry, KmsFactoryInterface};
use php2rs_rustfony_key_management::{Dsn, KmsInterface};

use crate::fixtures::in_memory;
use crate::support::{assert_throws, assert_throws_message};

/// A factory for one scheme, or for all.
struct SchemeFactory {
    scheme: Option<&'static str>,
    kms: Arc<dyn KmsInterface>,
}

impl KmsFactoryInterface for SchemeFactory {
    fn supports(&self, dsn: &Dsn) -> bool {
        self.scheme.is_none_or(|scheme| dsn.scheme == scheme)
    }

    fn create(&self, _dsn: &Dsn) -> Result<Arc<dyn KmsInterface>> {
        Ok(Arc::clone(&self.kms))
    }
}

struct NonSupporting;

impl KmsFactoryInterface for NonSupporting {
    fn supports(&self, _dsn: &Dsn) -> bool {
        false
    }

    fn create(&self, _dsn: &Dsn) -> Result<Arc<dyn KmsInterface>> {
        panic!("should not be called");
    }
}

fn non_supporting() -> Factory {
    Arc::new(NonSupporting)
}

fn supporting(scheme: Option<&'static str>, kms: &Arc<dyn KmsInterface>) -> Factory {
    Arc::new(SchemeFactory {
        scheme,
        kms: Arc::clone(kms),
    })
}

#[track_caller]
fn assert_same(expected: &Arc<dyn KmsInterface>, kms: &Arc<dyn KmsInterface>) {
    assert!(Arc::ptr_eq(expected, kms));
}

#[test]
fn testFromStringDispatchesToTheFirstSupportingFactory() {
    let expected: Arc<dyn KmsInterface> = in_memory();
    let registry = FactoryRegistry::new(vec![
        non_supporting(),
        supporting(Some("memory"), &expected),
    ]);
    assert_same(
        &expected,
        &registry.from_string(b"memory://?keys[main]=00").unwrap(),
    );
}

#[test]
fn testCreateDispatchesByDsnObject() {
    let expected: Arc<dyn KmsInterface> = in_memory();
    let registry = FactoryRegistry::new(vec![supporting(None, &expected)]);
    assert_same(&expected, &registry.create(&Dsn::new("foo")).unwrap());
}

#[test]
fn testGeneratorFactoriesCanBeUsedAcrossLookups() {
    let dsn = Dsn::new("memory");
    let kms: Arc<dyn KmsInterface> = in_memory();
    let factories = vec![
        non_supporting(),
        supporting(Some("memory"), &kms),
        non_supporting(),
    ];
    let registry = FactoryRegistry::from_generator(factories.into_iter());

    assert!(registry.supports(&dsn));
    assert_same(&kms, &registry.create(&dsn).unwrap());
    assert!(!registry.supports(&Dsn::new("unknown")));
    assert_same(&kms, &registry.create(&dsn).unwrap());
}

#[test]
fn testTaggedFactoriesAreOnlyLoadedUntilAMatchIsFound() {
    let registry = FactoryRegistry::from_rewindable(|| {
        let kms: Arc<dyn KmsInterface> = in_memory();
        Box::new(
            std::iter::once(supporting(None, &kms)).chain(std::iter::from_fn(|| {
                panic!("The second factory should not be loaded.")
            })),
        )
    });
    assert!(registry.supports(&Dsn::new("memory")));
}

#[test]
fn testSupportsReportsTrueWhenAnyFactoryMatches() {
    let registry = FactoryRegistry::new(vec![
        non_supporting(),
        supporting(Some("memory"), &(in_memory() as Arc<dyn KmsInterface>)),
    ]);
    assert!(registry.supports(&Dsn::new("memory")));
    assert!(!registry.supports(&Dsn::new("other")));
}

#[test]
fn testNoMatchingFactoryThrowsUnsupportedScheme() {
    let registry = FactoryRegistry::new(vec![non_supporting()]);
    assert_throws_message(
        UNSUPPORTED_SCHEME,
        "\"unknown\"",
        registry.from_string(b"unknown://anywhere"),
    );
}

#[test]
fn testEmptyFactoryListThrowsUnsupportedScheme() {
    let registry = FactoryRegistry::new(Vec::new());
    assert_throws(
        UNSUPPORTED_SCHEME,
        registry.from_string(b"sodium://?keys[main]=00"),
    );
}
