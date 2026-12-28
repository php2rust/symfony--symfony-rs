//! GroupTest.php at symfony/mime v8.2.2.
//!
//! Upstream: symfony/mime Tests/GroupTest.php

use php2rs_rustfony_mime::address::AddressArg;
use php2rs_rustfony_mime::{Address, Group};
use rstest::rstest;

fn address(address: &str) -> Address {
    Address::new(address, "").unwrap()
}

#[test]
fn testConstructor() {
    let g = Group::new(
        "Friends",
        [
            AddressArg::from(address("fabien@symfony.com")),
            AddressArg::from("helene@symfony.com"),
        ],
    )
    .unwrap();
    assert_eq!(b"Friends", g.get_name());
    assert_eq!(
        [address("fabien@symfony.com"), address("helene@symfony.com")],
        g.get_addresses()
    );
}

#[test]
fn testConstructorWithNoAddress() {
    let g = Group::empty("undisclosed-recipients").unwrap();
    assert_eq!(b"undisclosed-recipients", g.get_name());
    assert_eq!(&[] as &[Address], g.get_addresses());
}

#[test]
fn testConstructorWithDisplayNameString() {
    let g = Group::new("Friends", ["Fabien <fabien@symfony.com>"]).unwrap();
    assert_eq!(b"Fabien", g.get_addresses()[0].get_name());
}

#[test]
fn testConstructorWithInvalidAddress() {
    let error = Group::new("Friends", ["fab   pot@symfony.com"]).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\RfcComplianceException"));
}

#[rstest]
#[case::empty("")]
#[case::spaces("   ")]
#[case::control_characters_only("\r\n\0")]
fn testConstructorWithEmptyName(#[case] name: &str) {
    let error = Group::empty(name).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\InvalidArgumentException"));
    assert_eq!("A group must have a display name.", error.message());
}

#[test]
fn testConstructorStripsControlCharactersFromName() {
    let g = Group::empty("a\0b").unwrap();
    assert_eq!(b"ab", g.get_name());
}
