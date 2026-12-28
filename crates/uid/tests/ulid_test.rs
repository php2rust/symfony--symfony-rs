//! Port of Symfony\Component\Uid\Tests\UlidTest.php.
//!
//! Upstream: symfony/uid Tests/UlidTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_uid::ulid::{self, Static};
use php2rs_rustfony_uid::{AbstractUid, Error, Ulid, UlidClass, Uuid};
use rstest::rstest;

/// Tests\Fixtures\CustomUlid.
const CUSTOM_ULID: &str = "Symfony\\Component\\Uid\\Tests\\Fixtures\\CustomUlid";
const ULID: Static<'static> = Static::Class(UlidClass::Ulid);
const BINARY: &[u8] = b"\x01\x77\x05\x8F\x4D\xAC\xD0\xB2\xA9\x90\xA4\x9A\xF0\x2B\xC0\x08";

fn new() -> Ulid {
    Ulid::new(None).unwrap_or_else(|e| panic!("{e:?}"))
}

fn of(ulid: &str) -> Ulid {
    Ulid::new(Some(ulid.as_bytes())).unwrap_or_else(|e| panic!("{e:?}"))
}

fn from_string(ulid: &[u8]) -> Ulid {
    Ulid::from_string(ulid).unwrap_or_else(|e| panic!("{e:?}"))
}

fn date(value: &str) -> DateTimeImmutable {
    DateTimeImmutable::create_from_format("U.u", value, None).unwrap_or_else(|e| panic!("{e:?}"))
}

fn date_time(ulid: &Ulid) -> DateTimeImmutable {
    ulid.get_date_time().unwrap_or_else(|e| panic!("{e:?}"))
}

fn assert_invalid(result: Result<Ulid, Error>, message: Option<&str>) {
    match result {
        Err(e) => {
            assert!(e.is_a("Symfony\\Component\\Uid\\Exception\\InvalidArgumentException"));
            if let Some(message) = message {
                assert_eq!(message, e.message());
            }
        }
        Ok(ulid) => panic!("expected InvalidArgumentException, got {ulid:?}"),
    }
}

/// `base_convert(strtr(substr($ulid, -6), crockford, base32), 32, 10)`.
fn tail(ulid: &Ulid) -> i64 {
    let digits: String = ulid.uid()[20..]
        .chars()
        .map(|c| {
            let i = "0123456789ABCDEFGHJKMNPQRSTVWXYZ".find(c).unwrap_or(0);
            char::from_digit(u32::try_from(i).unwrap_or(0), 32).unwrap_or('0')
        })
        .collect();
    i64::from_str_radix(&digits, 32).unwrap_or(-1)
}

/// `#[Group('time-sensitive')]`: `ClockMock` fixes the clock.
#[test]
fn testGenerate() {
    let _clock = php2rs_compatibility_tools::value::clock::mock_at(
        php2rs_compatibility_tools::value::clock::microtime(),
    );
    let a = new();
    let b = new();
    php2rs_compatibility_tools::value::clock::usleep(-10000);
    let c = new();

    assert_eq!(a.uid()[..20], b.uid()[..20]);
    assert_eq!(a.uid()[..20], c.uid()[..20]);
    assert_eq!(1, tail(&b) - tail(&a));
    assert_eq!(1, tail(&c) - tail(&b));
}

/// `#[RunInSeparateProcess]`: a thread has its own generator state.
#[test]
fn testGenerateWithTimestampOverflow() {
    std::thread::spawn(|| {
        let time = date("281474976710.655000");
        let uid = Ulid::generate(Some(&time)).unwrap_or_else(|e| panic!("{e:?}"));

        assert!(Ulid::is_valid(uid.as_bytes(), ulid::FORMAT_ALL));
        assert_eq!(
            "281474976710655",
            ulid_date(&uid)
                .unwrap_or_else(|| panic!("no date"))
                .format("Uv")
        );

        let error = Ulid::generate(Some(&date("281474976710.656000")))
            .err()
            .unwrap_or_else(|| panic!("no exception"));
        assert_eq!("The timestamp must fit in 48 bits.", error.message());
    })
    .join()
    .unwrap_or_else(|e| std::panic::resume_unwind(e));
}

#[test]
fn testWithInvalidUlid() {
    assert_invalid(
        Ulid::new(Some(b"this is not a ulid")),
        Some("Invalid ULID."),
    );
}

#[test]
fn testInvalidUlidContainsInvalidValue() {
    let invalid = b"this is not a ulid";
    let e = Ulid::new(Some(invalid))
        .err()
        .unwrap_or_else(|| panic!("no exception"));
    assert_eq!("Invalid ULID.", e.message());
    assert_eq!(Some(invalid.as_slice()), e.invalid_value());
}

