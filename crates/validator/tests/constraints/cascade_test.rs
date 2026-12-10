//! Port of CascadeTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CascadeTest.php

use symfony_validator::constraints::cascade::Cascade;
use symfony_validator::mapping::class_metadata::ClassMetadata;
use symfony_validator::mapping::loader::{AttributeLoader, LoaderInterface};
use symfony_validator::mapping::{CascadingStrategy, MetadataInterface};

use crate::common::{CONSTRAINTS_TESTS, TestResult};

#[test]
fn testCascadeAttribute() -> TestResult {
    crate::class_def::declare_fixtures();
    let mut metadata = ClassMetadata::new(&format!("{CONSTRAINTS_TESTS}CascadeDummy"));
    let loader = AttributeLoader::default();
    assert_eq!(metadata.get_cascading_strategy(), CascadingStrategy::None);
    assert!(loader.load_class_metadata(&mut metadata)?);
    assert_eq!(
        metadata.get_cascading_strategy(),
        CascadingStrategy::Cascade
    );
    Ok(())
}

/// `['foo' => 0, 'bar' => 1]`: the names, in order.
#[test]
fn testExcludeProperties() {
    let constraint = Cascade::new(vec!["foo".to_owned(), "bar".to_owned()]);
    assert_eq!(constraint.exclude, ["foo", "bar"]);
}
