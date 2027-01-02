//! IdentificationHeaderTest.php at symfony/mime v8.2.3.
//!
//! Upstream: symfony/mime Tests/Header/IdentificationHeaderTest.php

use php2rs_rustfony_mime::header::{HeaderBody, IdentificationHeader};

use super::{text, to_string};

fn header(name: &str, id: &str) -> IdentificationHeader {
    IdentificationHeader::new(name, [id]).unwrap()
}

fn id(header: &IdentificationHeader) -> String {
    text(header.get_id().unwrap())
}

fn ids(header: &IdentificationHeader) -> Vec<String> {
    header.get_ids().iter().map(text).collect()
}

fn invalid(id: &str) -> String {
    let error = IdentificationHeader::new("References", [id]).unwrap_err();
    error.message().to_owned()
}

#[test]
fn testValueMatchesMsgIdSpec() {
    let h = header("Message-ID", "id-left@id-right");
    assert_eq!("<id-left@id-right>", to_string(h.get_body_as_string()));
}

#[test]
fn testIdCanBeRetrievedVerbatim() {
    assert_eq!(
        "id-left@id-right",
        id(&header("Message-ID", "id-left@id-right"))
    );
}

#[test]
fn testMultipleIdsCanBeSet() {
    let mut h = header("References", "c@d");
    h.set_ids(["a@b", "x@y"]).unwrap();
    assert_eq!(vec!["a@b", "x@y"], ids(&h));
}

#[test]
fn testSettingMultipleIdsProducesAListValue() {
    let h = IdentificationHeader::new("References", ["a@b", "x@y"]).unwrap();
    assert_eq!("<a@b> <x@y>", to_string(h.get_body_as_string()));
}

#[test]
fn testIdLeftCanBeQuoted() {
    let h = header("References", "\"ab\"@c");
    assert_eq!("\"ab\"@c", id(&h));
    assert_eq!("<\"ab\"@c>", to_string(h.get_body_as_string()));
}

#[test]
fn testIdLeftCanContainAnglesAsQuotedPairs() {
    let h = header("References", "\"a\\<\\>b\"@c");
    assert_eq!("\"a\\<\\>b\"@c", id(&h));
    assert_eq!("<\"a\\<\\>b\"@c>", to_string(h.get_body_as_string()));
}

#[test]
fn testIdLeftCanBeDotAtom() {
    let h = header("References", "a.b+&%$.c@d");
    assert_eq!("a.b+&%$.c@d", id(&h));
    assert_eq!("<a.b+&%$.c@d>", to_string(h.get_body_as_string()));
}

#[test]
fn testInvalidIdLeftThrowsException() {
    assert_eq!(
        "Email \"a b c@d\" does not comply with addr-spec of RFC 5322.",
        invalid("a b c@d")
    );
}

#[test]
fn testIdRightCanBeDotAtom() {
    let h = header("References", "a@b.c+&%$.d");
    assert_eq!("a@b.c+&%$.d", id(&h));
    assert_eq!("<a@b.c+&%$.d>", to_string(h.get_body_as_string()));
}

#[test]
fn testIdRightCanBeLiteral() {
    let h = header("References", "a@[1.2.3.4]");
    assert_eq!("a@[1.2.3.4]", id(&h));
    assert_eq!("<a@[1.2.3.4]>", to_string(h.get_body_as_string()));
}

#[test]
fn testIdRigthIsIdnEncoded() {
    let h = header("References", "a@ä");
    assert_eq!("a@ä", id(&h));
    assert_eq!("<a@xn--4ca>", to_string(h.get_body_as_string()));
}

#[test]
fn testInvalidIdRightThrowsException() {
    assert_eq!(
        "Email \"a@b c d\" does not comply with addr-spec of RFC 5322.",
        invalid("a@b c d")
    );
}

#[test]
fn testMissingAtSignThrowsException() {
    assert_eq!(
        "Email \"abc\" does not comply with addr-spec of RFC 5322.",
        invalid("abc")
    );
}

#[test]
fn testSetBody() {
    let mut h = header("Message-ID", "c@d");
    h.set_body(HeaderBody::Text(b"a@b".to_vec())).unwrap();
    assert_eq!(vec!["a@b"], ids(&h));
}

#[test]
fn testGetBody() {
    let h = header("Message-ID", "a@b");
    assert_eq!(HeaderBody::Ids(vec![b"a@b".to_vec()]), h.get_body());
}

#[test]
fn testStringValue() {
    let h = IdentificationHeader::new("References", ["a@b", "x@y"]).unwrap();
    assert_eq!("References: <a@b> <x@y>", to_string(h.to_string()));
}
