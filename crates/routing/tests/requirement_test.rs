//! RequirementTest.php at symfony/routing a5496397cbc2be35e9fa19dd5bfccbf35ef73006.
//! Names and assertions are PHPUnit's; each `#[TestWith]` or data
//! provider set is an rstest case named by its PHPUnit index.
//!
//! Upstream: symfony/routing Tests/Requirement/RequirementTest.php

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_routing::requirement::Requirement;
use php2rs_rustfony_routing::route::{Arguments, Route};
use rstest::rstest;

/// `(new Route('/{$name}', [], [$name => $requirement]))->compile()->getRegex()`
/// matched against `'/'.$subject`.
fn matches(name: &str, requirement: &str, subject: &str) -> bool {
    let mut requirements = PhpArray::new();
    requirements.insert(name, Value::from(requirement));
    let mut route = Route::with(
        format!("/{{{name}}}"),
        Arguments {
            requirements,
            ..Arguments::default()
        },
    )
    .unwrap();
    let regex = route.compile().unwrap().regex().clone();
    Pcre::new(regex.as_bytes())
        .unwrap()
        .is_match(format!("/{subject}").as_bytes())
        .unwrap()
}

#[rstest]
#[case::data_set_0("FOO")]
#[case::data_set_1("foo")]
#[case::data_set_2("1987")]
#[case::data_set_3("42-42")]
#[case::data_set_4("fo2o-bar")]
#[case::data_set_5("foo-bA198r-Ccc")]
#[case::data_set_6("fo10O-bar-CCc-fooba187rccc")]
fn testAsciiSlugOK(#[case] slug: &str) {
    assert!(matches("slug", Requirement::ASCII_SLUG, slug));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("-")]
#[case::data_set_2("fôo")]
#[case::data_set_3("-FOO")]
#[case::data_set_4("foo-")]
#[case::data_set_5("-foo-")]
#[case::data_set_6("-foo-bar-")]
#[case::data_set_7("foo--bar")]
fn testAsciiSlugKO(#[case] slug: &str) {
    assert!(!matches("slug", Requirement::ASCII_SLUG, slug));
}

#[rstest]
#[case::data_set_0("foo")]
#[case::data_set_1("foo/bar/ccc")]
#[case::data_set_2("///")]
fn testCatchAllOK(#[case] path: &str) {
    assert!(matches("path", Requirement::CATCH_ALL, path));
}

#[rstest]
#[case::data_set_0("")]
fn testCatchAllKO(#[case] path: &str) {
    assert!(!matches("path", Requirement::CATCH_ALL, path));
}

#[rstest]
#[case::data_set_0("0000-01-01")]
#[case::data_set_1("9999-12-31")]
#[case::data_set_2("2022-04-15")]
#[case::data_set_3("2024-02-29")]
#[case::data_set_4("1243-04-31")]
fn testDateYmdOK(#[case] date: &str) {
    assert!(matches("date", Requirement::DATE_YMD, date));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("foo")]
#[case::data_set_2("0000-01-00")]
#[case::data_set_3("9999-00-31")]
#[case::data_set_4("2022-02-30")]
#[case::data_set_5("2022-02-31")]
fn testDateYmdKO(#[case] date: &str) {
    assert!(!matches("date", Requirement::DATE_YMD, date));
}

#[rstest]
#[case::data_set_0("0")]
#[case::data_set_1("012")]
#[case::data_set_2("1")]
#[case::data_set_3("42")]
#[case::data_set_4("42198")]
#[case::data_set_5(
    "999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999"
)]
fn testDigitsOK(#[case] digits: &str) {
    assert!(matches("digits", Requirement::DIGITS, digits));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("foo")]
#[case::data_set_2("-1")]
#[case::data_set_3("3.14")]
fn testDigitsKO(#[case] digits: &str) {
    assert!(!matches("digits", Requirement::DIGITS, digits));
}

#[rstest]
#[case::data_set_0("67c8b7d295c70befc3070bf2")]
#[case::data_set_1("000000000000000000000000")]
fn testMongoDbIdOK(#[case] id: &str) {
    assert!(matches("id", Requirement::MONGODB_ID, id));
}

#[rstest]
#[case::data_set_0("67C8b7D295C70BEFC3070BF2")]
#[case::data_set_1("67c8b7d295c70befc3070bg2")]
#[case::data_set_2("67c8b7d295c70befc3070bf2a")]
#[case::data_set_3("67c8b7d295c70befc3070bf")]
fn testMongoDbIdKO(#[case] id: &str) {
    assert!(!matches("id", Requirement::MONGODB_ID, id));
}

