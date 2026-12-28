//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\Tests\TtlvTest.php.
//!
//! A Rust error holds no arguments of the calls, so there is no trace to
//! redact. The largest and the smallest numbers are the same on every
//! computer, because `i64` holds them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management Tests/TtlvTest.php

use php2rs_compatibility_tools::value::url::hex2bin;
use php2rs_rustfony_kmip_key_management::kmip::ttlv::{self, Number};
use php2rs_rustfony_kmip_key_management::kmip::{Item, ProtocolVersion};
use rstest::rstest;
use symfony_key_management::exception::RUNTIME;

use crate::support::{assert_throws, assert_throws_message, hex};

const TAG_BATCH_COUNT: u32 = 0x42_000d;
const TAG_SAMPLE_ITEM: u32 = 0x42_0020;
const TAG_RESPONSE_MESSAGE: u32 = 0x42_007b;
const TAG_USERNAME: u32 = 0x42_0099;
const TAG_DATA: u32 = 0x42_00c2;
const TAG_VENDOR_DEFINED_TEST_FIELD: u32 = 0x54_0001;

fn bin(text: &str) -> Vec<u8> {
    hex2bin(text.as_bytes()).unwrap()
}

/// The first item of encoded items, in version 1.4.
#[track_caller]
fn first(data: &[u8]) -> Item {
    ttlv::items(data, ProtocolVersion::Version14)
        .unwrap()
        .remove(0)
}

#[test]
fn testTextAndBinaryPayloadKeepNonzeroPadding() {
    assert_eq!(
        vec![Item::new(TAG_USERNAME, ttlv::TEXT, "abc")],
        ttlv::items(
            &bin("4200990700000003616263ffffffff00"),
            ProtocolVersion::Version14
        )
        .unwrap()
    );
    let item = first(&bin("4200c20800000003000102ffffffff00"));
    assert_eq!(
        b"\0\x01\x02",
        ttlv::require_type(&item, TAG_DATA, ttlv::BYTES).unwrap()
    );
    let item = first(&bin("4200200500000004000000ffffffff00"));
    assert_eq!(
        255,
        ttlv::number(&item, TAG_SAMPLE_ITEM, ttlv::ENUMERATION).unwrap()
    );
    assert_eq!(
        "4200c208000000030001020000000000",
        hex(&ttlv::bytes(TAG_DATA, b"\0\x01\x02").unwrap())
    );
}

#[test]
fn testTextRequiresUtf8ButBytesAllowArbitraryData() {
    let item = first(&ttlv::bytes(TAG_SAMPLE_ITEM, b"\xFF").unwrap());
    assert_eq!(
        b"\xFF",
        ttlv::require_type(&item, TAG_SAMPLE_ITEM, ttlv::BYTES).unwrap()
    );
    assert_throws(RUNTIME, ttlv::text(TAG_SAMPLE_ITEM, b"\xFF"));
    let data = bin("4200200700000001ff00000000000000");
    assert_throws(RUNTIME, ttlv::items(&data, ProtocolVersion::Version14));
}

