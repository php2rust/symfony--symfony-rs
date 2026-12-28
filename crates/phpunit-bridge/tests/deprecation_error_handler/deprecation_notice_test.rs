//! Upstream: symfony/phpunit-bridge Tests/DeprecationErrorHandler/DeprecationNoticeTest.php

use std::collections::HashMap;

use php2rs_rustfony_phpunit_bridge::deprecation_error_handler::deprecation_notice::DeprecationNotice;

#[test]
fn testItGroupsByCaller() {
    let mut notice = DeprecationNotice::new();
    notice.add_object_occurrence("MyAction", "__invoke");
    notice.add_object_occurrence("MyAction", "__invoke");
    notice.add_object_occurrence("MyOtherAction", "__invoke");

    let counts_by_caller: HashMap<&str, usize> = notice
        .get_counts_by_caller()
        .iter()
        .map(|(caller, count)| (caller.as_str(), *count))
        .collect();

    assert_eq!(2, counts_by_caller.len());
    assert!(counts_by_caller.contains_key("MyAction::__invoke"));
    assert!(counts_by_caller.contains_key("MyOtherAction::__invoke"));
    assert_eq!(2, counts_by_caller["MyAction::__invoke"]);
    assert_eq!(1, counts_by_caller["MyOtherAction::__invoke"]);
}

#[test]
fn testItCountsBothTypesOfOccurrences() {
    let mut notice = DeprecationNotice::new();
    notice.add_object_occurrence("MyAction", "__invoke");
    assert_eq!(1, notice.count());

    notice.add_procedural_occurrence();
    assert_eq!(2, notice.count());
}
