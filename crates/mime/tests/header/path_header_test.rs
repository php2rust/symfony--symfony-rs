//! PathHeaderTest.php at symfony/mime v8.2.2.
//!
//! Upstream: symfony/mime Tests/Header/PathHeaderTest.php

use php2rs_rustfony_mime::Address;
use php2rs_rustfony_mime::header::{HeaderBody, PathHeader};

use super::to_string;

fn address(address: &str) -> Address {
    Address::new(address, "").unwrap()
}

fn header(address: Address) -> PathHeader {
    PathHeader::new("Return-Path", address).unwrap()
}

#[test]
fn testSingleAddressCanBeSetAndFetched() {
    let a = address("chris@swiftmailer.org");
    assert_eq!(&a, header(a.clone()).get_address());
}

#[test]
fn testAddressMustComplyWithRfc2822() {
    assert!(Address::new("chr is@swiftmailer.org", "").is_err());
}

#[test]
fn testValueIsAngleAddrWithValidAddress() {
    let header = header(address("chris@swiftmailer.org"));
    assert_eq!(
        "<chris@swiftmailer.org>",
        to_string(header.get_body_as_string())
    );
}

#[test]
fn testAddressIsIdnEncoded() {
    let header = header(address("chris@swïftmailer.org"));
    assert_eq!(
        "<chris@xn--swftmailer-78a.org>",
        to_string(header.get_body_as_string())
    );
}

#[test]
fn testAddressMustBeEncodableWithUtf8CharsInLocalPart() {
    let header = header(address("chrïs@swiftmailer.org"));
    assert_eq!(
        "<chrïs@swiftmailer.org>",
        to_string(header.get_body_as_string())
    );
}

#[test]
fn testSetBody() {
    let mut header = header(address("foo@example.com"));
    let a = address("foo@bar.tld");
    header.set_body(HeaderBody::Address(a.clone())).unwrap();
    assert_eq!(&a, header.get_address());
}

#[test]
fn testGetBody() {
    let a = address("foo@bar.tld");
    assert_eq!(HeaderBody::Address(a.clone()), header(a).get_body());
}

#[test]
fn testToString() {
    let header = header(address("chris@swiftmailer.org"));
    assert_eq!(
        "Return-Path: <chris@swiftmailer.org>",
        to_string(header.to_string())
    );
}
