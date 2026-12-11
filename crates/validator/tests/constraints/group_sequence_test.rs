//! Port of GroupSequenceTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/GroupSequenceTest.php

use symfony_validator::constraints::group_sequence::{GroupSequence, Step};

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
}
