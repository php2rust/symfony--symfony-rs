//! Port of Symfony\Component\Uid\Tests\Uuid47TransformerTest.php.
//!
//! Upstream: symfony/uid Tests/Uuid47TransformerTest.php

use php2rs_rustfony_uid::uuid47_transformer::Uuid47Transformer;
use php2rs_rustfony_uid::{AbstractUid, Uuid, UuidClass, random};
use rstest::{fixture, rstest};

const A_UUID_V7: &str = "018f2d9f-9a2a-7def-8c3f-7b1a2c4d5e6f";

fn transformer(secret: &[u8]) -> Uuid47Transformer {
    Uuid47Transformer::new(secret).unwrap_or_else(|e| panic!("{e:?}"))
}

/// K0 = 0x0123456789abcdef, K1 = 0xfedcba9876543210 (little-endian byte
/// representation).
#[fixture]
fn converter() -> Uuid47Transformer {
    transformer(b"\xef\xcd\xab\x89\x67\x45\x23\x01\x10\x32\x54\x76\x98\xba\xdc\xfe")
}

fn of(class: UuidClass, uuid: &str) -> Uuid {
    Uuid::new_of(class, Some(uuid)).unwrap_or_else(|e| panic!("{e:?}"))
}

fn encode(converter: &Uuid47Transformer, uuid: &Uuid) -> Uuid {
    converter.encode(uuid).unwrap_or_else(|e| panic!("{e:?}"))
}

fn decode(converter: &Uuid47Transformer, uuid: &Uuid) -> Uuid {
    converter.decode(uuid).unwrap_or_else(|e| panic!("{e:?}"))
}

fn message_of(secret: &[u8]) -> String {
    let e = Uuid47Transformer::new(secret)
        .err()
        .unwrap_or_else(|| panic!("no exception"));
    assert!(e.is_a("Symfony\\Component\\Uid\\Exception\\InvalidArgumentException"));
    e.message().to_owned()
}

#[rstest]
#[case::empty(b"")]
#[case::x(b"x")]
#[case::tooshort(b"tooshort")]
#[case::fifteen(b"123456789012345")]
fn testConstructorRequiresAtLeast16ByteKey(#[case] secret: &[u8]) {
    assert!(message_of(secret).contains("at least 16 bytes"));
}

#[test]
fn testConstructorAcceptsExactly16Bytes() {
    let transformer = transformer(b"aaaaaaaaaaaaaaab");

    let v7 = of(UuidClass::V7, A_UUID_V7);
    assert_eq!(
        v7.to_rfc4122(),
        decode(&transformer, &encode(&transformer, &v7)).to_rfc4122()
    );
}

#[rstest]
#[case::all_nul(vec![0; 16])]
#[case::all_0xff(vec![0xFF; 16])]
#[case::all_a(vec![b'a'; 16])]
#[case::all_nul_longer_than_16_bytes(vec![0; 17])]
#[case::all_0xff_longer_than_16_bytes(vec![0xFF; 32])]
#[case::all_a_longer_than_16_bytes(vec![b'a'; 64])]
fn testConstructorRejectsTriviallyWeakKey(#[case] secret: Vec<u8>) {
    assert!(message_of(&secret).contains("trivially weak"));
}

#[test]
fn testLongSecretIsSha256TruncatedTo16Bytes() {
    let long = "long-secret-".repeat(8);
    // substr(hash('sha256', $long, true), 0, 16)
    let derived = sha256_head(long.as_bytes());

    let v7 = of(UuidClass::V7, A_UUID_V7);

    assert_eq!(
        encode(&transformer(&derived), &v7).to_rfc4122(),
        encode(&transformer(long.as_bytes()), &v7).to_rfc4122()
    );
}

fn sha256_head(data: &[u8]) -> Vec<u8> {
    use sha2::Digest as _;
    sha2::Sha256::digest(data)[..16].to_vec()
}

/// Test vectors from the reference C implementation.
#[rstest]
#[case::c_demo_c_example(
    "018f2d9f-9a2a-7def-8c3f-7b1a2c4d5e6f",
    "2463c780-7fca-4def-8c3f-7b1a2c4d5e6f"
)]
#[case::all_zeros_timestamp(
    "00000000-0000-7000-8000-000000000000",
    "22d97126-9609-4000-8000-000000000000"
)]
#[case::c_roundtrip_vector_0(
    "00000000-007b-7aaa-8123-456789abcdef",
    "b108050e-46b6-4aaa-8123-456789abcdef"
)]
#[case::c_roundtrip_vector_1(
    "00000010-007b-7aad-9032-547698badcfe",
    "bc75bd50-97ef-4aad-9032-547698badcfe"
)]
#[case::c_roundtrip_vector_2(
    "00000020-007b-7aa4-a301-6745ab89efcd",
    "a3e09c87-bf85-4aa4-a301-6745ab89efcd"
)]
fn testEncode(converter: Uuid47Transformer, #[case] input_v7: &str, #[case] expected_v4: &str) {
    assert_eq!(
        expected_v4,
        encode(&converter, &of(UuidClass::V7, input_v7)).to_rfc4122()
    );
}

