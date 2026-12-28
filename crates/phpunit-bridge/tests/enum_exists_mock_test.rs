//! Upstream: symfony/phpunit-bridge Tests/EnumExistsMockTest.php
//!
//! The fixture enum `ExistingEnumReal` is declared in
//! `symfony-php-classes` once (never undeclared, so no lock); the mocked
//! answers are thread-local and each test runs on its own thread, so
//! `tearDownAfterClass()` has nothing to undo.

use std::sync::Once;

use php2rs_rustfony_phpunit_bridge::class_exists_mock::{
    class_exists, enum_exists, with_mocked_enums,
};

const EXISTING_ENUM: &str = "Symfony\\Bridge\\PhpUnit\\Tests\\Fixtures\\ExistingEnum";
const EXISTING_ENUM_REAL: &str = "Symfony\\Bridge\\PhpUnit\\Tests\\Fixtures\\ExistingEnumReal";

fn set_up_before_class() {
    static DECLARED: Once = Once::new();
    DECLARED.call_once(|| {
        // Require the fixture file to allow PHP to be fully aware of the enum existence
        symfony_php_classes::declare_enum(EXISTING_ENUM_REAL, &[]);
    });
}

fn set_up() {
    set_up_before_class();

    with_mocked_enums([(EXISTING_ENUM, false), ("NonExistingEnum", true)]);
}

fn rooted(name: &str) -> String {
    format!("\\{name}")
}

#[test]
fn testClassExists() {
    set_up();
    assert!(!class_exists(EXISTING_ENUM, true));
    assert!(!class_exists(EXISTING_ENUM, false));
    assert!(!class_exists(&rooted(EXISTING_ENUM), true));
    assert!(!class_exists(&rooted(EXISTING_ENUM), false));
    assert!(class_exists("NonExistingEnum", true));
    assert!(class_exists("NonExistingEnum", false));
    assert!(class_exists("\\NonExistingEnum", true));
    assert!(class_exists("\\NonExistingEnum", false));
    assert!(class_exists(EXISTING_ENUM_REAL, true));
    assert!(class_exists(EXISTING_ENUM_REAL, false));
    assert!(class_exists(&rooted(EXISTING_ENUM_REAL), true));
    assert!(class_exists(&rooted(EXISTING_ENUM_REAL), false));
    assert!(!class_exists("\\NonExistingEnumReal", true));
    assert!(!class_exists("\\NonExistingEnumReal", false));
}

#[test]
fn testEnumExists() {
    set_up();
    assert!(!enum_exists(EXISTING_ENUM, true));
    assert!(!enum_exists(EXISTING_ENUM, false));
    assert!(!enum_exists(&rooted(EXISTING_ENUM), true));
    assert!(!enum_exists(&rooted(EXISTING_ENUM), false));
    assert!(enum_exists("NonExistingEnum", true));
    assert!(enum_exists("NonExistingEnum", false));
    assert!(enum_exists("\\NonExistingEnum", true));
    assert!(enum_exists("\\NonExistingEnum", false));
    assert!(enum_exists(EXISTING_ENUM_REAL, true));
    assert!(enum_exists(EXISTING_ENUM_REAL, false));
    assert!(enum_exists(&rooted(EXISTING_ENUM_REAL), true));
    assert!(enum_exists(&rooted(EXISTING_ENUM_REAL), false));
    assert!(!enum_exists("NonExistingClassReal", true));
    assert!(!enum_exists("NonExistingClassReal", false));
    assert!(!enum_exists("\\NonExistingEnumReal", true));
    assert!(!enum_exists("\\NonExistingEnumReal", false));
}
