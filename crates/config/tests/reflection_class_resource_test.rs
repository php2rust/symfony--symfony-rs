//! ReflectionClassResourceTest.php at symfony/config v8.2.3. Names and
//! assertions are PHPUnit's. A `\ReflectionClass` is a `ReflectedClass`
//! (its name and files, and the signature hash the converter computes),
//! and whether the class still exists is a `ClassIndex` (PLAN.md
//! decision 17). `unserialize(serialize(...))` is `from_serialized()` of
//! `__serialize()`.
//!
//! The tests that change a class's code or static state at run time and
//! check the hash (testHashedSignature, testEventSubscriber,
//! testServiceSubscriber, testIgnoresObjectsInSignature) or read the
//! signature `generateSignature()` builds (testEnum, testBackedEnum) are
//! n/a: the converter computes the signature from the PHP source.
//!
//! Upstream: symfony/config Tests/Resource/ReflectionClassResourceTest.php

use std::sync::Arc;

use common::cache::this_file;
use common::fs::{TempDir, time, touch, unlink};
use php2rs_rustfony_config::resource::class_index::{ClassIndex, ClassState, with_class_index};
use php2rs_rustfony_config::resource::{
    ReflectedClass, ReflectionClassResource, ResourceInterface, SelfCheckingResourceInterface,
};

use crate::common;

/// The classes the tests reflect, all declared.
struct Declared;

impl ClassIndex for Declared {
    fn class_state(&self, _class: &str) -> ClassState {
        ClassState::Exists
    }
}

fn reflected(name: &str, files: Vec<Vec<u8>>) -> ReflectedClass {
    ReflectedClass {
        name: name.to_owned(),
        files,
        hash: String::new(),
    }
}

#[test]
fn testToString() {
    let res = ReflectionClassResource::new(&reflected("ErrorException", Vec::new()), &[]);

    assert_eq!(b"reflection.ErrorException".to_vec(), res.to_string());
}

#[test]
fn testSerializeUnserialize() {
    with_class_index(Arc::new(Declared), || {
        let res = ReflectionClassResource::new(
            &reflected(
                "Symfony\\Component\\Config\\Tests\\Resource\\DummyInterface",
                vec![this_file("reflection_class_resource_test.rs")],
            ),
            &[],
        );
        let ser = ReflectionClassResource::from_serialized(&res.serialize().unwrap()).unwrap();

        assert!(res.is_fresh(0).unwrap());
        assert!(ser.is_fresh(0).unwrap());

        assert_eq!(res.to_string(), ser.to_string());
    });
}

#[test]
fn testIsFresh() {
    with_class_index(Arc::new(Declared), || {
        let file = this_file("reflection_class_resource_test.rs");
        let res = ReflectionClassResource::new(
            &reflected(
                "Symfony\\Component\\Config\\Tests\\Resource\\ReflectionClassResourceTest",
                vec![file.clone()],
            ),
            &[],
        );
        let mtime = symfony_finder::fs::stat(&file).unwrap().mtime;

        assert!(
            res.is_fresh(mtime).unwrap(),
            "->isFresh() returns true if the resource has not changed in same second"
        );
        assert!(
            res.is_fresh(mtime + 10).unwrap(),
            "->isFresh() returns true if the resource has not changed"
        );
        assert!(
            res.is_fresh(mtime - 86400).unwrap(),
            "->isFresh() returns true if the resource has not changed"
        );
    });
}

#[test]
fn testIsFreshForDeletedResources() {
    with_class_index(Arc::new(Declared), || {
        let now = time();
        let dir = TempDir::new();
        let tmp = dir.join("/tmp.php");
        std::fs::write(
            common::fs::os(&tmp),
            "<?php class ReflectionClassResourceTestClass {}",
        )
        .unwrap();

        let res = ReflectionClassResource::new(
            &reflected("ReflectionClassResourceTestClass", vec![tmp.clone()]),
            &[],
        );
        assert!(res.is_fresh(now).unwrap());

        unlink(&tmp);
        assert!(
            !res.is_fresh(now).unwrap(),
            "->isFresh() returns false if the resource does not exist"
        );
    });
}

#[test]
fn testIsFreshComparesSignaturesOfFilesModifiedInSameSecond() {
    /// The signature of the class changed after the resource was created.
    struct Changed;

    impl ClassIndex for Changed {
        fn class_state(&self, _class: &str) -> ClassState {
            ClassState::Exists
        }

        fn signature_hash(&self, _class: &str) -> Option<String> {
            Some("changed".to_owned())
        }
    }

    with_class_index(Arc::new(Changed), || {
        let dir = TempDir::new();
        let tmp = dir.join("/tmp_same_second.php");
        let mtime = time() - 10;
        touch(&tmp, Some(mtime));

        let res = ReflectionClassResource::new(
            &ReflectedClass {
                name: "ReflectionClassResourceSameSecondTestClass".to_owned(),
                files: vec![tmp],
                hash: "outdated".to_owned(),
            },
            &[],
        );
        let res = ReflectionClassResource::from_serialized(&res.serialize().unwrap()).unwrap();

        assert!(
            res.is_fresh(mtime + 1).unwrap(),
            "->isFresh() returns true if the file has not changed since the previous second"
        );
        assert!(
            !res.is_fresh(mtime).unwrap(),
            "->isFresh() returns false if the signature changed in the same second"
        );
    });
}
