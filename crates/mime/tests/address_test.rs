//! AddressTest.php at symfony/mime v8.2.2. `assertSame()` of two
//! addresses compares their values (an `Address` is a value here).
//! testCreateWrongArg and testCreateArrayWrongArg are `n/a`: Rust's
//! types refuse a `stdClass` before the call.
//!
//! Upstream: symfony/mime Tests/AddressTest.php

use php2rs_rustfony_mime::{Address, Error};
use rstest::rstest;

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

fn to_string(address: &Address) -> String {
    String::from_utf8(address.to_string().unwrap()).unwrap()
}

fn rfc_compliance(result: Result<Address, Error>) -> Error {
    let error = result.unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\RfcComplianceException"));
    error
}

#[test]
fn testConstructor() {
    let a = address("fabien@symfonï.com", "");
    assert_eq!("fabien@symfonï.com", text(a.get_address()));
    assert_eq!("fabien@xn--symfon-nwa.com", to_string(&a));
    assert_eq!(
        b"fabien@xn--symfon-nwa.com".to_vec(),
        a.get_encoded_address().unwrap()
    );

    let a = address("fabien@symfonï.com", "Fabien");
    assert_eq!("Fabien", text(a.get_name()));
    assert_eq!("fabien@symfonï.com", text(a.get_address()));
    assert_eq!("\"Fabien\" <fabien@xn--symfon-nwa.com>", to_string(&a));
    assert_eq!(
        b"fabien@xn--symfon-nwa.com".to_vec(),
        a.get_encoded_address().unwrap()
    );
}

#[test]
fn testConstructorWithInvalidAddress() {
    rfc_compliance(Address::new("fab   pot@symfony.com", ""));
}

#[rstest]
#[case("user@example.com")]
#[case("first.last+tag@mail.example.co.uk")]
#[case("o_k-1@a-b.io")]
#[case("0123456789abcdef0123456789abcdef@example.com")]
#[case("o'brien@example.com")]
#[case("user@localhost")]
#[case("user@[127.0.0.1]")]
fn testConstructorWithValidAddress(#[case] valid: &str) {
    assert_eq!(valid, text(address(valid, "").get_address()));
}

#[rstest]
#[case("a..b@example.com")]
#[case(".a@example.com")]
#[case("a.@example.com")]
#[case("a@-example.com")]
#[case("a@example-.com")]
#[case("a@example..com")]
#[case("a@.example.com")]
#[case("a@example.com.")]
#[case("@example.com")]
#[case("a@")]
fn testConstructorWithInvalidAddresses(#[case] invalid: &str) {
    rfc_compliance(Address::new(invalid, ""));
}

#[test]
fn testConstructorWithUnquotedAtSignInLocalPart() {
    let error = rfc_compliance(Address::new("em@il@example.test", ""));
    assert_eq!(
        "Email \"em@il@example.test\" does not comply with addr-spec of RFC 5322.",
        error.message()
    );
}

#[test]
fn testConstructorWithQuotedAtSignInLocalPart() {
    let a = address("\"em@il\"@example.test", "");
    assert_eq!("\"em@il\"@example.test", text(a.get_address()));
}

#[test]
fn testConstructorWithAtSignInDomainLiteral() {
    let a = address("user@[em@il]", "");
    assert_eq!("user@[em@il]", text(a.get_address()));
}

#[test]
fn testConstructorWithUnquotedAtSignInLocalPartAndDomainLiteral() {
    rfc_compliance(Address::new("em@il@[example]", ""));
}

#[test]
fn testConstructorWithQuotedAtSignInLocalPartAndDomainLiteral() {
    let a = address("\"em@il\"@[em@il]", "");
    assert_eq!("\"em@il\"@[em@il]", text(a.get_address()));
}

#[test]
fn testConstructorWithAnAtSignInACommentInTheDomain() {
    let a = address("user@example(c@mment).test", "");
    assert_eq!("user@example(c@mment).test", text(a.get_address()));
}

#[rstest]
#[case::quoted_string("\"a,b:c;<d>\"@example.com")]
#[case::quoted_pair("\"a\\\"b(c\"@example.com")]
#[case::comment_in_the_domain("user@example(a,b;c).test")]
#[case::domain_literal("user@[127.0.0.1]")]
fn testConstructorWithSpecialsInQuotedStringsCommentsAndDomainLiterals(#[case] addr_spec: &str) {
    let a = address(addr_spec, "");
    assert_eq!(addr_spec, text(a.get_address()));
}

