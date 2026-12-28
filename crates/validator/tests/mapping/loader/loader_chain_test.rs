//! Port of LoaderChainTest.php. The mocks are loaders that count their
//! calls and return what the test gives.
//!
//! Upstream: symfony/validator Tests/Mapping/Loader/LoaderChainTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_rustfony_validator::Error;
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata;
use php2rs_rustfony_validator::mapping::loader::loader_chain::MappedClasses;
use php2rs_rustfony_validator::mapping::loader::{LoaderChain, LoaderInterface};

use crate::common::TestResult;

/// A loader stub: returns `result` and counts its calls, checking that
/// it gets metadata equal to `expected`.
#[derive(Debug)]
struct StubLoader {
    result: bool,
    expected: Option<String>,
    calls: AtomicUsize,
}

impl StubLoader {
    fn new(result: bool, expected: Option<&str>) -> Arc<Self> {
        Arc::new(Self {
            result,
            expected: expected.map(str::to_owned),
            calls: AtomicUsize::new(0),
        })
    }
}

impl LoaderInterface for StubLoader {
    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool, Error> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if let Some(expected) = &self.expected {
            assert_eq!(metadata.get_class_name(), expected);
        }
        Ok(self.result)
    }
}

#[test]
fn testAllLoadersAreCalled() -> TestResult {
    let mut metadata = ClassMetadata::new("\\stdClass");

    let loader1 = StubLoader::new(false, Some("\\stdClass"));
    let loader2 = StubLoader::new(false, Some("\\stdClass"));

    let chain = LoaderChain::new(vec![loader1.clone(), loader2.clone()]);

    chain.load_class_metadata(&mut metadata)?;
    assert_eq!(loader1.calls.load(Ordering::SeqCst), 1);
    assert_eq!(loader2.calls.load(Ordering::SeqCst), 1);
    Ok(())
}

#[test]
fn testReturnsTrueIfAnyLoaderReturnedTrue() -> TestResult {
    let mut metadata = ClassMetadata::new("\\stdClass");

    let chain = LoaderChain::new(vec![
        StubLoader::new(true, None),
        StubLoader::new(false, None),
    ]);

    assert!(chain.load_class_metadata(&mut metadata)?);
    Ok(())
}

#[test]
fn testReturnsFalseIfNoLoaderReturnedTrue() -> TestResult {
    let mut metadata = ClassMetadata::new("\\stdClass");

    let chain = LoaderChain::new(vec![
        StubLoader::new(false, None),
        StubLoader::new(false, None),
    ]);

    assert!(!chain.load_class_metadata(&mut metadata)?);
    Ok(())
}

/// `[$index => [$class => true, ...]]`.
fn mapped(index: usize, classes: &[&str]) -> MappedClasses {
    vec![(
        index,
        classes.iter().map(|class| (*class).to_owned()).collect(),
    )]
}

#[test]
fn testLoadersAreSkippedForClassesTheyDoNotMap() -> TestResult {
    let mut metadata = ClassMetadata::new("stdClass");

    let mapping = StubLoader::new(false, None);
    let other = StubLoader::new(false, Some("stdClass"));

    let chain = LoaderChain::with_mapped_classes(
        vec![mapping.clone(), other.clone()],
        mapped(0, &["ArrayObject"]),
    )?;
    chain.load_class_metadata(&mut metadata)?;

    assert_eq!(mapping.calls.load(Ordering::SeqCst), 0);
    assert_eq!(other.calls.load(Ordering::SeqCst), 1);
    Ok(())
}

#[test]
fn testLoadersAreCalledForClassesTheyMap() -> TestResult {
    let mut metadata = ClassMetadata::new("stdClass");

    let mapping = StubLoader::new(false, Some("stdClass"));

    let chain = LoaderChain::with_mapped_classes(
        vec![mapping.clone()],
        mapped(0, &["ArrayObject", "stdClass"]),
    )?;
    chain.load_class_metadata(&mut metadata)?;

    assert_eq!(mapping.calls.load(Ordering::SeqCst), 1);
    Ok(())
}

#[test]
fn testMappedClassesForAnUnknownLoader() {
    let result = LoaderChain::with_mapped_classes(
        vec![StubLoader::new(false, None)],
        mapped(1, &["stdClass"]),
    );

    assert!(matches!(
        result,
        Err(ref error) if error.class == Class::Mapping
            && error.message == "Mapped classes are declared for loader \"1\", which is not part of the chain."
    ));
}