#[rstest]
#[case::data_set_0("1")]
#[case::data_set_1("42")]
#[case::data_set_2("42198")]
#[case::data_set_3(
    "999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999"
)]
fn testPositiveIntOK(#[case] digits: &str) {
    assert!(matches("digits", Requirement::POSITIVE_INT, digits));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("0")]
#[case::data_set_2("045")]
#[case::data_set_3("foo")]
#[case::data_set_4("-1")]
#[case::data_set_5("3.14")]
fn testPositiveIntKO(#[case] digits: &str) {
    assert!(!matches("digits", Requirement::POSITIVE_INT, digits));
}

#[rstest]
#[case::data_set_0("00000000000000000000000000")]
#[case::data_set_1("ZZZZZZZZZZZZZZZZZZZZZZZZZZ")]
#[case::data_set_2("01G0P4XH09KW3RCF7G4Q57ESN0")]
#[case::data_set_3("05CSACM1MS9RB9H5F61BYA146Q")]
fn testUidBase32OK(#[case] uid: &str) {
    assert!(matches("uid", Requirement::UID_BASE32, uid));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("foo")]
#[case::data_set_2("01G0P4XH09KW3RCF7G4Q57ESN")]
#[case::data_set_3("01G0P4XH09KW3RCF7G4Q57ESNU")]
fn testUidBase32KO(#[case] uid: &str) {
    assert!(!matches("uid", Requirement::UID_BASE32, uid));
}

#[rstest]
#[case::data_set_0("1111111111111111111111")]
#[case::data_set_1("zzzzzzzzzzzzzzzzzzzzzz")]
#[case::data_set_2("1BkPBX6T19U8TUAjBTtgwH")]
#[case::data_set_3("1fg491dt8eQpf2TU42o2bY")]
fn testUidBase58OK(#[case] uid: &str) {
    assert!(matches("uid", Requirement::UID_BASE58, uid));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("foo")]
#[case::data_set_2("1BkPBX6T19U8TUAjBTtgw")]
#[case::data_set_3("1BkPBX6T19U8TUAjBTtgwI")]
fn testUidBase58KO(#[case] uid: &str) {
    assert!(!matches("uid", Requirement::UID_BASE58, uid));
}

#[rstest]
#[case::data_set_0("00000000-0000-0000-0000-000000000000")]
#[case::data_set_1("ffffffff-ffff-ffff-ffff-ffffffffffff")]
#[case::data_set_2("01802c4e-c409-9f07-863c-f025ca7766a0")]
#[case::data_set_3("056654ca-0699-4e16-9895-e60afca090d7")]
fn testUidRfc4122OK(#[case] uid: &str) {
    assert!(matches("uid", Requirement::UID_RFC4122, uid));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("foo")]
#[case::data_set_2("01802c4e-c409-9f07-863c-f025ca7766a")]
#[case::data_set_3("01802c4e-c409-9f07-863c-f025ca7766ag")]
#[case::data_set_4("01802c4ec4099f07863cf025ca7766a0")]
fn testUidRfc4122KO(#[case] uid: &str) {
    assert!(!matches("uid", Requirement::UID_RFC4122, uid));
}

#[rstest]
#[case::data_set_0("00000000-0000-0000-0000-000000000000")]
#[case::data_set_1("ffffffff-ffff-ffff-ffff-ffffffffffff")]
#[case::data_set_2("01802c4e-c409-9f07-863c-f025ca7766a0")]
#[case::data_set_3("056654ca-0699-4e16-9895-e60afca090d7")]
fn testUidRfc9562OK(#[case] uid: &str) {
    assert!(matches("uid", Requirement::UID_RFC9562, uid));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("foo")]
#[case::data_set_2("01802c4e-c409-9f07-863c-f025ca7766a")]
#[case::data_set_3("01802c4e-c409-9f07-863c-f025ca7766ag")]
#[case::data_set_4("01802c4ec4099f07863cf025ca7766a0")]
fn testUidRfc9562KO(#[case] uid: &str) {
    assert!(!matches("uid", Requirement::UID_RFC9562, uid));
}

#[rstest]
#[case::data_set_0("00000000000000000000000000")]
#[case::data_set_1("7ZZZZZZZZZZZZZZZZZZZZZZZZZ")]
#[case::data_set_2("01G0P4ZPM69QTD4MM4ENAEA4EW")]
fn testUlidOK(#[case] ulid: &str) {
    assert!(matches("ulid", Requirement::ULID, ulid));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("foo")]
