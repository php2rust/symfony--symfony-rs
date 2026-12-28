//! Upstream: symfony/phpunit-bridge Tests/ClassExistsMockTest.php
//!
//! The classes the PHP test file declares are declared in
//! `symfony-php-classes` once (they are never undeclared, so the tests
//! need no lock); the mocked answers are thread-local and each test runs
//! on its own thread. `ClassExistsMock::register(__CLASS__)` has no Rust
//! counterpart: the tests call the module's functions.

use std::sync::Once;

use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_rustfony_phpunit_bridge::class_exists_mock::{
    class_exists, enum_exists, interface_exists, trait_exists, with_mocked_classes,
    with_mocked_enums,
};
use symfony_php_classes::UserClass;

const EXISTING_CLASS: &str = "Symfony\\Bridge\\PhpUnit\\Tests\\ExistingClass";
const EXISTING_CLASS_REAL: &str = "Symfony\\Bridge\\PhpUnit\\Tests\\ExistingClassReal";
const EXISTING_INTERFACE: &str = "Symfony\\Bridge\\PhpUnit\\Tests\\ExistingInterface";
const EXISTING_INTERFACE_REAL: &str = "Symfony\\Bridge\\PhpUnit\\Tests\\ExistingInterfaceReal";
const EXISTING_TRAIT: &str = "Symfony\\Bridge\\PhpUnit\\Tests\\ExistingTrait";
const EXISTING_TRAIT_REAL: &str = "Symfony\\Bridge\\PhpUnit\\Tests\\ExistingTraitReal";

/// `class ExistingClass {}` ... `trait ExistingTraitReal {}` of the PHP
/// test file.
fn declare_fixtures() {
    static DECLARED: Once = Once::new();
    DECLARED.call_once(|| {
        for class in [EXISTING_CLASS, EXISTING_CLASS_REAL] {
            symfony_php_classes::declare(UserClass::new(ClassInfo::new(class)));
        }
        for interface in [
            EXISTING_INTERFACE,
            EXISTING_INTERFACE_REAL,
            EXISTING_TRAIT,
            EXISTING_TRAIT_REAL,
        ] {
            symfony_php_classes::declare(UserClass::new(ClassInfo::new(interface)).interface());
        }
    });
}

fn set_up() {
    declare_fixtures();

    with_mocked_classes([
        (EXISTING_CLASS, false),
        ("NonExistingClass", true),
        (EXISTING_INTERFACE, false),
        ("NonExistingInterface", true),
        (EXISTING_TRAIT, false),
        ("NonExistingTrait", true),
    ]);

    with_mocked_enums([("NonExistingEnum", true)]);
}

fn rooted(name: &str) -> String {
    format!("\\{name}")
}

#[test]
fn testClassExists() {
    set_up();
    assert!(!class_exists(EXISTING_CLASS, true));
    assert!(!class_exists(EXISTING_CLASS, false));
    assert!(!class_exists(&rooted(EXISTING_CLASS), true));
    assert!(!class_exists(&rooted(EXISTING_CLASS), false));
    assert!(class_exists("NonExistingClass", true));
    assert!(class_exists("NonExistingClass", false));
    assert!(class_exists("\\NonExistingClass", true));
    assert!(class_exists("\\NonExistingClass", false));
    assert!(class_exists(EXISTING_CLASS_REAL, true));
    assert!(class_exists(EXISTING_CLASS_REAL, false));
    assert!(class_exists(&rooted(EXISTING_CLASS_REAL), true));
    assert!(class_exists(&rooted(EXISTING_CLASS_REAL), false));
    assert!(!class_exists("NonExistingClassReal", true));
    assert!(!class_exists("NonExistingClassReal", false));
    assert!(!class_exists("\\NonExistingClassReal", true));
    assert!(!class_exists("\\NonExistingClassReal", false));
}

