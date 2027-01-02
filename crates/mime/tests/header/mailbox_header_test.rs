//! MailboxHeaderTest.php at symfony/mime v8.2.3.
//!
//! Upstream: symfony/mime Tests/Header/MailboxHeaderTest.php

use std::time::{Duration, Instant};

use php2rs_rustfony_mime::Address;
use php2rs_rustfony_mime::header::{HeaderBody, MailboxHeader};

use super::to_string;

fn address(address: &str, name: impl AsRef<[u8]>) -> Address {
    Address::new(address, name).unwrap()
}

fn header(name: &str, address: Address) -> MailboxHeader {
    MailboxHeader::new(name, address).unwrap()
}

#[test]
fn testConstructor() {
    let a = address("fabien@symfony.com", "");
    let header = header("Sender", a.clone());
    assert_eq!(&a, header.get_address());
    assert_eq!(HeaderBody::Address(a), header.get_body());
}

#[test]
fn testAddress() {
    let mut header = header("Sender", address("fabien@symfony.com", ""));
    let a = address("helene@symfony.com", "");
    header.set_body(HeaderBody::Address(a.clone())).unwrap();
    assert_eq!(&a, header.get_address());
    assert_eq!(HeaderBody::Address(a), header.get_body());
    let a = address("thomas@symfony.com", "");
    header.set_address(a.clone());
    assert_eq!(&a, header.get_address());
    assert_eq!(HeaderBody::Address(a), header.get_body());
}

#[test]
fn testgetBodyAsString() {
    let mut h = header("Sender", address("fabien@symfony.com", ""));
    assert_eq!("fabien@symfony.com", to_string(h.get_body_as_string()));

    h.set_address(address("fabien@sïmfony.com", ""));
    assert_eq!(
        "fabien@xn--smfony-iwa.com",
        to_string(h.get_body_as_string())
    );

    let h = header("Sender", address("fabien@symfony.com", "Fabien Potencier"));
    assert_eq!(
        "Fabien Potencier <fabien@symfony.com>",
        to_string(h.get_body_as_string())
    );

    let h = header(
        "Sender",
        address("fabien@symfony.com", "Fabien Potencier, \"from Symfony\""),
    );
    assert_eq!(
        "\"Fabien Potencier, \\\"from Symfony\\\"\" <fabien@symfony.com>",
        to_string(h.get_body_as_string())
    );

    let h = header(
        "From",
        address("fabien@symfony.com", "Fabien Potencier, \\escaped\\"),
    );
    assert_eq!(
        "\"Fabien Potencier, \\\\escaped\\\\\" <fabien@symfony.com>",
        to_string(h.get_body_as_string())
    );

    let mut h = header(
        "Sender",
        address("fabien@symfony.com", b"Fabien P\x8Ftencier"),
    );
    h.set_charset("iso-8859-1");
    assert_eq!(
        format!(
            "Fabien =?{}?Q?P=8Ftencier?= <fabien@symfony.com>",
            h.get_charset()
        ),
        to_string(h.get_body_as_string())
    );
}

#[test]
fn testUtf8CharsInLocalPart() {
    let h = header("Sender", address("fabïen@symfony.com", ""));
    assert_eq!("fabïen@symfony.com", to_string(h.get_body_as_string()));

    // name with single space
    let h = header("Sender", address("fabïen@symfony.com", "Fabïen Pötencier"));
    assert_eq!(
        "=?utf-8?Q?Fab=C3=AFen_P=C3=B6tencier?= <fabïen@symfony.com>",
        to_string(h.get_body_as_string())
    );

    // name with double spaces
    let h = header("Sender", address("fabïen@symfony.com", "Fabïen  Pötencier"));
    assert_eq!(
        "=?utf-8?Q?Fab=C3=AFen__P=C3=B6tencier?= <fabïen@symfony.com>",
        to_string(h.get_body_as_string())
    );
}

#[test]
fn testSpacesBetweenEncodedWordsAreNotDropped() {
    let h = header(
        "Sender",
        address("fabïen@symfony.com", "Fabïen  Pötencier  Länge"),
    );
    assert_eq!(
        "=?utf-8?Q?Fab=C3=AFen__P=C3=B6tencier__L=C3=A4nge?= <fabïen@symfony.com>",
        to_string(h.get_body_as_string())
    );

    let h = header(
        "Sender",
        address("fabïen@symfony.com", "Fabïen   Pötencier"),
    );
    assert_eq!(
        "=?utf-8?Q?Fab=C3=AFen___P=C3=B6tencier?= <fabïen@symfony.com>",
        to_string(h.get_body_as_string())
    );

    // whitespace adjacent to unencoded text is significant and stays out of
    // the encoded words
    let h = header(
        "Sender",
        address("fabïen@symfony.com", "Fabïen  Pötencier and  Länge  Grüße"),
    );
    assert_eq!(
        "=?utf-8?Q?Fab=C3=AFen__P=C3=B6tencier?= and  =?utf-8?Q?L=C3=A4nge__Gr=C3=BC=C3=9Fe?= <fabïen@symfony.com>",
        to_string(h.get_body_as_string())
    );
}

#[test]
fn testToString() {
    let h = header("Sender", address("fabien@symfony.com", ""));
    assert_eq!("Sender: fabien@symfony.com", to_string(h.to_string()));

    let h = header("Sender", address("fabien@symfony.com", "Fabien Potencier"));
    assert_eq!(
        "Sender: Fabien Potencier <fabien@symfony.com>",
        to_string(h.to_string())
    );
}

#[test]
fn testZeroDisplayName() {
    let header = header("Sender", address("fabien@symfony.com", "0"));
    assert_eq!(
        b"0 <fabien@symfony.com>".to_vec(),
        header.get_body_as_string().unwrap()
    );
}

#[test]
fn testBackslashIsEncodedInNonAsciiName() {
    let header = header("Sender", address("jorg@example.com", "Jörg CORP\\schmidt"));
    assert_eq!(
        b"=?utf-8?Q?J=C3=B6rg_CORP=5Cschmidt?= <jorg@example.com>".to_vec(),
        header.get_body_as_string().unwrap()
    );
}

#[test]
fn testLongDisplayNameThatIsNotAPhraseIsQuoted() {
    let name = format!("{}{}@", "a".repeat(30), " ".repeat(50_000));
    let header = header("Sender", address("fabien@symfony.com", &name));

    let start = Instant::now();
    let body = header.get_body_as_string().unwrap();

    assert!(start.elapsed() < Duration::from_secs(1));
    assert_eq!(
        format!("\"{name}\" <fabien@symfony.com>").into_bytes(),
        body
    );
}

#[test]
fn testDisplayNameWithManyNestedCommentsIsQuoted() {
    let name = format!("a{}{}", "(".repeat(10_000), ")".repeat(10_000));
    let header = header("Sender", address("fabien@symfony.com", &name));

    assert_eq!(
        format!("\"{name}\" <fabien@symfony.com>").into_bytes(),
        header.get_body_as_string().unwrap()
    );
}