#[rstest]
#[case::integer_8(ttlv::INTEGER, "00000008", "42002002000000040000000800000000")]
#[case::long_integer(
    ttlv::LONG_INTEGER,
    "01b69b4ba5749200",
    "420020030000000801b69b4ba5749200"
)]
#[case::positive_big_integer(
    ttlv::BIG_INTEGER,
    "0000000003fd35eb6bc2df4618080000",
    "42002004000000100000000003fd35eb6bc2df4618080000"
)]
#[case::negative_big_integer(
    ttlv::BIG_INTEGER,
    "ffffffffffffffff",
    "4200200400000008ffffffffffffffff"
)]
#[case::big_integer_high_bit(
    ttlv::BIG_INTEGER,
    "0000000000000080",
    "42002004000000080000000000000080"
)]
#[case::enumeration_255(ttlv::ENUMERATION, "000000ff", "4200200500000004000000ff00000000")]
#[case::boolean_true(ttlv::BOOLEAN, "0000000000000001", "42002006000000080000000000000001")]
#[case::text_string(
    ttlv::TEXT,
    "48656c6c6f20576f726c64",
    "420020070000000b48656c6c6f20576f726c640000000000"
)]
#[case::byte_string(ttlv::BYTES, "010203", "42002008000000030102030000000000")]
#[case::date_time(
    ttlv::DATE_TIME,
    "0000000047da67f8",
    "42002009000000080000000047da67f8"
)]
#[case::interval(ttlv::INTERVAL, "000d2f00", "4200200a00000004000d2f0000000000")]
#[case::structure(
    ttlv::STRUCTURE,
    "4200040500000004000000fe000000004200050200000004000000ff00000000",
    "42002001000000204200040500000004000000fe000000004200050200000004000000ff00000000"
)]
fn testIndependentTtlvSpecExamples(#[case] kind: u8, #[case] value: &str, #[case] expected: &str) {
    let encoded = ttlv::encode(TAG_SAMPLE_ITEM, kind, &bin(value)).unwrap();
    assert_eq!(expected, hex(&encoded));
    assert_eq!(
        bin(value),
        ttlv::require_type(&first(&encoded), TAG_SAMPLE_ITEM, kind).unwrap()
    );
}

#[rstest]
#[case::one_second_and_one_microsecond_after_epoch(ProtocolVersion::Version20, "00000000000f4241")]
#[case::one_microsecond_before_epoch(ProtocolVersion::Version21, "ffffffffffffffff")]
fn testDateTimeExtendedUsesSignedMicroseconds(
    #[case] version: ProtocolVersion,
    #[case] value: &str,
) {
    let tag = TAG_VENDOR_DEFINED_TEST_FIELD;
    let encoded = ttlv::encode(tag, ttlv::DATE_TIME_EXTENDED, &bin(value)).unwrap();
    assert_eq!(format!("5400010b00000008{value}"), hex(&encoded));
    let items = ttlv::items(&encoded, version).unwrap();
    assert_eq!(
        bin(value),
        ttlv::require_type(&items[0], tag, ttlv::DATE_TIME_EXTENDED).unwrap()
    );
}

#[test]
fn testVersion14RejectsDateTimeExtendedButAcceptsLegacyDateTime() {
    let value = bin("0000000000000001");
    let legacy = ttlv::encode(TAG_SAMPLE_ITEM, ttlv::DATE_TIME, &value).unwrap();
    assert_eq!(value, first(&legacy).value);

    let extended = ttlv::encode(
        TAG_VENDOR_DEFINED_TEST_FIELD,
        ttlv::DATE_TIME_EXTENDED,
        &bin("00000000000f4241"),
    );
    let structure = ttlv::structure(TAG_SAMPLE_ITEM, &extended.unwrap()).unwrap();
    assert_throws(
        RUNTIME,
        ttlv::children(
            &first(&structure),
            TAG_SAMPLE_ITEM,
            ProtocolVersion::Version14,
        ),
    );
}

#[test]
fn testRejectsChildWhoseDeclaredLengthExceedsParentStructureBoundary() {
    let frame = bin("42007b010000000842007a010000000842000d02000000040000000100000000");
    let items = ttlv::items(&frame, ProtocolVersion::Version14).unwrap();
    assert_eq!(2, items.len());
    assert_throws(
        RUNTIME,
        ttlv::children(&items[0], TAG_RESPONSE_MESSAGE, ProtocolVersion::Version14),
    );
}

