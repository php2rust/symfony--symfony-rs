//! Port of Symfony\Component\Uid\Tests\UuidTest.php.
//!
//! Upstream: symfony/uid Tests/UuidTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_uid::uuid::{self, Static};
use php2rs_rustfony_uid::{AbstractUid, Error, Ulid, Uuid, UuidClass};
use rstest::rstest;

const A_UUID_V1: &str = "d9e7a184-5d5b-11ea-a62a-3499710062d0";
const A_UUID_V4: &str = "d6b3345b-2905-4048-a83c-b5988e765d98";
const A_UUID_V7: &str = "017f22e2-79b0-7cc3-98c4-dc0c0c07398f";

/// Tests\Fixtures\CustomUuid.
const CUSTOM_UUID: &str = "Symfony\\Component\\Uid\\Tests\\Fixtures\\CustomUuid";

fn of(class: UuidClass, uuid: &str) -> Uuid {
    Uuid::new_of(class, Some(uuid)).unwrap_or_else(|e| panic!("{e:?}"))
}

fn from_string(uuid: &[u8]) -> Uuid {
    Uuid::from_string(uuid).unwrap_or_else(|e| panic!("{e:?}"))
}

fn date(format: &str, value: &str) -> DateTimeImmutable {
    DateTimeImmutable::create_from_format(format, value, None).unwrap_or_else(|e| panic!("{e:?}"))
}

fn date_new(value: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(value, None).unwrap_or_else(|e| panic!("{e:?}"))
}

fn date_time(uuid: &Uuid) -> DateTimeImmutable {
    uuid.get_date_time()
        .unwrap_or_else(|| panic!("{} has no getDateTime()", uuid.class().name()))
        .unwrap_or_else(|e| panic!("{e:?}"))
}

fn assert_invalid(result: Result<Uuid, Error>, message: &str) {
    match result {
        Err(e) => {
            assert!(e.is_a("Symfony\\Component\\Uid\\Exception\\InvalidArgumentException"));
            assert_eq!(message, e.message());
        }
        Ok(uuid) => panic!("expected InvalidArgumentException, got {uuid:?}"),
    }
}

#[rstest]
#[case::this_is_not_a_uuid("this is not a uuid")]
#[case::thirty_six_characters("these are just thirty-six characters")]
fn testConstructorWithInvalidUuid(#[case] uuid: &str) {
    assert_invalid(Uuid::from_string(uuid.as_bytes()), "Invalid UUID.");
}

#[test]
fn testInvalidUuidContainsInvalidValue() {
    let invalid = "this is not a uuid";
    let e = Uuid::from_string(invalid.as_bytes())
        .err()
        .unwrap_or_else(|| panic!("no exception"));
    assert_eq!("Invalid UUID.", e.message());
    assert_eq!(Some(invalid.as_bytes()), e.invalid_value());
}

#[rstest]
#[case::v1("8dac64d3-937a-1e7c-fa1d-d5d6c06a61f5")]
#[case::v3("8dac64d3-937a-3e7c-fa1d-d5d6c06a61f5")]
#[case::v4("8dac64d3-937a-4e7c-fa1d-d5d6c06a61f5")]
#[case::v5("8dac64d3-937a-5e7c-fa1d-d5d6c06a61f5")]
#[case::v6("8dac64d3-937a-6e7c-fa1d-d5d6c06a61f5")]
#[case::v7("8dac64d3-937a-7e7c-fa1d-d5d6c06a61f5")]
#[case::v8("8dac64d3-937a-8e7c-fa1d-d5d6c06a61f5")]
fn testInvalidVariant(#[case] uuid: &str) {
    let uuid = Uuid::new(uuid, false).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(!Uuid::is_valid(uuid.uid().as_bytes(), uuid::FORMAT_ALL));

    let text = uuid.to_string();
    let version = &text[14..15];
    let class = match version {
        "1" => UuidClass::V1,
        "3" => UuidClass::V3,
        "4" => UuidClass::V4,
        "5" => UuidClass::V5,
        "6" => UuidClass::V6,
        "7" => UuidClass::V7,
        _ => UuidClass::V8,
    };
    assert_invalid(
        Uuid::new_of(class, Some(&text)),
        &format!("Invalid UUIDv{version}."),
    );
}