#[case::data_set_2("8ZZZZZZZZZZZZZZZZZZZZZZZZZ")]
#[case::data_set_3("01G0P4ZPM69QTD4MM4ENAEA4E")]
fn testUlidKO(#[case] ulid: &str) {
    assert!(!matches("ulid", Requirement::ULID, ulid));
}

#[rstest]
#[case::data_set_0("00000000-0000-1000-8000-000000000000")]
#[case::data_set_1("ffffffff-ffff-6fff-bfff-ffffffffffff")]
#[case::data_set_2("8c670a1c-bc95-11ec-8422-0242ac120002")]
#[case::data_set_3("61c86569-e477-3ed9-9e3b-1562edb03277")]
#[case::data_set_4("e55a29be-ba25-46e0-a5e5-85b78a6f9a11")]
#[case::data_set_5("bad98960-f1a1-530e-9a82-07d0b6c4e62f")]
#[case::data_set_6("1ecbc9a8-432d-6b14-af93-715adc3b830c")]
fn testUuidOK(#[case] uuid: &str) {
    assert!(matches("uuid", Requirement::UUID, uuid));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("foo")]
#[case::data_set_2("01802c74-d78c-b085-0cdf-7cbad87c70a3")]
#[case::data_set_3("e55a29be-ba25-46e0-a5e5-85b78a6f9a1")]
#[case::data_set_4("e55a29bh-ba25-46e0-a5e5-85b78a6f9a11")]
#[case::data_set_5("e55a29beba2546e0a5e585b78a6f9a11")]
#[case::data_set_6("21902510-bc96-21ec-8422-0242ac120002")]
fn testUuidKO(#[case] uuid: &str) {
    assert!(!matches("uuid", Requirement::UUID, uuid));
}

#[rstest]
#[case::data_set_0("00000000-0000-1000-8000-000000000000")]
#[case::data_set_1("ffffffff-ffff-1fff-bfff-ffffffffffff")]
#[case::data_set_2("21902510-bc96-11ec-8422-0242ac120002")]
#[case::data_set_3("a8ff8f60-088e-1099-a09d-53afc49918d1")]
#[case::data_set_4("b0ac612c-9117-17a1-901f-53afc49918d1")]
fn testUuidV1OK(#[case] uuid: &str) {
    assert!(matches("uuid", Requirement::UUID_V1, uuid));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("foo")]
#[case::data_set_2("a3674b89-0170-3e30-8689-52939013e39c")]
#[case::data_set_3("e0040090-3cb0-4bf9-a868-407770c964f9")]
#[case::data_set_4("2e2b41d9-e08c-53d2-b435-818b9c323942")]
#[case::data_set_5("2a37b67a-5eaa-6424-b5d6-ffc9ba0f2a13")]
fn testUuidV1KO(#[case] uuid: &str) {
    assert!(!matches("uuid", Requirement::UUID_V1, uuid));
}

#[rstest]
#[case::data_set_0("00000000-0000-3000-8000-000000000000")]
#[case::data_set_1("ffffffff-ffff-3fff-bfff-ffffffffffff")]
#[case::data_set_2("2b3f1427-33b2-30a9-8759-07355007c204")]
#[case::data_set_3("c38e7b09-07f7-3901-843d-970b0186b873")]
fn testUuidV3OK(#[case] uuid: &str) {
    assert!(matches("uuid", Requirement::UUID_V3, uuid));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("foo")]
#[case::data_set_2("e24d9c0e-bc98-11ec-9924-53afc49918d1")]
#[case::data_set_3("1c240248-7d0b-41a4-9d20-61ad2915a58c")]
#[case::data_set_4("4816b668-385b-5a65-808d-bca410f45090")]
#[case::data_set_5("1d2f3104-dff6-64c6-92ff-0f74b1d0e2af")]
fn testUuidV3KO(#[case] uuid: &str) {
    assert!(!matches("uuid", Requirement::UUID_V3, uuid));
}

#[rstest]
#[case::data_set_0("00000000-0000-4000-8000-000000000000")]
#[case::data_set_1("ffffffff-ffff-4fff-bfff-ffffffffffff")]
#[case::data_set_2("b8f15bf4-46e2-4757-bbce-11ae83f7a6ea")]
#[case::data_set_3("eaf51230-1ce2-40f1-ab18-649212b26198")]
fn testUuidV4OK(#[case] uuid: &str) {
    assert!(matches("uuid", Requirement::UUID_V4, uuid));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("foo")]