#[test]
fn testBinary() {
    let ulid = of("00000000000000000000000000");
    assert_eq!(vec![0_u8; 16], ulid.to_binary());

    let ulid = of("3zzzzzzzzzzzzzzzzzzzzzzzzz");
    assert_eq!("0x7fffffffffffffffffffffffffffffff", ulid.to_hex());

    let mut max = vec![0xff_u8; 16];
    max[0] = 0x7f;
    assert!(ulid.equals(Some(&from_string(&max))));
}

#[test]
#[expect(clippy::similar_names, reason = "the upstream test's names")]
fn testFromUuid() {
    let uuid = Uuid::v4();
    let ulid = from_string(uuid.uid().as_bytes());

    assert_eq!(uuid.to_base32(), ulid.to_string());
    assert_eq!(ulid.to_base32(), ulid.to_string());
    assert_eq!(uuid.to_string(), ulid.to_rfc4122());
    assert!(ulid.equals(Some(&from_string(uuid.uid().as_bytes()))));
}

#[test]
fn testBase58() {
    let ulid = of("00000000000000000000000000");
    assert_eq!("1111111111111111111111", ulid.to_base58());

    let ulid = from_string(&[0xff; 16]);
    assert_eq!("YcVfxkQb6JRzqk5kF2tNLv", ulid.to_base58());
    assert!(ulid.equals(Some(&from_string(b"YcVfxkQb6JRzqk5kF2tNLv"))));
}

/// `#[Group('time-sensitive')]`: `ClockMock` fixes the clock.
#[test]
fn testGetDateTime() {
    let _clock = php2rs_compatibility_tools::value::clock::mock_at(
        php2rs_compatibility_tools::value::clock::microtime(),
    );
    // microtime(false): substr($time, 11).substr($time, 1, 4)
    let now = php2rs_compatibility_tools::value::clock::microtime();
    let ulid = new();
    let seconds = now.floor();
    let micros = format!("{:.8}", now - seconds);
    let time = format!("{seconds}{}", &micros[1..5]);

    assert_eq!(date(&time), date_time(&ulid));

    assert_eq!(
        DateTimeImmutable::new("@0", None).ok(),
        ulid_date("000000000079KA1307SR9X4MV3")
    );
    assert_eq!(Some(date("0.001")), ulid_date("000000000179KA1307SR9X4MV3"));
    assert_eq!(
        Some(date("281474976710.654")),
        ulid_date("7ZZZZZZZZY79KA1307SR9X4MV3")
    );
    assert_eq!(
        Some(date("281474976710.655")),
        ulid_date("7ZZZZZZZZZ79KA1307SR9X4MV3")
    );
}

fn ulid_date(ulid: &str) -> Option<DateTimeImmutable> {
    of(ulid).get_date_time().ok()
}

#[test]
fn testIsValid() {
    assert!(!Ulid::is_valid(b"not a ulid", ulid::FORMAT_BASE_32));
    assert!(Ulid::is_valid(
        b"00000000000000000000000000",
        ulid::FORMAT_BASE_32
    ));
    assert!(Ulid::is_valid(
        b"1BVXue8CnY8ogucrHX3TeF",
        ulid::FORMAT_BASE_58
    ));
    assert!(!Ulid::is_valid(
        b"1BVXue8CnY8ogucrHX3TeF",
        ulid::FORMAT_BASE_32
    ));
    assert!(!Ulid::is_valid(
        b"zzzzzzzzzzzzzzzzzzzzzz",
        ulid::FORMAT_BASE_58
    ));
    assert!(Ulid::is_valid(
        b"0177058f-4dac-d0b2-a990-a49af02bc008",
        ulid::FORMAT_RFC_4122
    ));
    assert!(!Ulid::is_valid(
        b"0177058f-4dac-d0b2-a990-a49af02bc008",
        ulid::FORMAT_BASE_32
    ));
    assert!(Ulid::is_valid(BINARY, ulid::FORMAT_BINARY));
    assert!(Ulid::is_valid(
        new().to_string().as_bytes(),
        ulid::FORMAT_BASE_32
    ));
    assert!(Ulid::is_valid(
        new().to_rfc4122().as_bytes(),
        ulid::FORMAT_RFC_4122
    ));
}

