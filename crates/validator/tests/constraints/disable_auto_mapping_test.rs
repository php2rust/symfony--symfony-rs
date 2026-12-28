//! Port of DisableAutoMappingTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/DisableAutoMappingTest.php

use php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata;
use php2rs_rustfony_validator::mapping::generic_metadata::AutoMappingStrategy;
use php2rs_rustfony_validator::mapping::loader::{AttributeLoader, LoaderInterface};

use crate::common::{CONSTRAINTS_TESTS, TestResult};

#[test]
fn testDisableAutoMappingAttribute() -> TestResult {
    crate::class_def::declare_fixtures();
    let mut metadata = ClassMetadata::new(&format!("{CONSTRAINTS_TESTS}DisableAutoMappingDummy"));
    let loader = AttributeLoader::default();
    assert_eq!(
        metadata.get_auto_mapping_strategy(),
        AutoMappingStrategy::None
    );
    assert!(loader.load_class_metadata(&mut metadata)?);
    assert_eq!(
        metadata.get_auto_mapping_strategy(),
        AutoMappingStrategy::Disabled
    );
    Ok(())
}