#[test]
fn testEnumExistsOnClasses() {
    set_up();
    assert!(!enum_exists(EXISTING_CLASS, true));
    assert!(!enum_exists(EXISTING_CLASS, false));
    assert!(!enum_exists(&rooted(EXISTING_CLASS), true));
    assert!(!enum_exists(&rooted(EXISTING_CLASS), false));
    assert!(!enum_exists("NonExistingClass", true));
    assert!(!enum_exists("NonExistingClass", false));
    assert!(!enum_exists("\\NonExistingClass", true));
    assert!(!enum_exists("\\NonExistingClass", false));
    assert!(!enum_exists(EXISTING_CLASS_REAL, true));
    assert!(!enum_exists(EXISTING_CLASS_REAL, false));
    assert!(!enum_exists(&rooted(EXISTING_CLASS_REAL), true));
    assert!(!enum_exists(&rooted(EXISTING_CLASS_REAL), false));
    assert!(!enum_exists("NonExistingClassReal", true));
    assert!(!enum_exists("NonExistingClassReal", false));
    assert!(!enum_exists("\\NonExistingClassReal", true));
    assert!(!enum_exists("\\NonExistingClassReal", false));
}

#[test]
fn testInterfaceExists() {
    set_up();
    assert!(!interface_exists(EXISTING_INTERFACE, true));
    assert!(!interface_exists(EXISTING_INTERFACE, false));
    assert!(!interface_exists(&rooted(EXISTING_INTERFACE), true));
    assert!(!interface_exists(&rooted(EXISTING_INTERFACE), false));
    assert!(interface_exists("NonExistingInterface", true));
    assert!(interface_exists("NonExistingInterface", false));
    assert!(interface_exists("\\NonExistingInterface", true));
    assert!(interface_exists("\\NonExistingInterface", false));
    assert!(interface_exists(EXISTING_INTERFACE_REAL, true));
    assert!(interface_exists(EXISTING_INTERFACE_REAL, false));
    assert!(interface_exists(&rooted(EXISTING_INTERFACE_REAL), true));
    assert!(interface_exists(&rooted(EXISTING_INTERFACE_REAL), false));
    assert!(!interface_exists("NonExistingClassReal", true));
    assert!(!interface_exists("NonExistingClassReal", false));
    assert!(!interface_exists("\\NonExistingInterfaceReal", true));
    assert!(!interface_exists("\\NonExistingInterfaceReal", false));
}

#[test]
fn testTraitExists() {
    set_up();
    assert!(!trait_exists(EXISTING_TRAIT, true));
    assert!(!trait_exists(EXISTING_TRAIT, false));
    assert!(!trait_exists(&rooted(EXISTING_TRAIT), true));
    assert!(!trait_exists(&rooted(EXISTING_TRAIT), false));
    assert!(trait_exists("NonExistingTrait", true));
    assert!(trait_exists("NonExistingTrait", false));
    assert!(trait_exists("\\NonExistingTrait", true));
    assert!(trait_exists("\\NonExistingTrait", false));
    assert!(trait_exists(EXISTING_TRAIT_REAL, true));
    assert!(trait_exists(EXISTING_TRAIT_REAL, false));
    assert!(trait_exists(&rooted(EXISTING_TRAIT_REAL), true));
    assert!(trait_exists(&rooted(EXISTING_TRAIT_REAL), false));
    assert!(!trait_exists("NonExistingClassReal", true));
    assert!(!trait_exists("NonExistingClassReal", false));
    assert!(!trait_exists("\\NonExistingTraitReal", true));
    assert!(!trait_exists("\\NonExistingTraitReal", false));
}

#[test]
fn testEnumExists() {
    set_up();
    assert!(enum_exists("NonExistingEnum", true));
    assert!(enum_exists("NonExistingEnum", false));
    assert!(enum_exists("\\NonExistingEnum", true));
    assert!(enum_exists("\\NonExistingEnum", false));
    assert!(!enum_exists("NonExistingClassReal", true));
    assert!(!enum_exists("NonExistingClassReal", false));
    assert!(!enum_exists("\\NonExistingEnumReal", true));
    assert!(!enum_exists("\\NonExistingEnumReal", false));
}

#[test]
fn testClassExistsOnEnums() {
    set_up();
    assert!(class_exists("NonExistingEnum", true));
    assert!(class_exists("NonExistingEnum", false));
    assert!(class_exists("\\NonExistingEnum", true));
    assert!(class_exists("\\NonExistingEnum", false));
    assert!(!class_exists("\\NonExistingEnumReal", true));
    assert!(!class_exists("\\NonExistingEnumReal", false));
}