#[test]
fn testConstructorWithValidUuid() {
    let uuid = of(UuidClass::V4, A_UUID_V4);

    assert_eq!(A_UUID_V4, uuid.to_string());
    // json_encode() of a JsonSerializable: the string, quoted
    assert_eq!(
        format!("\"{A_UUID_V4}\""),
        format!("\"{}\"", uuid.to_string())
    );
}

#[test]
fn testV1() {
    let uuid = Uuid::v1();
    assert_eq!(UuidClass::V1, uuid.class());

    let uuid = of(UuidClass::V1, A_UUID_V1);
    assert_eq!(date("U.u", "1583245966.746458"), date_time(&uuid));
    assert_eq!(Some("3499710062d0"), uuid.get_node());
}

#[test]
fn testV1IsLowerCase() {
    let uuid = Uuid::new_of(UuidClass::V1, None).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(uuid.to_string().to_lowercase(), uuid.to_string());

    let uuid = of(UuidClass::V1, "D9E7A184-5D5B-11EA-A62A-3499710062D0");
    assert_eq!(uuid.to_string().to_lowercase(), uuid.to_string());
}

#[test]
fn testV3() {
    let uuid = Uuid::v3(&of(UuidClass::V4, A_UUID_V4), b"the name");

    assert_eq!(UuidClass::V3, uuid.class());
    assert_eq!("8dac64d3-937a-3e7c-aa1d-d5d6c06a61f5", uuid.to_string());
}

#[test]
fn testV4() {
    assert_eq!(UuidClass::V4, Uuid::v4().class());
}

#[test]
fn testV5() {
    let uuid = Uuid::v5(
        &of(UuidClass::V4, "ec07aa88-f84e-47b9-a581-1c6b30a2f484"),
        b"the name",
    );

    assert_eq!(UuidClass::V5, uuid.class());
    assert_eq!("851def0c-b9c7-55aa-a991-130e769ec0a9", uuid.to_string());
}

#[test]
fn testV6() {
    let uuid = Uuid::v6().unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(UuidClass::V6, uuid.class());

    let text = format!("{}6{}", &A_UUID_V1[..14], &A_UUID_V1[15..]);
    let uuid = of(UuidClass::V6, &text);
    assert_eq!(date("U.u", "85916308548.278321"), date_time(&uuid));
    assert_eq!(Some("3499710062d0"), uuid.get_node());
}

/// The multicast bit is set on nodes that are not a MAC address.
#[test]
fn testV1AndV6DoNotUseTheMacAddress() {
    let v6 = Uuid::v6().unwrap_or_else(|e| panic!("{e:?}"));
    for uuid in [Uuid::v1(), v6] {
        let node = uuid.get_node().unwrap_or_default();
        assert_eq!(1, u8::from_str_radix(&node[1..2], 16).unwrap_or(0) & 1);
    }
}

fn generate_v6() -> String {
    Uuid::generate_v6(None, None).unwrap_or_else(|e| panic!("{e:?}"))
}

/// `#[Group('time-sensitive')]`: `ClockMock` fixes the clock.
#[test]
fn testV1AndV6ReadTheClock() {
    let _clock = php2rs_compatibility_tools::value::clock::mock_at(1_776_072_600.123_456);

    assert_eq!("1776072600.123456", date_time(&Uuid::v1()).format("U.u"));
    // PHP's test sees the same microsecond: the next UUID is 100 ns later
    let v6 = from_string(generate_v6().as_bytes());
    assert_eq!("1776072600.123456", date_time(&v6).format("U.u"));
}

#[test]
fn testV6IsMonotonic() {
    let _clock = php2rs_compatibility_tools::value::clock::mock_at(
        php2rs_compatibility_tools::value::clock::microtime(),
    );
    let mut prev = generate_v6();

    for _ in 0..100 {
        let uuid = generate_v6();
        assert!(uuid > prev, "{uuid} > {prev}");
        prev = uuid;
    }

    php2rs_compatibility_tools::value::clock::usleep(-1000);
    let uuid = generate_v6();
    assert!(uuid > prev, "{uuid} > {prev}");
}

#[test]
fn testV7() {
    let uuid = from_string(A_UUID_V7.as_bytes());
    assert_eq!(UuidClass::V7, uuid.class());
    assert_eq!("1645557742", date_time(&uuid).format("U"));

    let generate = || Uuid::generate_v7(None).unwrap_or_else(|e| panic!("{e:?}"));
    let mut prev = generate();
    let mut now = String::new();
    let mut last = prev.clone();
    for _ in 0..25 {
        last = generate();
        now = date(
            "U",
            &php2rs_compatibility_tools::value::clock::time().to_string(),
        )
        .format("Y-m-d H:i");
        assert!(last > prev, "{last} > {prev}");
        prev = last.clone();
    }

    assert!(Uuid::is_valid(last.as_bytes(), uuid::FORMAT_ALL));
    let uuid = from_string(last.as_bytes());
    assert_eq!(UuidClass::V7, uuid.class());
    assert_eq!(now, date_time(&uuid).format("Y-m-d H:i"));
}

