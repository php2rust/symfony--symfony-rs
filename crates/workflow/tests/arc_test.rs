//! Port of Tests/ArcTest.php.
//!
//! Upstream: symfony/workflow Tests/ArcTest.php

use php2rs_rustfony_workflow::Arc;

#[test]
fn testConstructorWithInvalidPlaceName() {
    let error = Arc::new("", 1).unwrap_err();
    assert!(error.is_a("InvalidArgumentException"));
    assert_eq!(error.message(), "The place name cannot be empty.");
}

#[test]
fn testConstructorWithInvalidWeight() {
    let error = Arc::new("not empty", 0).unwrap_err();
    assert!(error.is_a("InvalidArgumentException"));
    assert_eq!(
        error.message(),
        "The weight must be greater than 0, 0 given."
    );
}

#[test]
fn testConstructorWithZeroPlaceName() {
    let arc = Arc::new("0", 1).unwrap();
    assert_eq!(arc.place, "0");
}