#[rstest]
#[case::list_after_a_quoted_at_sign("\"a@b\"@example.com,c")]
#[case::list_in_the_domain("a@example.com,b")]
fn testConstructorWithMoreThanOneAddrSpec(#[case] address: &str) {
    rfc_compliance(Address::new(address, ""));
}

const ADDRESSES_WITH_CONTROL_CHARACTERS: [(&str, &[u8]); 7] = [
    (
        "CRLF in quoted-string",
        b"\"x\r\nBcc: attacker@evil\"@example.com",
    ),
    ("CR only", b"foo\r@example.com"),
    ("LF only", b"foo\n@example.com"),
    ("NUL byte", b"foo\x00@example.com"),
    ("HTAB", b"foo\t@example.com"),
    ("DEL (0x7F)", b"foo\x7F@example.com"),
    ("control char in domain", b"foo@example\x01.com"),
];

#[test]
fn testConstructorRejectsControlCharactersInAddress() {
    for (case, address) in ADDRESSES_WITH_CONTROL_CHARACTERS {
        let error = Address::new(address, b"").unwrap_err();
        assert!(error.is_a("InvalidArgumentException"), "{case}");
    }
}

const NAMES_WITH_CONTROL_CHARACTERS: [(&str, &[u8]); 7] = [
    ("NUL byte", b"a\x00b"),
    ("SOH (0x01)", b"a\x01b"),
    ("LF", b"a\nb"),
    ("CR", b"a\rb"),
    ("VT (0x0B)", b"a\x0Bb"),
    ("US (0x1F)", b"a\x1Fb"),
    ("DEL (0x7F)", b"a\x7Fb"),
];

#[test]
fn testConstructorStripsControlCharactersFromName() {
    for (case, name) in NAMES_WITH_CONTROL_CHARACTERS {
        let a = Address::new("fabien@symfony.com", name).unwrap();
        assert_eq!("ab", text(a.get_name()), "{case}");
        assert_eq!("\"ab\" <fabien@symfony.com>", to_string(&a), "{case}");
    }
}

#[test]
fn testConstructorKeepsTheOnlyControlCharacterLegalInAPhrase() {
    let a = address("fabien@symfony.com", "Jean\tDupont");
    assert_eq!("Jean\tDupont", text(a.get_name()));
}

#[test]
fn testCreate() {
    let a = address("fabien@symfony.com", "");
    assert_eq!(a, Address::create(&a).unwrap());
    let b = address("helene@symfony.com", "Helene");
    assert_eq!(b, Address::create(&b).unwrap());
    assert_eq!(a, Address::create("fabien@symfony.com").unwrap());
}

#[test]
fn testCreateWithInvalidFormat() {
    let error = Address::create("<fabien@symfony").unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\InvalidArgumentException"));
    assert_eq!(
        "Could not parse \"<fabien@symfony\" to a \"Symfony\\Component\\Mime\\Address\" instance.",
        error.message()
    );
}

#[rstest]
#[case::quoted_local_part("\"<jane@example.org>\"@example.com")]
#[case::comment_in_the_domain("jane@example(<jane@example.org>).com")]
#[case::domain_literal("jane@[<jane@example.org>]")]
fn testCreateWithAnAddrSpecThatHoldsAngleBrackets(#[case] addr_spec: &str) {
    let address = Address::create(addr_spec).unwrap();
    assert_eq!(addr_spec, text(address.get_address()));
    assert_eq!("", text(address.get_name()));
}

#[rstest]
#[case::quoted_string_followed_by_an_atom("\"<jane@example.org>\".jane@example.com")]
#[case::domain_after_the_closing_angle_bracket("jane <jane@example.org>@example.com")]
fn testCreateWithAnInvalidAddrSpecThatHoldsAngleBrackets(#[case] addr_spec: &str) {
    rfc_compliance(Address::create(addr_spec));
}

#[rstest]
#[case::quote("Fabien \"Potencier")]
#[case::backslash("Fabien \\ Potencier")]
#[case::trailing_backslash("Fabien\\")]
#[case::quoted("\"Fabien\"")]
#[case::single_quoted("'Fabien'")]
#[case::angle_bracket("Fabien <Potencier")]
#[case::long(&"a\"".repeat(10000))]
fn testCreateFromToStringKeepsTheDisplayName(#[case] name: &str) {
    let address = address("fabien@symfony.com", name);
    let created = Address::create(address.to_string().unwrap()).unwrap();
    assert_eq!(name, text(created.get_name()));
}