#[rstest]
#[case::c_demo_c_example(
    "018f2d9f-9a2a-7def-8c3f-7b1a2c4d5e6f",
    "2463c780-7fca-4def-8c3f-7b1a2c4d5e6f"
)]
#[case::all_zeros_timestamp(
    "00000000-0000-7000-8000-000000000000",
    "22d97126-9609-4000-8000-000000000000"
)]
#[case::c_roundtrip_vector_0(
    "00000000-007b-7aaa-8123-456789abcdef",
    "b108050e-46b6-4aaa-8123-456789abcdef"
)]
#[case::c_roundtrip_vector_1(
    "00000010-007b-7aad-9032-547698badcfe",
    "bc75bd50-97ef-4aad-9032-547698badcfe"
)]
#[case::c_roundtrip_vector_2(
    "00000020-007b-7aa4-a301-6745ab89efcd",
    "a3e09c87-bf85-4aa4-a301-6745ab89efcd"
)]
fn testDecode(converter: Uuid47Transformer, #[case] expected_v7: &str, #[case] input_v4: &str) {
    assert_eq!(
        expected_v7,
        decode(&converter, &of(UuidClass::V4, input_v4)).to_rfc4122()
    );
}

#[rstest]
#[case::c_demo_c_example("018f2d9f-9a2a-7def-8c3f-7b1a2c4d5e6f")]
#[case::all_zeros_timestamp("00000000-0000-7000-8000-000000000000")]
#[case::c_roundtrip_vector_0("00000000-007b-7aaa-8123-456789abcdef")]
#[case::c_roundtrip_vector_1("00000010-007b-7aad-9032-547698badcfe")]
#[case::c_roundtrip_vector_2("00000020-007b-7aa4-a301-6745ab89efcd")]
fn testRoundTrip(converter: Uuid47Transformer, #[case] input_v7: &str) {
    let v7 = of(UuidClass::V7, input_v7);

    let encoded = encode(&converter, &v7);
    assert_eq!(UuidClass::V4, encoded.class());

    let decoded = decode(&converter, &encoded);
    assert_eq!(UuidClass::V7, decoded.class());
    assert_eq!(input_v7, decoded.to_rfc4122());
}

#[rstest]
fn testRandomBitsPreserved(converter: Uuid47Transformer) {
    let v7 = of(UuidClass::V7, A_UUID_V7);
    let v4 = encode(&converter, &v7);

    let v7hex = v7.to_rfc4122().replace('-', "");
    let v4hex = v4.to_rfc4122().replace('-', "");

    assert_eq!(v7hex[13..14], v4hex[13..14], "rand_a high nibble");
    assert_eq!(v7hex[14..16], v4hex[14..16], "rand_a low byte");

    let byte8 = |hex: &str| u8::from_str_radix(&hex[16..18], 16).unwrap_or(0) & 0x3f;
    assert_eq!(byte8(&v7hex), byte8(&v4hex), "clock_seq high bits");

    assert_eq!(v7hex[18..], v4hex[18..], "rand_b");
}

#[rstest]
fn testEncodeReturnType(converter: Uuid47Transformer) {
    let v7 = Uuid::v7().unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(UuidClass::V4, encode(&converter, &v7).class());
}

#[rstest]
fn testDecodeReturnType(converter: Uuid47Transformer) {
    let v7 = Uuid::v7().unwrap_or_else(|e| panic!("{e:?}"));
    let v4 = encode(&converter, &v7);
    assert_eq!(UuidClass::V7, decode(&converter, &v4).class());
}

#[test]
fn testDifferentKeysProduceDifferentResults() {
    let v7 = of(UuidClass::V7, A_UUID_V7);

    let a = transformer(&random::bytes(16));
    let b = transformer(&random::bytes(16));

    assert_ne!(encode(&a, &v7).to_rfc4122(), encode(&b, &v7).to_rfc4122());
}

#[rstest]
fn testDecodeWithWrongKeyProducesDifferentResult(converter: Uuid47Transformer) {
    let v7 = of(UuidClass::V7, A_UUID_V7);
    let wrong_key = transformer(&random::bytes(16));

    let encoded = encode(&converter, &v7);

    // Decoding with a wrong key does not throw, but produces a different UUIDv7
    let decoded = decode(&wrong_key, &encoded);
    assert_ne!(v7.to_rfc4122(), decoded.to_rfc4122());
}