#[rstest]
#[case::base_32(ulid::FORMAT_BASE_32, [true, false, false, false])]
#[case::base_58(ulid::FORMAT_BASE_58, [false, true, false, false])]
#[case::binary(ulid::FORMAT_BINARY, [false, false, true, false])]
#[case::rfc_4122(ulid::FORMAT_RFC_4122, [false, false, false, true])]
#[case::rfc_9562(ulid::FORMAT_RFC_9562, [false, false, false, true])]
#[case::all(ulid::FORMAT_ALL, [true, true, true, true])]
fn testIsValidWithVariousFormat(#[case] format: i64, #[case] expected: [bool; 4]) {
    let ulid = new();
    let valid = [
        (
            "base32",
            Ulid::is_valid(ulid.to_base32().as_bytes(), format),
        ),
        (
            "base58",
            Ulid::is_valid(ulid.to_base58().as_bytes(), format),
        ),
        ("binary", Ulid::is_valid(&ulid.to_binary(), format)),
        (
            "rfc4122",
            Ulid::is_valid(ulid.to_rfc4122().as_bytes(), format),
        ),
    ];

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
        !Ulid::is_valid(b"30J7CNpDMfXPZrCsn4Cgey", ulid::FORMAT_BASE_58),
        "Fake base-58 string with the \"O\" forbidden char is not valid"
    );
}

#[test]
fn testEquals() {
    let a = new();
    let b = new();

    assert!(a.equals(Some(&a)));
    assert!(!a.equals(Some(&b)));
    // (string) $a is no AbstractUid
    assert!(!a.equals(None));
}

/// `#[Group('time-sensitive')]`: `ClockMock` fixes the clock.
#[test]
fn testCompare() {
    let _clock = php2rs_compatibility_tools::value::clock::mock_at(
        php2rs_compatibility_tools::value::clock::microtime(),
    );
    let a = new();
    let b = new();

    assert_eq!(0, a.compare(&a));
    assert!(a.compare(&b) < 0);
    assert!(b.compare(&a) > 0);

    php2rs_compatibility_tools::value::clock::usleep(1001);
    let c = new();

    assert!(b.compare(&c) < 0);
    assert!(c.compare(&b) > 0);
}

#[test]
fn testFromBinary() {
    assert_eq!(
        Ulid::from_string(BINARY).ok(),
        Ulid::from_binary(ULID, BINARY).ok()
    );
}

#[rstest]
#[case::base32(b"01EW2RYKDCT2SAK454KBR2QG08")]
#[case::base58(b"1BVXue8CnY8ogucrHX3TeF")]
#[case::rfc4122(b"0177058f-4dac-d0b2-a990-a49af02bc008")]
fn testFromBinaryInvalidFormat(#[case] uid: &[u8]) {
    assert_invalid(Ulid::from_binary(ULID, uid), None);
}

#[test]
fn testInvalidBinaryUidContainsInvalidValue() {
    let invalid = b"01EW2RYKDCT2SAK454KBR2QG08";
    let e = Ulid::from_binary(ULID, invalid)
        .err()
        .unwrap_or_else(|| panic!("no exception"));
    assert_eq!("Invalid binary uid provided.", e.message());
    assert_eq!(Some(invalid.as_slice()), e.invalid_value());
}

#[test]
fn testFromBase58() {
    assert_eq!(
        Ulid::from_string(b"1BVXue8CnY8ogucrHX3TeF").ok(),
        Ulid::from_base58(ULID, b"1BVXue8CnY8ogucrHX3TeF").ok()
    );
}

#[rstest]
#[case::binary(BINARY)]
#[case::base32(b"01EW2RYKDCT2SAK454KBR2QG08")]
#[case::rfc4122(b"0177058f-4dac-d0b2-a990-a49af02bc008")]
fn testFromBase58InvalidFormat(#[case] uid: &[u8]) {
    assert_invalid(Ulid::from_base58(ULID, uid), None);
}

#[test]
fn testFromBase32() {
    assert_eq!(
        Ulid::from_string(b"01EW2RYKDCT2SAK454KBR2QG08").ok(),
        Ulid::from_base32(ULID, b"01EW2RYKDCT2SAK454KBR2QG08").ok()
    );
}

#[rstest]
#[case::binary(BINARY)]
#[case::base58(b"1BVXue8CnY8ogucrHX3TeF")]
#[case::rfc4122(b"0177058f-4dac-d0b2-a990-a49af02bc008")]
fn testFromBase32InvalidFormat(#[case] uid: &[u8]) {
    assert_invalid(Ulid::from_base32(ULID, uid), None);
}

#[test]
fn testFromRfc4122() {
    assert_eq!(
        Ulid::from_string(b"0177058f-4dac-d0b2-a990-a49af02bc008").ok(),
        Ulid::from_rfc4122(ULID, b"0177058f-4dac-d0b2-a990-a49af02bc008").ok()
    );
}