#[rstest]
#[case("Fab\"ien", "\"Fab\\\"ien\" <fabien@symfony.com>")]
#[case("Fabien", "'Fabien' <fabien@symfony.com>")]
#[case("Fabien 'Boss'", "\"Fabien 'Boss'\" <fabien@symfony.com>")]
// only the escapes that toString() writes are removed
#[case("ACME\\Sales", "\"ACME\\Sales\" <sales@example.com>")]
#[case("O\\'Brien", "\"O\\'Brien\" <obrien@example.com>")]
fn testCreateWithQuotedDisplayName(#[case] name: &str, #[case] address: &str) {
    assert_eq!(name, text(Address::create(address).unwrap().get_name()));
}

const FROM_STRING: [(&str, &str, &str); 11] = [
    ("example@example.com", "", "example@example.com"),
    ("<example@example.com>", "", "example@example.com"),
    (
        "Jane Doe <example@example.com>",
        "Jane Doe",
        "example@example.com",
    ),
    (
        "Jane Doe<example@example.com>",
        "Jane Doe",
        "example@example.com",
    ),
    (
        "'Jane Doe' <example@example.com>",
        "Jane Doe",
        "example@example.com",
    ),
    (
        "\"Jane Doe\" <example@example.com>",
        "Jane Doe",
        "example@example.com",
    ),
    (
        "Jane Doe <\"ex<ample\"@example.com>",
        "Jane Doe",
        "\"ex<ample\"@example.com",
    ),
    (
        "Jane Doe <\"ex<amp>le\"@example.com>",
        "Jane Doe",
        "\"ex<amp>le\"@example.com",
    ),
    (
        "Jane Doe > <\"ex<am  p>le\"@example.com>",
        "Jane Doe >",
        "\"ex<am  p>le\"@example.com",
    ),
    (
        "Jane Doe <example@example.com>discarded",
        "Jane Doe",
        "example@example.com",
    ),
    (
        "\"example@example.com\" <example@example.com>",
        "example@example.com",
        "example@example.com",
    ),
];

#[test]
fn testCreateWithString() {
    for (string, display_name, addr_spec) in FROM_STRING {
        let address = Address::create(string).unwrap();
        assert_eq!(display_name, text(address.get_name()), "{string}");
        assert_eq!(addr_spec, text(address.get_address()), "{string}");
        let from_to_string = Address::create(address.to_string().unwrap()).unwrap();
        assert_eq!(display_name, text(from_to_string.get_name()), "{string}");
        assert_eq!(addr_spec, text(from_to_string.get_address()), "{string}");
    }
}

#[test]
fn testCreateArray() {
    let fabien = address("fabien@symfony.com", "");
    let helene = address("helene@symfony.com", "Helene");
    assert_eq!(
        vec![fabien.clone(), helene.clone()],
        Address::create_array([&fabien, &helene]).unwrap()
    );

    assert_eq!(
        vec![fabien],
        Address::create_array(["fabien@symfony.com"]).unwrap()
    );
}

#[test]
fn testUnicodeLocalpart() {
    // dømi means example and is reserved by the .fo registry
    assert!(!address("info@dømi.fo", "").has_unicode_localpart());
    assert!(address("dømi@dømi.fo", "").has_unicode_localpart());
}

#[test]
fn testNameEmpty() {
    for name in ["", " ", " \r\n "] {
        let mail = "mail@example.org";
        assert_eq!(mail, to_string(&address(mail, name)), "{name:?}");
    }
}

#[test]
fn testEncodeNameIfNameContainsCommas() {
    let address = address("fabien@symfony.com", "Fabien, \"Potencier");
    assert_eq!(
        "\"Fabien, \\\"Potencier\" <fabien@symfony.com>",
        to_string(&address)
    );
}

#[test]
fn testEncodeNameIfNameContainsBackslashes() {
    let a = address("fabien@symfony.com", "Fabien \\ \"Potencier");
    assert_eq!(
        "\"Fabien \\\\ \\\"Potencier\" <fabien@symfony.com>",
        to_string(&a)
    );

    let a = address("fabien@symfony.com", "Fabien\\");
    assert_eq!("\"Fabien\\\\\" <fabien@symfony.com>", to_string(&a));
}

#[test]
fn testEncodeNameIfNameIsNotValidUtf8() {
    let address = Address::new("fabien@symfony.com", b"Fabien \xB1 \\ Potencier").unwrap();
    assert_eq!(
        b"\"Fabien \xB1 \\\\ Potencier\" <fabien@symfony.com>".to_vec(),
        address.to_string().unwrap()
    );
}