#[case::data_set_2("15baaab2-f310-11d2-9ecf-53afc49918d1")]
#[case::data_set_3("acd44dc8-d2cc-326c-9e3a-80a3305a25e8")]
#[case::data_set_4("7fc2705f-a8a4-5b31-99a8-890686d64189")]
#[case::data_set_5("1ecbc991-3552-6920-998e-efad54178a98")]
fn testUuidV4KO(#[case] uuid: &str) {
    assert!(!matches("uuid", Requirement::UUID_V4, uuid));
}

#[rstest]
#[case::data_set_0("00000000-0000-5000-8000-000000000000")]
#[case::data_set_1("ffffffff-ffff-5fff-bfff-ffffffffffff")]
#[case::data_set_2("49f4d32c-28b3-5802-8717-a2896180efbd")]
#[case::data_set_3("58b3c62e-a7df-5a82-93a6-fbe5fda681c1")]
fn testUuidV5OK(#[case] uuid: &str) {
    assert!(matches("uuid", Requirement::UUID_V5, uuid));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("foo")]
#[case::data_set_2("b99ad578-fdd3-1135-9d3b-53afc49918d1")]
#[case::data_set_3("b3ee3071-7a2b-3e17-afdf-6b6aec3acf85")]
#[case::data_set_4("2ab4f5a7-6412-46c1-b3ab-1fe1ed391e27")]
#[case::data_set_5("135fdd3d-e193-653e-865d-67e88cf12e44")]
fn testUuidV5KO(#[case] uuid: &str) {
    assert!(!matches("uuid", Requirement::UUID_V5, uuid));
}

#[rstest]
#[case::data_set_0("00000000-0000-6000-8000-000000000000")]
#[case::data_set_1("ffffffff-ffff-6fff-bfff-ffffffffffff")]
#[case::data_set_2("2c51caad-c72f-66b2-b6d7-8766d36c73df")]
#[case::data_set_3("17941ebb-48fa-6bfe-9bbd-43929f8784f5")]
#[case::data_set_4("1ecbc993-f6c2-67f2-8fbe-295ed594b344")]
fn testUuidV6OK(#[case] uuid: &str) {
    assert!(matches("uuid", Requirement::UUID_V6, uuid));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("foo")]
#[case::data_set_2("821040f4-7b67-12a3-9770-53afc49918d1")]
#[case::data_set_3("802dc245-aaaa-3649-98c6-31c549b0df86")]
#[case::data_set_4("92d2e5ad-bc4e-4947-a8d9-77706172ca83")]
#[case::data_set_5("6e124559-d260-511e-afdc-e57c7025fed0")]
fn testUuidV6KO(#[case] uuid: &str) {
    assert!(!matches("uuid", Requirement::UUID_V6, uuid));
}

#[rstest]
#[case::data_set_0("00000000-0000-7000-8000-000000000000")]
#[case::data_set_1("ffffffff-ffff-7fff-bfff-ffffffffffff")]
#[case::data_set_2("01910577-4898-7c47-966e-68d127dde2ac")]
fn testUuidV7OK(#[case] uuid: &str) {
    assert!(matches("uuid", Requirement::UUID_V7, uuid));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("foo")]
#[case::data_set_2("15baaab2-f310-11d2-9ecf-53afc49918d1")]
#[case::data_set_3("acd44dc8-d2cc-326c-9e3a-80a3305a25e8")]
#[case::data_set_4("7fc2705f-a8a4-5b31-99a8-890686d64189")]
#[case::data_set_5("1ecbc991-3552-6920-998e-efad54178a98")]
fn testUuidV7KO(#[case] uuid: &str) {
    assert!(!matches("uuid", Requirement::UUID_V7, uuid));
}

#[rstest]
#[case::data_set_0("00000000-0000-8000-8000-000000000000")]
#[case::data_set_1("ffffffff-ffff-8fff-bfff-ffffffffffff")]
#[case::data_set_2("01910577-4898-8c47-966e-68d127dde2ac")]
fn testUuidV8OK(#[case] uuid: &str) {
    assert!(matches("uuid", Requirement::UUID_V8, uuid));
}

#[rstest]
#[case::data_set_0("")]
#[case::data_set_1("foo")]
#[case::data_set_2("15baaab2-f310-11d2-9ecf-53afc49918d1")]
#[case::data_set_3("acd44dc8-d2cc-326c-9e3a-80a3305a25e8")]
#[case::data_set_4("7fc2705f-a8a4-5b31-99a8-890686d64189")]
#[case::data_set_5("1ecbc991-3552-6920-998e-efad54178a98")]
fn testUuidV8KO(#[case] uuid: &str) {
    assert!(!matches("uuid", Requirement::UUID_V8, uuid));
}