/// `#[RunInSeparateProcess]`: a thread has its own generator state.
#[test]
fn testV7GenerateWithTimestampOverflow() {
    std::thread::spawn(|| {
        let time = date("U.u", "281474976710.655000");
        let generated = Uuid::generate_v7(Some(&time)).unwrap_or_else(|e| panic!("{e:?}"));

        let uuid = from_string(generated.as_bytes());
        assert_eq!(UuidClass::V7, uuid.class());
        assert_eq!("281474976710655", date_time(&uuid).format("Uv"));

        let error = Uuid::generate_v7(Some(&date("U.u", "281474976710.656000")))
            .err()
            .unwrap_or_else(|| panic!("no exception"));
        assert_eq!("The timestamp must fit in 48 bits.", error.message());
    })
    .join()
    .unwrap_or_else(|e| std::panic::resume_unwind(e));
}

/// `#[Group('time-sensitive')]`: `ClockMock` fixes the clock.
#[test]
fn testV7IsMonotonicWhenTheClockGoesBackwards() {
    let _clock = php2rs_compatibility_tools::value::clock::mock_at(
        php2rs_compatibility_tools::value::clock::microtime(),
    );
    let generate = || Uuid::generate_v7(None).unwrap_or_else(|e| panic!("{e:?}"));
    let mut prev = generate();

    for _ in 0..3 {
        php2rs_compatibility_tools::value::clock::usleep(-500);
        let uuid = generate();
        assert!(uuid > prev, "{uuid} > {prev}");
        prev = uuid;
    }
}

#[test]
fn testBinary() {
    let uuid = of(UuidClass::V4, A_UUID_V4);
    let uuid = from_string(&uuid.to_binary());

    assert_eq!(UuidClass::V4, uuid.class());
    assert_eq!(A_UUID_V4, uuid.to_string());
}

#[test]
fn testHex() {
    assert_eq!(
        "0xd6b3345b29054048a83cb5988e765d98",
        of(UuidClass::V4, A_UUID_V4).to_hex()
    );
}

#[test]
#[expect(clippy::similar_names, reason = "the upstream test's names")]
fn testFromUlid() {
    let ulid = Ulid::new(None).unwrap_or_else(|e| panic!("{e:?}"));
    let uuid = from_string(ulid.uid().as_bytes());

    assert_eq!(ulid.to_string(), uuid.to_base32());
    assert_eq!(uuid.to_string(), uuid.to_rfc4122());
    assert!(uuid.equals(Some(&from_string(ulid.uid().as_bytes()))));
}

#[test]
fn testBase58() {
    let uuid = Uuid::new_of(UuidClass::Nil, None).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!("1111111111111111111111", uuid.to_base58());

    let uuid = from_string(&[0xff; 16]);
    assert_eq!("YcVfxkQb6JRzqk5kF2tNLv", uuid.to_base58());
    assert!(uuid.equals(Some(&from_string(b"YcVfxkQb6JRzqk5kF2tNLv"))));
}

#[test]
fn testIsValid() {
    let v4 = Static::Class(UuidClass::V4);
    assert!(!Uuid::is_valid(b"not a uuid", uuid::FORMAT_RFC_4122));
    assert!(Uuid::is_valid(A_UUID_V4.as_bytes(), uuid::FORMAT_RFC_4122));
    assert!(!Uuid::is_valid_as(
        v4,
        A_UUID_V1.as_bytes(),
        uuid::FORMAT_RFC_4122
    ));
    assert!(Uuid::is_valid_as(
        v4,
        A_UUID_V4.as_bytes(),
        uuid::FORMAT_RFC_4122
    ));
}

