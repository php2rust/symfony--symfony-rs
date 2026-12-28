//! Port of GroupSequenceProviderTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/GroupSequenceProviderTest.php

use php2rs_rustfony_validator::constraints::group_sequence_provider::GroupSequenceProvider;

const DUMMY_GROUP_PROVIDER: &str =
    "Symfony\\Component\\Validator\\Tests\\Dummy\\DummyGroupProvider";

#[test]
fn testCreateAttributeStyle() {
    let sequence = GroupSequenceProvider::new(Some(DUMMY_GROUP_PROVIDER.to_owned()));

    assert_eq!(sequence.provider.as_deref(), Some(DUMMY_GROUP_PROVIDER));
}
