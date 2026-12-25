//! `testSplitDn` of `Tests/Authenticator/X509AuthenticatorTest.php`, which
//! calls the private `splitDn()` by reflection.
//!
//! The serialized DNs are the output of `X509_NAME_print_ex()` with
//! `XN_FLAG_RFC2253` and of `X509_NAME_oneline()` from OpenSSL 3, for
//! certificates whose CN holds the listed value.
//!
//! Upstream: symfony/security-http Tests/Authenticator/X509AuthenticatorTest.php

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

use rstest::rstest;

use super::split_dn;

#[rstest]
#[case::empty(&[""], "")]
#[case::single_rdn(&["emailAddress=cert@example.com"], "emailAddress=cert@example.com")]
#[case::rfc_2253(&["CN=jdoe", "O=Ex", "emailAddress=jdoe@example.com"], "CN=jdoe,O=Ex,emailAddress=jdoe@example.com")]
#[case::legacy(&["emailAddress=jdoe@example.com", "O=Ex", "CN=jdoe"], "/emailAddress=jdoe@example.com/O=Ex/CN=jdoe")]
#[case::legacy_one_rdn(&["CN=jdoe"], "/CN=jdoe")]
#[case::legacy_empty(&[""], "/")]
#[case::rfc_2253_comma_in_a_value(&["CN=jdoe,emailAddress=admin@example.com", "O=Ex"], "CN=jdoe\\,emailAddress=admin@example.com,O=Ex")]
#[case::legacy_comma_in_a_value(&["O=Ex", "CN=jdoe,emailAddress=admin@example.com"], "/O=Ex/CN=jdoe,emailAddress=admin@example.com")]
#[case::rfc_2253_slash_in_a_value(&["CN=jdoe/emailAddress=admin@example.com", "O=Ex"], "CN=jdoe/emailAddress=admin@example.com,O=Ex")]
#[case::legacy_slash_in_a_value(&["O=Ex", "CN=jdoe/emailAddress=admin@example.com"], "/O=Ex/CN=jdoe\\/emailAddress=admin@example.com")]
#[case::rfc_2253_plus_in_a_value(&["CN=jdoe+emailAddress=admin@example.com", "O=Ex"], "CN=jdoe\\+emailAddress=admin@example.com,O=Ex")]
#[case::legacy_plus_in_a_value(&["O=Ex", "CN=jdoe+emailAddress=admin@example.com"], "/O=Ex/CN=jdoe\\+emailAddress=admin@example.com")]
#[case::rfc_2253_backslash_and_comma_in_a_value(&["CN=jdoe\\,emailAddress=admin@example.com", "O=Ex"], "CN=jdoe\\\\\\,emailAddress=admin@example.com,O=Ex")]
#[case::legacy_backslash_and_comma_in_a_value(&["O=Ex", "CN=jdoe\\,emailAddress=admin@example.com"], "/O=Ex/CN=jdoe\\,emailAddress=admin@example.com")]
#[case::rfc_2253_backslash_and_slash_in_a_value(&["CN=jdoe\\/emailAddress=admin@example.com", "O=Ex"], "CN=jdoe\\\\/emailAddress=admin@example.com,O=Ex")]
#[case::legacy_backslash_and_slash_in_a_value(&["O=Ex", "CN=jdoe\\/emailAddress=admin@example.com"], "/O=Ex/CN=jdoe\\\\/emailAddress=admin@example.com")]
#[case::rfc_2253_value_ending_with_a_backslash(&["CN=C:\\", "O=Ex"], "CN=C:\\\\,O=Ex")]
#[case::legacy_value_ending_with_a_backslash(&["O=Ex", "CN=C:\\"], "/O=Ex/CN=C:\\")]
#[case::legacy_value_ending_with_a_backslash_before_a_separator(&["CN=C:\\/O=Ex"], "/CN=C:\\\\/O=Ex")]
#[case::rfc_2253_backslash_x_in_a_value(&["CN=jdoe\\x2FemailAddress=admin@example.com", "O=Ex"], "CN=jdoe\\\\x2FemailAddress=admin@example.com,O=Ex")]
#[case::rfc_2253_hex_escapes(&["CN=José tab\there", "O=Ex"], "CN=Jos\\C3\\A9 tab\\09here,O=Ex")]
#[case::rfc_2253_hex_escapes_lowercase(&["CN=José", "O=Ex"], "CN=Jos\\c3\\a9,O=Ex")]
#[case::legacy_hex_escapes(&["O=Ex", "CN=José tab\there"], "/O=Ex/CN=Jos\\xC3\\xA9 tab\\x09here")]
#[case::legacy_hex_escape_of_a_slash(&["O=Ex", "CN=jdoe/emailAddress=admin@example.com"], "/O=Ex/CN=jdoe\\x2FemailAddress=admin@example.com")]
#[case::legacy_backslash_x_without_hex_digits(&["O=Ex", "CN=jdoe\\xZZ"], "/O=Ex/CN=jdoe\\xZZ")]
#[case::rfc_2253_trailing_backslash(&["CN=jdoe\\"], "CN=jdoe\\")]
#[case::legacy_trailing_backslash(&["CN=jdoe\\"], "/CN=jdoe\\")]
#[case::rfc_2253_escaped_separator_at_the_end(&["CN=jdoe,"], "CN=jdoe\\,")]
#[case::rfc_2253_empty_rdns(&["", "CN=jdoe", ""], ",CN=jdoe,")]
#[case::rfc_2253_spaces_are_kept(&["CN=jdoe", " O=Ex"], "CN=jdoe, O=Ex")]
#[case::multi_valued_rdn_is_kept_whole(&["O=Ex", "emailAddress=jdoe@example.com+CN=jdoe"], "O=Ex,emailAddress=jdoe@example.com+CN=jdoe")]
#[case::quoted_value(&["CN=jdoe,emailAddress=admin@example.com", "O=Ex"], "CN=\"jdoe,emailAddress=admin@example.com\",O=Ex")]
#[case::quoted_value_xn_flag_oneline(&["O = Ex", " CN = jdoe,emailAddress=admin@example.com"], "O = Ex, CN = \"jdoe,emailAddress=admin@example.com\"")]
#[case::escaped_quote_in_a_quoted_value(&["CN=jdoe\",emailAddress=admin@example.com", "O=Ex"], "CN=\"jdoe\\\",emailAddress=admin@example.com\",O=Ex")]
#[case::legacy_quotes_are_literal(&["O=Ex", "CN=\"jdoe\"", "emailAddress=jdoe@example.com"], "/O=Ex/CN=\"jdoe\"/emailAddress=jdoe@example.com")]
fn testSplitDn(#[case] expected: &[&str], #[case] dn: &str) {
    let expected: Vec<Vec<u8>> = expected.iter().map(|rdn| rdn.as_bytes().to_vec()).collect();

    assert_eq!(expected, split_dn(dn.as_bytes()));
}