fn formats_of(uid: &dyn AbstractUid) -> [(&'static str, Vec<u8>); 4] {
    [
        ("base32", uid.to_base32().into_bytes()),
        ("base58", uid.to_base58().into_bytes()),
        ("binary", uid.to_binary()),
        ("rfc4122", uid.to_rfc4122().into_bytes()),
    ]
}

#[rstest]
#[case::base_32(uuid::FORMAT_BASE_32, [true, false, false, false])]
#[case::base_58(uuid::FORMAT_BASE_58, [false, true, false, false])]
#[case::binary(uuid::FORMAT_BINARY, [false, false, true, false])]
#[case::rfc_4122(uuid::FORMAT_RFC_4122, [false, false, false, true])]
#[case::rfc_9562(uuid::FORMAT_RFC_9562, [false, false, false, true])]
#[case::all(uuid::FORMAT_ALL, [true, true, true, true])]
fn testIsValidWithVariousFormat(#[case] format: i64, #[case] expected: [bool; 4]) {
    let uuid = Uuid::v4();
    let valid = formats_of(&uuid).map(|(name, value)| (name, Uuid::is_valid(&value, format)));

    assert_eq!(
        [
            ("base32", expected[0]),
            ("base58", expected[1]),
            ("binary", expected[2]),
            ("rfc4122", expected[3])
        ],
        valid
    );
    assert!(
        !Uuid::is_valid(b"30J7CNpDMfXPZrCsn4Cgey", uuid::FORMAT_BASE_58),
        "Fake base-58 string with the \"O\" forbidden char is not valid"
    );
}

#[rstest]
#[case::uuid(Static::Class(UuidClass::Uuid), true)]
#[case::nil_uuid(Static::Class(UuidClass::Nil), true)]
#[case::uuid_v1(Static::Class(UuidClass::V1), false)]
#[case::uuid_v4(Static::Class(UuidClass::V4), false)]
fn testIsValidWithNilUuid(#[case] class: Static<'static>, #[case] expected: bool) {
    assert_eq!(
        expected,
        Uuid::is_valid_as(
            class,
            b"00000000-0000-0000-0000-000000000000",
            uuid::FORMAT_RFC_4122
        )
    );
}

#[rstest]
#[case::lower(
    Static::Class(UuidClass::Uuid),
    "ffffffff-ffff-ffff-ffff-ffffffffffff",
    true
)]
#[case::upper(
    Static::Class(UuidClass::Uuid),
    "FFFFFFFF-FFFF-FFFF-FFFF-FFFFFFFFFFFF",
    true
)]
#[case::mixed(
    Static::Class(UuidClass::Uuid),
    "fFFFFFFF-ffff-FFFF-FFFF-FFFFffFFFFFF",
    true
)]
#[case::uuid_v5(
    Static::Class(UuidClass::V5),
    "ffffffff-ffff-ffff-ffff-ffffffffffff",
    false
)]
#[case::uuid_v6(
    Static::Class(UuidClass::V6),
    "ffffffff-ffff-ffff-ffff-ffffffffffff",
    false
)]
fn testIsValidWithMaxUuid(
    #[case] class: Static<'static>,
    #[case] uuid: &str,
    #[case] expected: bool,
) {
    assert_eq!(
        expected,
        Uuid::is_valid_as(class, uuid.as_bytes(), uuid::FORMAT_RFC_4122)
    );
}

#[test]
#[expect(clippy::similar_names, reason = "the upstream test's names")]
fn testCompareWithUlid() {
    let uuid = of(UuidClass::V4, A_UUID_V4);
    let ulid = Ulid::new(Some(b"01EW2RYKDCT2SAK454KBR2QG08")).unwrap_or_else(|e| panic!("{e:?}"));

    assert!(uuid.compare(&ulid) > 0);
    assert!(ulid.compare(&uuid) < 0);
}

#[test]
fn testEquals() {
    let uuid1 = of(UuidClass::V1, A_UUID_V1);
    let uuid2 = of(UuidClass::V4, A_UUID_V4);

    assert!(uuid1.equals(Some(&uuid1)));
    assert!(!uuid1.equals(Some(&uuid2)));
}

/// null, the two strings and a stdClass are no `AbstractUid`.
#[rstest]
#[case::null()]
#[case::uuid_v1_string()]
#[case::uuid_v4_string()]
#[case::std_class()]
fn testEqualsAgainstOtherType() {
    assert!(!of(UuidClass::V4, A_UUID_V4).equals(None));
}

#[test]
fn testHashable() {
    let uuid1 = of(UuidClass::V4, A_UUID_V4);
    let uuid2 = of(UuidClass::V4, A_UUID_V4);

    assert_eq!(uuid1.hash(), uuid2.hash());
}

