//! Upstream: symfony/phpunit-bridge Tests/DeprecationErrorHandler/DeprecationGroupTest.php

use php2rs_rustfony_phpunit_bridge::deprecation_error_handler::deprecation_group::DeprecationGroup;

#[test]
fn testItGroupsByMessage() {
    let mut group = DeprecationGroup::new();
    group.add_notice_from_object(
        "Calling sfContext::getInstance() is deprecated",
        "MonsterController",
        "get5klocMethod",
    );
    group.add_notice_from_procedural_code("Calling sfContext::getInstance() is deprecated");
    assert_eq!(1, group.notices().len());
    assert_eq!(2, group.count());
}

#[test]
fn testItAllowsAddingANoticeWithoutClutteringTheMemory() {
    // this is useful for notices in the legacy group
    let mut group = DeprecationGroup::new();
    group.add_notice();
    assert_eq!(1, group.count());
}
