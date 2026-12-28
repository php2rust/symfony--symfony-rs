//! Port of TraverseTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/TraverseTest.php

use php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata;
use php2rs_rustfony_validator::mapping::loader::{AttributeLoader, LoaderInterface};
use php2rs_rustfony_validator::mapping::{MetadataInterface, TraversalStrategy};

use crate::common::{CONSTRAINTS_TESTS, TestResult};

fn load(class: &str) -> Result<ClassMetadata, Box<dyn std::error::Error>> {
    crate::class_def::declare_fixtures();
    let mut metadata = ClassMetadata::new(&format!("{CONSTRAINTS_TESTS}{class}"));
    assert!(AttributeLoader::default().load_class_metadata(&mut metadata)?);
    Ok(metadata)
}

#[test]
fn testPositiveAttributes() -> TestResult {
    let metadata = load("TraverseDummy")?;
    assert_eq!(
        metadata.get_traversal_strategy(),
        TraversalStrategy::TRAVERSE
    );
    Ok(())
}

#[test]
fn testNegativeAttribute() -> TestResult {
    let metadata = load("DoNotTraverseMe")?;
    assert_eq!(metadata.get_traversal_strategy(), TraversalStrategy::NONE);
    Ok(())
}
