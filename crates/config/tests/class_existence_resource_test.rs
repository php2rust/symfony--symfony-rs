//! ClassExistenceResourceTest.php at symfony/config v8.2.3. Names and
//! assertions are PHPUnit's. What loading each class gives is a
//! `ClassIndex` (PLAN.md decision 17), as the converter records it from
//! PHP: the fixture classes `BadParent` (its parent is missing),
//! `BadFileName` (its file throws a `RuntimeException`), `ParseError` (a
//! `ParseError`) and `ConditionalClass` (declared when `MissingClass` is
//! not found, inside a `class_exists()` call), as PHP 8.4.27 answers.
//!
//! testIsFreshWhenClassDoesNotExist `eval()`s the class, and testExistsKo
//! registers an autoloader at run time: both are n/a.
//!
//! Upstream: symfony/config Tests/Resource/ClassExistenceResourceTest.php

use std::sync::Arc;

use common::fs::time;
use php2rs_rustfony_config::resource::class_index::{ClassIndex, ClassState, with_class_index};
use php2rs_rustfony_config::resource::{
    ClassExistenceResource, ResourceInterface, SelfCheckingResourceInterface,
};

use crate::common;

const FIXTURES: &str = "Symfony\\Component\\Config\\Tests\\Fixtures\\";

/// The fixture classes, as the converter finds them.
struct Fixtures;

impl ClassIndex for Fixtures {
    fn class_state(&self, class: &str) -> ClassState {
        let fails = |class: &str, exception: bool, message: String| ClassState::Fails {
            class: class.to_owned(),
            exception,
            message,
        };
        match class.strip_prefix(FIXTURES) {
            _ if class
                == "Symfony\\Component\\Config\\Tests\\Resource\\ClassExistenceResourceTest" =>
            {
                ClassState::Exists
            }
            Some("BadParent") => fails(
                "ReflectionException",
                true,
                format!(
                    "Class \"{FIXTURES}MissingParent\" not found while loading \"{FIXTURES}BadParent\"."
                ),
            ),
            Some("BadFileName") => fails(
                "RuntimeException",
                true,
                "Mismatch between file name and class name.".to_owned(),
            ),
            Some("ParseError") => fails("ParseError", false, "Unclosed '{' on line 6".to_owned()),
            Some("Resource\\ConditionalClass") => ClassState::Exists,
            _ => ClassState::Missing,
        }
    }
}

fn with_fixtures<R>(f: impl FnOnce() -> R) -> R {
    with_class_index(Arc::new(Fixtures), f)
}

#[test]
fn testToString() {
    let res = ClassExistenceResource::new("BarClass", None);
    assert_eq!(b"BarClass".to_vec(), res.to_string());
}

#[test]
fn testGetResource() {
    let res = ClassExistenceResource::new("BarClass", None);
    assert_eq!("BarClass", res.get_resource());
}

#[test]
fn testIsFreshWhenClassExists() {
    with_fixtures(|| {
        let res = ClassExistenceResource::new(
            "Symfony\\Component\\Config\\Tests\\Resource\\ClassExistenceResourceTest",
            None,
        );
        assert!(res.is_fresh(time()).unwrap());
    });
}

#[test]
fn testBadParentWithTimestamp() {
    with_fixtures(|| {
        let res = ClassExistenceResource::new(&format!("{FIXTURES}BadParent"), Some(false));
        assert!(res.is_fresh(time()).unwrap());
    });
}

#[test]
fn testBadParentWithNoTimestamp() {
    with_fixtures(|| {
        let res = ClassExistenceResource::new(&format!("{FIXTURES}BadParent"), Some(false));
        let e = res.is_fresh(0).unwrap_err();
        assert_eq!("ReflectionException", e.class().name());
        assert_eq!(
            format!(
                "Class \"{FIXTURES}MissingParent\" not found while loading \"{FIXTURES}BadParent\"."
            )
            .into_bytes(),
            e.get_message()
        );
    });
}

#[test]
fn testBadFileName() {
    assert_bad_file_name();
}

#[test]
fn testBadFileNameBis() {
    assert_bad_file_name();
}

fn assert_bad_file_name() {
    with_fixtures(|| {
        let res = ClassExistenceResource::new(&format!("{FIXTURES}BadFileName"), Some(false));
        let Err(e) = res.is_fresh(0) else {
            panic!("BadFileName must throw");
        };
        assert_eq!("ReflectionException", e.class().name());
        assert_eq!(
            b"Mismatch between file name and class name.".to_vec(),
            e.get_message()
        );
    });
}

#[test]
fn testConditionalClass() {
    with_fixtures(|| {
        let res = ClassExistenceResource::new(
            &format!("{FIXTURES}Resource\\ConditionalClass"),
            Some(false),
        );
        assert!(!res.is_fresh(0).unwrap());
    });
}

#[test]
fn testParseError() {
    with_fixtures(|| {
        let res = ClassExistenceResource::new(&format!("{FIXTURES}ParseError"), Some(false));
        let e = res.is_fresh(0).unwrap_err();
        assert_eq!("ParseError", e.class().name());
    });
}