/// Ds\Set keys objects by `hash()` and `equals()`; a `HashSet` keys
/// them by `Hash` and `Eq`, which read the same text.
#[test]
fn testDsCompatibility() {
    let uuid1 = of(UuidClass::V4, A_UUID_V4);
    let uuid2 = of(UuidClass::V4, A_UUID_V4);

    let mut set = std::collections::HashSet::new();
    set.insert(uuid1.clone());
    set.insert(uuid2.clone());

    assert!(set.contains(&uuid1));
    assert!(set.contains(&uuid2));
    assert_eq!(1, set.len());
}

#[test]
fn testCompare() {
    let new = |s: &str| Uuid::new(s, false).unwrap_or_else(|e| panic!("{e:?}"));
    let b = new("00000000-0000-0000-0000-00000000000b");
    let a = new("00000000-0000-0000-0000-00000000000a");
    let d = new("00000000-0000-0000-0000-00000000000d");
    let c = new("00000000-0000-0000-0000-00000000000c");
    let mut uuids = vec![b.clone(), a.clone(), d.clone(), c.clone()];
    let sorted = vec![a, b, c, d];

    assert_ne!(sorted, uuids);
    uuids.sort_by(|x, y| x.compare(y).cmp(&0));
    assert_eq!(sorted, uuids);
}

#[rstest]
#[case::rfc4122("00000000-0000-0000-0000-000000000000")]
#[case::base58("1111111111111111111111")]
#[case::base32("00000000000000000000000000")]
fn testNilUuid(#[case] uuid: &str) {
    let uuid = from_string(uuid.as_bytes());

    assert_eq!(UuidClass::Nil, uuid.class());
    assert_eq!("00000000-0000-0000-0000-000000000000", uuid.to_string());
}

#[test]
fn testNewNilUuid() {
    let uuid = Uuid::new_of(UuidClass::Nil, None).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!("00000000-0000-0000-0000-000000000000", uuid.to_string());
}

#[rstest]
#[case::rfc4122("ffffffff-ffff-ffff-ffff-ffffffffffff")]
#[case::base32("7zzzzzzzzzzzzzzzzzzzzzzzzz")]
fn testMaxUuid(#[case] uuid: &str) {
    let uuid = from_string(uuid.as_bytes());

    assert_eq!(UuidClass::Max, uuid.class());
    assert_eq!("ffffffff-ffff-ffff-ffff-ffffffffffff", uuid.to_string());
}

#[test]
fn testNewMaxUuid() {
    let uuid = Uuid::new_of(UuidClass::Max, None).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!("ffffffff-ffff-ffff-ffff-ffffffffffff", uuid.to_string());
}

const BINARY: &[u8] = b"\x01\x77\x05\x8F\x4D\xAC\xD0\xB2\xA9\x90\xA4\x9A\xF0\x2B\xC0\x08";
const UUID: Static<'static> = Static::Class(UuidClass::Uuid);

#[test]
fn testFromBinary() {
    assert_eq!(
        Uuid::from_string(BINARY).ok(),
        Uuid::from_binary(UUID, BINARY).ok()
    );
}

#[rstest]
#[case::base32(b"01EW2RYKDCT2SAK454KBR2QG08")]
#[case::base58(b"1BVXue8CnY8ogucrHX3TeF")]
#[case::rfc4122(b"0177058f-4dac-d0b2-a990-a49af02bc008")]
fn testFromBinaryInvalidFormat(#[case] uid: &[u8]) {
    assert_invalid(Uuid::from_binary(UUID, uid), "Invalid binary uid provided.");
}

#[test]
fn testInvalidBinaryUidContainsInvalidValue() {
    let invalid = b"01EW2RYKDCT2SAK454KBR2QG08";
    let e = Uuid::from_binary(UUID, invalid)
        .err()
        .unwrap_or_else(|| panic!("no exception"));
    assert_eq!("Invalid binary uid provided.", e.message());
    assert_eq!(Some(invalid.as_slice()), e.invalid_value());
}

#[test]
fn testFromBase58() {
    let v1 = Static::Class(UuidClass::V1);
    assert_eq!(
        Uuid::from_string_as(v1, b"94fSqj9oxGtsNbkfQNntwx").ok(),
        Uuid::from_base58(v1, b"94fSqj9oxGtsNbkfQNntwx").ok()
    );
}

