//! Port of GroupSequenceTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/GroupSequenceTest.php

use php2rs_rustfony_validator::constraints::group_sequence::{GroupSequence, Step};
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::mapping::serialization::unserialize_group_sequence;

#[test]
fn testCreate() {
    let sequence = GroupSequence::new(["Group 1", "Group 2"]);

    assert_eq!(
        sequence.groups,
        [
            Step::Group("Group 1".to_owned()),
            Step::Group("Group 2".to_owned())
        ]
    );
    assert!(!sequence.cascade_current_group);
}

#[test]
fn testUnserializeSequenceSerializedBeforeCascadeCurrentGroupExisted() -> Result<(), Error> {
    // a validator.mapping.cache entry written before the flag existed
    // carries no "cascadeCurrentGroup"
    let serialized = format!(
        "O:{}:\"{}\":1:{{s:6:\"groups\";a:1:{{i:0;s:7:\"Group 1\";}}}}",
        GroupSequence::CLASS.len(),
        GroupSequence::CLASS
    );

    let sequence = unserialize_group_sequence(serialized.as_bytes())?;

    assert_eq!(sequence.groups, [Step::Group("Group 1".to_owned())]);
    assert!(!sequence.cascade_current_group);
    Ok(())
}
