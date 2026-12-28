//! Port of ConstraintViolationListTest.php.
//!
//! Upstream: symfony/validator Tests/ConstraintViolationListTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_validator::constraint_violation::{ConstraintViolation, Message};
use php2rs_rustfony_validator::constraint_violation_list::{ConstraintViolationList, ViolationRef};

/// `getViolation()`.
fn violation(
    message: &str,
    root: Value,
    property_path: Option<&str>,
    code: Option<&str>,
) -> ViolationRef {
    Arc::new(
        ConstraintViolation::new(
            message,
            Some(PhpString::from(message)),
            PhpArray::new(),
            root,
            property_path.map(str::to_owned),
            Value::Null,
        )
        .with_code(code.map(str::to_owned)),
    )
}

fn error(message: &str) -> ViolationRef {
    violation(message, Value::Null, None, None)
}

#[test]
fn testInit() {
    assert_eq!(ConstraintViolationList::new().count(), 0);
}

#[test]
fn testInitWithViolations() {
    let violation = error("Error");
    let list = ConstraintViolationList::from_violations([violation.clone()]);
    assert_eq!(list.count(), 1);
    assert!(Arc::ptr_eq(&violation, list.get(0).unwrap()));
}

#[test]
fn testAdd() {
    let violation = error("Error");
    let mut list = ConstraintViolationList::new();
    list.add(violation.clone());
    assert_eq!(list.count(), 1);
    assert!(Arc::ptr_eq(&violation, list.get(0).unwrap()));
}

#[test]
fn testAddAll() {
    let violations = [error("Error 1"), error("Error 2"), error("Error 3")];
    let other = ConstraintViolationList::from_violations(violations.clone());
    let mut list = ConstraintViolationList::new();
    list.add_all(&other);
    assert_eq!(list.count(), 3);
    for (i, violation) in violations.iter().enumerate() {
        assert!(Arc::ptr_eq(
            violation,
            list.get(i64::try_from(i).unwrap()).unwrap()
        ));
    }
}

#[test]
fn testIterator() {
    let violations = [error("Error 1"), error("Error 2"), error("Error 3")];
    let list = ConstraintViolationList::from_violations(violations.clone());
    // indices are reset upon adding -> array_values()
    let iterated: Vec<(i64, &ViolationRef)> = list.entries().collect();
    assert_eq!(iterated.len(), 3);
    for (i, (offset, violation)) in iterated.into_iter().enumerate() {
        assert_eq!(offset, i64::try_from(i).unwrap());
        assert!(Arc::ptr_eq(&violations[i], violation));
    }
}

#[test]
fn testArrayAccess() {
    let violation = error("Error");
    let mut list = ConstraintViolationList::new();
    list.add(violation.clone());
    assert!(Arc::ptr_eq(&violation, list.get(0).unwrap()));
    assert!(list.has(0));
    list.remove(0);
    assert!(!list.has(0));
    list.set(10, violation.clone());
    assert!(Arc::ptr_eq(&violation, list.get(10).unwrap()));
    assert!(list.has(10));
}

#[test]
fn testToString() {
    let list = ConstraintViolationList::from_violations([
        violation("Error 1", Value::from("Root"), None, None),
        violation("Error 2", Value::from("Root"), Some("foo.bar"), None),
        violation("Error 3", Value::from("Root"), Some("[baz]"), None),
        violation("Error 4", Value::from(""), Some("foo.bar"), None),
        violation("Error 5", Value::from(""), Some("[baz]"), None),
    ]);
    let expected = "Root:\n    Error 1\nRoot.foo.bar:\n    Error 2\nRoot[baz]:\n    Error 3\nfoo.bar:\n    Error 4\n[baz]:\n    Error 5\n";
    assert_eq!(list.to_php_string(), PhpString::from(expected));
}

#[test]
fn testFindByCodes() {
    let list = ConstraintViolationList::from_violations([
        violation("Error", Value::Null, None, Some("code1")),
        violation("Error", Value::Null, None, Some("code1")),
        violation("Error", Value::Null, None, Some("code2")),
    ]);
    let rows: [(&[&str], usize); 3] = [(&["code1"], 2), (&["code1", "code2"], 3), (&["code3"], 0)];
    for (codes, count) in rows {
        assert_eq!(list.find_by_codes(codes).count(), count, "{codes:?}");
    }
}

#[test]
fn testCreateFromMessage() {
    let list = ConstraintViolationList::create_from_message("my message");
    assert_eq!(list.count(), 1);
    assert_eq!(
        list.get(0).unwrap().get_message(),
        &Message::from("my message")
    );
}