#[rstest]
#[case::binary(b"\x41\x4C\x08\x92\x57\x1B\x11\xEB\xBF\x70\x93\xF9\xB0\x82\x2C\x57")]
#[case::base32(b"219G494NRV27NVYW4KZ6R84B2Q")]
#[case::rfc4122(b"414c0892-571b-11eb-bf70-93f9b0822c57")]
fn testFromBase58InvalidFormat(#[case] uid: &[u8]) {
    assert_invalid(
        Uuid::from_base58(UUID, uid),
        "Invalid base-58 uid provided.",
    );
}

#[test]
fn testFromBase32() {
    let v5 = Static::Class(UuidClass::V5);
    assert_eq!(
        Uuid::from_string_as(v5, b"2VN0S74HBDBB0AQRXAHFVG35KK").ok(),
        Uuid::from_base32(v5, b"2VN0S74HBDBB0AQRXAHFVG35KK").ok()
    );
}

#[rstest]
#[case::binary(b"\x5B\xA8\x32\x72\x45\x6D\x5A\xC0\xAB\xE3\xAA\x8B\xF7\x01\x96\x73")]
#[case::base58(b"CKTRYycTes6WAqSQJsTDaz")]
#[case::rfc4122(b"5ba83272-456d-5ac0-abe3-aa8bf7019673")]
fn testFromBase32InvalidFormat(#[case] uid: &[u8]) {
    assert_invalid(
        Uuid::from_base32(UUID, uid),
        "Invalid base-32 uid provided.",
    );
}

#[test]
fn testFromRfc4122() {
    let v6 = Static::Class(UuidClass::V6);
    assert_eq!(
        Uuid::from_string_as(v6, b"1eb571b4-14c0-6893-bf70-2d4c83cf755a").ok(),
        Uuid::from_rfc4122(v6, b"1eb571b4-14c0-6893-bf70-2d4c83cf755a").ok()
    );
}

#[rstest]
#[case::binary(b"\x1E\xB5\x71\xB4\x14\xC0\x68\x93\xBF\x70\x2D\x4C\x83\xCF\x75\x5A")]
#[case::base32(b"0YPNRV8560D29VYW1D9J1WYXAT")]
#[case::base58(b"4nwTLZ2TdMtTVDE5AwVjaR")]
fn testFromRfc4122InvalidFormat(#[case] uid: &[u8]) {
    assert_invalid(
        Uuid::from_rfc4122(UUID, uid),
        "Invalid RFC4122 uid provided.",
    );
}

#[test]
fn testFromStringOnExtendedClassReturnsStatic() {
    let uuid = Uuid::from_string_as(Static::Subclass(CUSTOM_UUID), A_UUID_V4.as_bytes())
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert!(uuid.instance_of(CUSTOM_UUID));
}

#[rstest]
#[case::far_future(
    "ffffffff-ffff-1fff-a456-426655440000",
    date("U.u", "103072857660.684697")
)]
#[case::one_microsecond("1381400a-1dd2-11b2-a456-426655440000", date("U.u", "0.000001"))]
#[case::epoch_plus_100ns("13814001-1dd2-11b2-a456-426655440000", date_new("@0"))]
#[case::epoch("13814000-1dd2-11b2-a456-426655440000", date_new("@0"))]
#[case::epoch_minus_100ns("13813fff-1dd2-11b2-a456-426655440000", date_new("@0"))]
#[case::minus_one_microsecond(
    "13813ff6-1dd2-11b2-a456-426655440000",
    date_new("1969-12-31 23:59:59.999999 UTC")
)]
#[case::minus_one_microsecond_100ns(
    "13813ff5-1dd2-11b2-a456-426655440000",
    date_new("1969-12-31 23:59:59.999999 UTC")
)]
#[case::minus_one_and_a_half_seconds(
    "129c5e40-1dd2-11b2-a456-426655440000",
    date_new("1969-12-31 23:59:58.500000 UTC")
)]
#[case::gregorian_half_second(
    "004c4b40-0000-1000-a456-426655440000",
    date_new("1582-10-15 00:00:00.500000 UTC")
)]
#[case::gregorian("00000000-0000-1000-a456-426655440000", date_new("@-12219292800"))]
fn testGetDateTime(#[case] uuid: &str, #[case] expected: DateTimeImmutable) {
    assert_eq!(expected, date_time(&of(UuidClass::V1, uuid)));
}