#[rstest]
#[case::binary(BINARY)]
#[case::base32(b"01EW2RYKDCT2SAK454KBR2QG08")]
#[case::base58(b"1BVXue8CnY8ogucrHX3TeF")]
fn testFromRfc4122InvalidFormat(#[case] uid: &[u8]) {
    assert_invalid(Ulid::from_rfc4122(ULID, uid), None);
}

#[test]
fn testFromStringOnExtendedClassReturnsStatic() {
    let custom = Static::Subclass(CUSTOM_ULID);
    let binary = Ulid::new_as(custom, None)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .to_binary();
    let ulid = Ulid::from_string_as(custom, &binary).unwrap_or_else(|e| panic!("{e:?}"));

    assert!(ulid.instance_of(CUSTOM_ULID));
}

#[test]
fn testFromStringBase58Padding() {
    assert!(from_string(b"111111111u9QRyVM94rdmZ").instance_of("Symfony\\Component\\Uid\\Ulid"));
}

#[rstest]
#[case::rfc4122("00000000-0000-0000-0000-000000000000")]
#[case::base58("1111111111111111111111")]
#[case::base32("00000000000000000000000000")]
fn testNilUlid(#[case] ulid: &str) {
    let ulid = from_string(ulid.as_bytes());

    assert_eq!(UlidClass::Nil, ulid.class());
    assert_eq!("00000000000000000000000000", ulid.to_string());
}

#[test]
fn testNewNilUlid() {
    let ulid =
        Ulid::new_as(Static::Class(UlidClass::Nil), None).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!("00000000000000000000000000", ulid.to_string());
}

#[rstest]
#[case::rfc4122("ffffffff-ffff-ffff-ffff-ffffffffffff")]
#[case::base32("7zzzzzzzzzzzzzzzzzzzzzzzzz")]
fn testMaxUlid(#[case] ulid: &str) {
    let ulid = from_string(ulid.as_bytes());

    assert_eq!(UlidClass::Max, ulid.class());
    assert_eq!("7ZZZZZZZZZZZZZZZZZZZZZZZZZ", ulid.to_string());
}

#[test]
fn testNewMaxUlid() {
    let ulid =
        Ulid::new_as(Static::Class(UlidClass::Max), None).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!("7ZZZZZZZZZZZZZZZZZZZZZZZZZ", ulid.to_string());
}

#[test]
fn testToString() {
    assert_eq!(
        "01HK77WP8T7107EZH9CNAES202",
        of("01HK77WP8T7107EZH9CNAES202").to_string()
    );
}

fn boundaries(time: Option<&DateTimeImmutable>) -> [Ulid; 2] {
    Ulid::create_boundaries(time).unwrap_or_else(|e| panic!("{e:?}"))
}

#[test]
fn testCreateBoundaries() {
    let time = DateTimeImmutable::new("2026-04-13 09:30:00.123 UTC", None)
        .unwrap_or_else(|e| panic!("{e:?}"));
    let [min, max] = boundaries(Some(&time));

    assert_eq!("01KP32TAHV0000000000000000", min.uid());
    assert_eq!("01KP32TAHVZZZZZZZZZZZZZZZZ", max.uid());
    assert_eq!(time.format("Uv"), date_time(&min).format("Uv"));

    let inside = of(&Ulid::generate(Some(&time)).unwrap_or_else(|e| panic!("{e:?}")));
    assert!(min.uid() < inside.uid());
    assert!(max.uid() > inside.uid());
}

#[test]
fn testCreateBoundariesWithoutTime() {
    let [min, max] = boundaries(None);

    assert_eq!(min.uid()[..10], max.uid()[..10]);
    let time: i64 = date_time(&min).format("U").parse().unwrap_or(0);
    assert!((php2rs_compatibility_tools::value::clock::time() - time).abs() <= 1);
}

#[test]
fn testCreateBoundariesOnExtendedClassReturnsStatic() {
    let [min, max] = Ulid::create_boundaries_as(Static::Subclass(CUSTOM_ULID), None)
        .unwrap_or_else(|e| panic!("{e:?}"));

    assert!(min.instance_of(CUSTOM_ULID));
    assert!(max.instance_of(CUSTOM_ULID));
}

#[test]
fn testCreateBoundariesLeavesTheGeneratorClockAlone() {
    boundaries(Some(&date("4102444800.0")));

    let time: i64 = date_time(&new()).format("U").parse().unwrap_or(i64::MAX);
    assert!(time < php2rs_compatibility_tools::value::clock::time() + 86_400);
}

#[test]
fn testTimeOrderedUid() {
    assert!(new().instance_of("Symfony\\Component\\Uid\\TimeOrderedUidInterface"));
}
