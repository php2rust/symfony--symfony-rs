//! Port of ButtonBuilderTest.php.
//!
//! Upstream: symfony/form Tests/ButtonBuilderTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_form::ButtonBuilder;
use php2rs_rustfony_form::exception::Error;

/// `getValidNames()`. PHP casts the int name `0` to the string `"0"`.
const VALID_NAMES: [&str; 5] = ["reset", "submit", "foo", "0", "0"];

#[test]
fn testValidNames() -> Result<(), Error> {
    for name in VALID_NAMES {
        ButtonBuilder::new(Some(name), PhpArray::new())?;
    }
    Ok(())
}

#[test]
fn testNameContainingIllegalCharacters() {
    match ButtonBuilder::new(Some("button[]"), PhpArray::new()) {
        Err(error) => {
            assert!(error.is_a("Symfony\\Component\\Form\\Exception\\InvalidArgumentException"));
            assert_eq!(
                "The name \"button[]\" contains illegal characters. Names should start with a letter, digit or underscore and only contain letters, digits, numbers, underscores (\"_\"), hyphens (\"-\") and colons (\":\").",
                error.message
            );
        }
        Ok(builder) => panic!("expected an InvalidArgumentException, got {builder:?}"),
    }
}

/// `getInvalidNames()`.
const INVALID_NAMES: [Option<&str>; 2] = [Some(""), None];

#[test]
fn testInvalidNames() {
    for name in INVALID_NAMES {
        match ButtonBuilder::new(name, PhpArray::new()) {
            Err(error) => {
                assert!(
                    error.is_a("Symfony\\Component\\Form\\Exception\\InvalidArgumentException")
                );
                assert_eq!("Buttons cannot have empty names.", error.message);
            }
            Ok(builder) => panic!("expected an InvalidArgumentException, got {builder:?}"),
        }
    }
}