#[rstest]
#[case::v1_minus_one_microsecond(
    UuidClass::V1,
    "1969-12-31 23:59:59.999999 UTC",
    "13813ff6-1dd2-11b2-a456-426655440000"
)]
#[case::v1_minus_one_and_a_half_seconds(
    UuidClass::V1,
    "1969-12-31 23:59:58.500000 UTC",
    "129c5e40-1dd2-11b2-a456-426655440000"
)]
#[case::v1_gregorian(
    UuidClass::V1,
    "1582-10-15 00:00:00.500000 UTC",
    "004c4b40-0000-1000-a456-426655440000"
)]
#[case::v6_minus_one_and_a_half_seconds(
    UuidClass::V6,
    "1969-12-31 23:59:58.500000 UTC",
    "1b21dd21-29c5-6e40-a456-426655440000"
)]
fn testGenerateBeforeUnixEpoch(
    #[case] class: UuidClass,
    #[case] time: &str,
    #[case] expected: &str,
) {
    let node = of(UuidClass::V1, "00000000-0000-1000-a456-426655440000");
    let time = date_new(time);
    let generated = if class == UuidClass::V1 {
        Uuid::generate_v1(Some(&time), Some(&node))
    } else {
        Uuid::generate_v6(Some(&time), Some(&node))
    };

    assert_eq!(Some(expected.to_owned()), generated.ok());
}

#[test]
fn testFromStringBase58Padding() {
    assert!(from_string(b"111111111u9QRyVM94rdmZ").instance_of("Symfony\\Component\\Uid\\Uuid"));
}

#[test]
fn testV1ToV6() {
    let v1 = of(UuidClass::V1, "8189d3de-9670-11ee-b9d1-0242ac120002");
    let v6 = v1.to_v6().unwrap_or_else(|| panic!("no toV6()"));

    assert_eq!(date_time(&v1), date_time(&v6));
    assert_eq!(v1.get_node(), v6.get_node());
    assert_eq!(Some(v6), v1.to_v6());
}

#[test]
fn testV1ToV7BeforeUnixEpochThrows() {
    // Timestamp is 1969-01-01 00:00:00.0000000
    let v1 = of(UuidClass::V1, "9aba8000-ff00-11b0-b3db-3b3fc83afdfc");
    assert_invalid(
        v1.to_v7().unwrap_or_else(|| panic!("no toV7()")),
        "Cannot convert UUID to v7: its timestamp is before the Unix epoch.",
    );
}

fn to_v7(uuid: &Uuid) -> Uuid {
    uuid.to_v7()
        .unwrap_or_else(|| panic!("no toV7()"))
        .unwrap_or_else(|e| panic!("{e:?}"))
}

fn last_byte(uuid: &Uuid) -> i64 {
    i64::from_str_radix(&uuid.uid()[34..], 16).unwrap_or(-1)
}

fn v1_to_v7(uuid: &str, later: &str) {
    let v1 = of(UuidClass::V1, uuid);
    let later = of(UuidClass::V1, later);
    let v7 = to_v7(&v1);
    let later_v7 = to_v7(&later);

    assert_eq!(date_time(&v1).format("Uv"), date_time(&v7).format("Uv"));
    assert_eq!(v7, to_v7(&v1));
    assert_ne!(v7, later_v7);
    assert_eq!(last_byte(&v7) + 1, last_byte(&later_v7));
}

#[test]
fn testV1ToV7() {
    v1_to_v7(
        "eb248d80-ea4f-11ec-9d2a-839425e6fb88",
        "eb248d81-ea4f-11ec-9d2a-839425e6fb88",
    );
}

#[test]
fn testV1ToV7WhenExtraTimeEntropyOverflows() {
    v1_to_v7(
        "10e7718f-2d4f-11be-bfed-cdd35907e584",
        "10e77190-2d4f-11be-bfed-cdd35907e584",
    );
}

#[test]
fn testToString() {
    let uuid = of(UuidClass::V4, "a45a8538-77a9-4335-bd30-236f59b81b81");
    assert_eq!("a45a8538-77a9-4335-bd30-236f59b81b81", uuid.to_string());
}

#[rstest]
#[case::one("1645557742.000001")]
#[case::middle("1645557742.123456")]
#[case::last("1645557742.999999")]
fn testV7MicrosecondPrecision(#[case] time: &str) {
    let generated = Uuid::generate_v7(Some(&date("U.u", time))).unwrap_or_else(|e| panic!("{e:?}"));
    let uuid = Uuid::from_string_as(Static::Class(UuidClass::V7), generated.as_bytes())
        .unwrap_or_else(|e| panic!("{e:?}"));

    assert_eq!(time, date_time(&uuid).format("U.u"));
}