#[rstest]
#[case::partial_header("42009907000000")]
#[case::missing_value("42009907000000036162")]
#[case::missing_padding("4200990700000003616263")]
#[case::length_exceeds_frame("42009907ffffffff")]
#[case::zero_tail("4200990700000003616263000000000000000000")]
#[case::truncated_structure("42007b010000001042007a0100000008")]
#[case::zero_tag("0000000700000000")]
#[case::unknown_type("4200200c00000000")]
#[case::unaligned_structure("42002001000000016100000000000000")]
#[case::integer_with_long_length("42002002000000080000000100000000")]
#[case::enumeration_with_long_length("42002005000000080000000100000000")]
#[case::long_integer_with_short_length("42002003000000040000000100000000")]
#[case::boolean_with_invalid_value("42002006000000080000000000000002")]
#[case::date_time_with_short_length("42002009000000040000000100000000")]
#[case::interval_with_long_length("4200200a000000080000000100000000")]
#[case::date_time_extended_with_short_length("4200200b000000040000000100000000")]
fn testMalformedItemIsRejected(#[case] data: &str) {
    assert_throws(RUNTIME, ttlv::items(&bin(data), ProtocolVersion::Version20));
}

#[test]
fn testParserRejectsAnInvalidNumericItemLength() {
    let data = bin("42000d02000000080000000100000000");
    assert_throws(RUNTIME, ttlv::items(&data, ProtocolVersion::Version14));
}

#[test]
fn testNumericFieldRejectsAValueWithTheWrongLength() {
    let item = Item::new(TAG_BATCH_COUNT, ttlv::INTEGER, "\0\0\0");
    assert_throws_message(
        RUNTIME,
        "Invalid KMIP numeric field.",
        ttlv::number(&item, TAG_BATCH_COUNT, ttlv::INTEGER),
    );
}

#[test]
fn testNumberRejectsANonnumericTtlvType() {
    let item = Item::new(TAG_SAMPLE_ITEM, ttlv::TEXT, "value");
    assert_throws_message(
        RUNTIME,
        "Invalid KMIP numeric type.",
        ttlv::number(&item, TAG_SAMPLE_ITEM, ttlv::TEXT),
    );
}

#[test]
fn testIntegerUsesSignedTwoComplementWhileEnumerationAndIntervalAreUnsigned() {
    let number = |kind, value: Number<'_>| {
        let item = first(&ttlv::integer(TAG_SAMPLE_ITEM, value, kind).unwrap());
        (
            hex(&item.value),
            ttlv::number(&item, TAG_SAMPLE_ITEM, kind).unwrap(),
        )
    };
    assert_eq!(
        ("ffffffff".to_owned(), -1),
        number(ttlv::INTEGER, Number::Int(-1))
    );
    let smallest = i64::from(i32::MIN);
    assert_eq!(smallest, number(ttlv::INTEGER, Number::Int(smallest)).1);
    for kind in [ttlv::ENUMERATION, ttlv::INTERVAL] {
        assert_eq!(
            ("ffffffff".to_owned(), 4_294_967_295),
            number(kind, Number::Hex("0xFFFFFFFF"))
        );
    }
}

#[rstest]
#[case::signed_above_maximum(Number::Int(2_147_483_648), ttlv::INTEGER)]
#[case::signed_below_minimum(Number::Int(-2_147_483_649), ttlv::INTEGER)]
#[case::unsigned_above_maximum(Number::Int(4_294_967_296), ttlv::ENUMERATION)]
#[case::negative_enumeration(Number::Int(-1), ttlv::ENUMERATION)]
#[case::negative_interval(Number::Int(-1), ttlv::INTERVAL)]
#[case::unsigned_hex_above_maximum(Number::Hex("0x100000000"), ttlv::ENUMERATION)]
#[case::signed_hex_is_invalid(Number::Hex("0x80000000"), ttlv::INTEGER)]
fn testEncoderRejectsValuesOutsideTheTtlvNumericType(#[case] value: Number<'_>, #[case] kind: u8) {
    assert_throws(RUNTIME, ttlv::integer(TAG_SAMPLE_ITEM, value, kind));
}

#[test]
fn testEncoderRejectsAnItemLargerThanOneFrame() {
    assert_throws_message(
        RUNTIME,
        "KMIP item exceeds the maximum frame size.",
        ttlv::bytes(TAG_DATA, &vec![b'x'; ttlv::MAX_FRAME]),
    );
}
