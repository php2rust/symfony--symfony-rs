//! LoaderChainTest.php at symfony/serializer.
//! `testRejectsLoadersThatDoNotImplementTheInterface()` has no Rust form:
//! the chain takes `LoaderInterface` objects only.
//!
//! Upstream: symfony/serializer Tests/Mapping/Loader/LoaderChainTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_rustfony_serializer::Result;
use php2rs_rustfony_serializer::mapping::ClassMetadata;
use php2rs_rustfony_serializer::mapping::loader::{LoaderChain, LoaderInterface};

use crate::normalizer::support::expect_error;

/// The mock of a loader: what it returns, and how often it was called
/// with the `stdClass` metadata.
#[derive(Default)]
struct LoaderMock {
    returns: bool,
    calls: AtomicUsize,
}

impl LoaderMock {
    fn returning(returns: bool) -> Arc<Self> {
        Arc::new(Self {
            returns,
            calls: AtomicUsize::new(0),
        })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl LoaderInterface for LoaderMock {
    fn load_class_metadata(&self, class_metadata: &mut ClassMetadata) -> Result<bool> {
        assert_eq!("stdClass", class_metadata.get_name());
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.returns)
    }
}

/// `$chain->loadClassMetadata(new ClassMetadata(\stdClass::class))`.
fn load(chain: &LoaderChain) -> bool {
    chain
        .load_class_metadata(&mut ClassMetadata::new("stdClass", None))
        .unwrap()
}

#[test]
fn testAllLoadersAreCalled() {
    let loader_1 = LoaderMock::returning(false);
    let loader_2 = LoaderMock::returning(false);

    load(&LoaderChain::new(vec![loader_1.clone(), loader_2.clone()]));

    assert_eq!((1, 1), (loader_1.calls(), loader_2.calls()));
}

#[test]
fn testLoadersAreSkippedForClassesTheyDoNotMap() {
    let mapping = LoaderMock::returning(false);
    let other = LoaderMock::returning(false);

    let chain = LoaderChain::with_mapped_classes(
        vec![mapping.clone(), other.clone()],
        [(0, vec!["ArrayObject"])],
    )
    .unwrap();
    load(&chain);

    assert_eq!((0, 1), (mapping.calls(), other.calls()));
}

#[test]
fn testLoadersAreCalledForClassesTheyMap() {
    let mapping = LoaderMock::returning(false);

    let chain = LoaderChain::with_mapped_classes(
        vec![mapping.clone()],
        [(0, vec!["ArrayObject", "stdClass"])],
    )
    .unwrap();
    load(&chain);

    assert_eq!(1, mapping.calls());
}

#[test]
fn testMappedClassesForAnUnknownLoader() {
    expect_error(
        LoaderChain::with_mapped_classes(
            vec![LoaderMock::returning(false)],
            [(1, vec!["stdClass"])],
        ),
        "MappingException",
        Some("Mapped classes are declared for loader \"1\", which is not part of the chain."),
    );
}

#[test]
fn testReturnsTrueIfAnyLoaderReturnedTrue() {
    assert!(load(&LoaderChain::new(vec![
        LoaderMock::returning(true),
        LoaderMock::returning(false),
    ])));
}

#[test]
fn testReturnsFalseIfNoLoaderReturnedTrue() {
    assert!(!load(&LoaderChain::new(vec![LoaderMock::returning(false)])));
}