#[test]
fn testUuidV7Boundaries() {
    let time = date_new("2022-02-22 19:22:22.000 UTC");
    let [min, max] = Uuid::create_v7_boundaries(Some(&time)).unwrap_or_else(|e| panic!("{e:?}"));

    assert_eq!("017f22e2-79b0-7000-8000-000000000000", min.to_string());
    assert_eq!("017f22e2-79b0-7fff-bfff-ffffffffffff", max.to_string());

    let inside = Uuid::generate_v7(Some(&time)).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(min.uid() < inside.as_str());
    assert!(max.uid() > inside.as_str());
    assert_eq!(time.format("Uv"), date_time(&min).format("Uv"));
}

#[test]
fn testUuidV6Boundaries() {
    let time = date_new("2026-04-13 09:30:00.123456 UTC");
    let [min, max] = Uuid::create_v6_boundaries(Some(&time)).unwrap_or_else(|e| panic!("{e:?}"));

    assert_eq!("1f1371b5-7c2f-6280-8000-000000000000", min.to_string());
    assert_eq!("1f1371b5-7c2f-6280-bfff-ffffffffffff", max.to_string());

    let inside = Uuid::generate_v6(Some(&time), None).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(min.uid() < inside.as_str());
    assert!(max.uid() > inside.as_str());
    assert_eq!(time.format("Uv"), date_time(&min).format("Uv"));
}

#[test]
fn testUuidV6BoundariesDefaultToNow() {
    let _clock = php2rs_compatibility_tools::value::clock::mock_at(1_776_072_600.123_456);

    let [min, max] = Uuid::create_v6_boundaries(None).unwrap_or_else(|e| panic!("{e:?}"));

    assert_eq!("1f1371b5-7c2f-6280-8000-000000000000", min.to_string());
    assert_eq!("1f1371b5-7c2f-6280-bfff-ffffffffffff", max.to_string());
}

#[test]
fn testCreateBoundariesLeavesTheGeneratorClockAlone() {
    Uuid::create_v7_boundaries(Some(&date_new("@4102444800"))).unwrap_or_else(|e| panic!("{e:?}"));

    let uuid = Uuid::v7().unwrap_or_else(|e| panic!("{e:?}"));
    let time: i64 = date_time(&uuid).format("U").parse().unwrap_or(i64::MAX);
    assert!(time < php2rs_compatibility_tools::value::clock::time() + 86_400);
}

#[test]
fn testTimeOrderedUids() {
    let ordered = "Symfony\\Component\\Uid\\TimeOrderedUidInterface";
    let v6 = Uuid::v6().unwrap_or_else(|e| panic!("{e:?}"));
    let v7 = Uuid::v7().unwrap_or_else(|e| panic!("{e:?}"));
    assert!(v6.instance_of(ordered));
    assert!(v7.instance_of(ordered));

    let v1 = Uuid::v1();
    assert!(v1.instance_of("Symfony\\Component\\Uid\\TimeBasedUidInterface"));
    assert!(!v1.instance_of(ordered));
}

#[test]
fn testGenerateAtTheLargestTimestamp() {
    let node = of(UuidClass::V1, "00000000-0000-1000-a456-426655440000");
    let time = date("U.u", "103072857660.684697");

    assert_eq!(
        Some("fffffffa-ffff-1fff-a456-426655440000".to_owned()),
        Uuid::generate_v1(Some(&time), Some(&node)).ok()
    );
    assert_eq!(
        Some("ffffffff-ffff-6ffa-a456-426655440000".to_owned()),
        Uuid::generate_v6(Some(&time), Some(&node)).ok()
    );
}

#[rstest]
#[case::one_microsecond_later("103072857660.684698")]
#[case::year_6000("127174492800.000000")]
#[case::past_the_integers("922337203686.000000")]
fn testGenerateAfterTheLargestTimestamp(#[case] time: &str) {
    let node = of(UuidClass::V1, "00000000-0000-1000-a456-426655440000");
    let time = date("U.u", time);

    for generated in [
        Uuid::generate_v1(Some(&time), Some(&node)),
        Uuid::generate_v6(Some(&time), Some(&node)),
    ] {
        let error = generated.expect_err("accepted a date after the largest timestamp");
        assert_eq!(
            "The given UUID date cannot be later than 5236-03-31 21:21:00.684697 UTC.",
            error.message()
        );
    }
}
