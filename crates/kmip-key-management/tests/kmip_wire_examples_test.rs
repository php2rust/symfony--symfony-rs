//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\Tests\KmipWireExamplesTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management Tests/KmipWireExamplesTest.php

use php2rs_rustfony_kmip_key_management::kmip::aead::{AES_GCM, payload};
use php2rs_rustfony_kmip_key_management::kmip::request_client_interface::{
    BLOCK_CIPHER_MODE, CRYPTOGRAPHIC_ALGORITHM, DATA, DECRYPT, ENCRYPT, TAG, UNIQUE_IDENTIFIER,
};
use php2rs_rustfony_kmip_key_management::kmip::{Item, OperationFailed, ProtocolVersion, ttlv};
use rstest::rstest;

use crate::kmip_wire_examples as examples;
use crate::support::{hex, protocol_client};

const TAG_ATTRIBUTE: u32 = 0x42_0008;
const TAG_ATTRIBUTE_NAME: u32 = 0x42_000a;
const TAG_ATTRIBUTE_VALUE: u32 = 0x42_000b;
const TAG_CRYPTOGRAPHIC_LENGTH: u32 = 0x42_002a;
const TAG_CRYPTOGRAPHIC_USAGE_MASK: u32 = 0x42_002c;
const TAG_KEY_MATERIAL: u32 = 0x42_0043;
const TAG_NAME: u32 = 0x42_0053;
const TAG_NAME_TYPE: u32 = 0x42_0054;
const TAG_NAME_VALUE: u32 = 0x42_0055;
const TAG_OBJECT_TYPE: u32 = 0x42_0057;
const TAG_OPERATION: u32 = 0x42_005c;
const TAG_REQUEST_MESSAGE: u32 = 0x42_0078;
const TAG_RESPONSE_MESSAGE: u32 = 0x42_007b;
const TAG_TEMPLATE_ATTRIBUTE: u32 = 0x42_0091;
const TAG_ATTRIBUTES: u32 = 0x42_0125;
const OPERATION_DISCOVER_VERSIONS: i64 = 0x1e;
const OPERATION_GET: i64 = 0x0a;
const MODE_NIST_KEY_WRAP: i64 = 0x0d;
const REASON_PERMISSION_DENIED: i64 = 0x0c;
const OPERATION_CREATE: i64 = 1;
const NAME_TYPE_UNINTERPRETED_TEXT_STRING: i64 = 1;
const OBJECT_TYPE_SYMMETRIC_KEY: i64 = 2;
const AES_ALGORITHM: i64 = 3;
const AES_KEY_LENGTH_BITS: i64 = 256;
const USAGE_ENCRYPT_AND_DECRYPT: i64 = 12;
const VERSION_MAJOR_VALUE_BYTE_OFFSET: usize = 35;
const VERSION_MINOR_VALUE_BYTE_OFFSET: usize = 51;
const IV: &[u8] = b"\0\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0A\x0B";

/// `self::client($version)->buildRequest($operation, $payload)`.
fn request(version: ProtocolVersion, operation: i64, payload: &[u8]) -> Vec<u8> {
    protocol_client(version, None)
        .build_request(operation, payload)
        .unwrap()
}

fn root(frame: &[u8], version: ProtocolVersion) -> Item {
    let items = ttlv::items(frame, version).unwrap();
    let [item] = <[Item; 1]>::try_from(items).unwrap();
    item
}

fn assert_well_formed_children(item: &Item, version: ProtocolVersion) {
    if item.kind == ttlv::STRUCTURE {
        for child in ttlv::children(item, item.tag, version).unwrap() {
            assert_well_formed_children(&child, version);
        }
    }
}

/// `self::find($item, $tag, $version)`: the first item with the tag.
fn find(item: &Item, tag: u32, version: ProtocolVersion) -> Option<Item> {
    if item.tag == tag {
        return Some(item.clone());
    }
    if item.kind != ttlv::STRUCTURE {
        return None;
    }
    ttlv::children(item, item.tag, version)
        .unwrap()
        .iter()
        .find_map(|child| find(child, tag, version))
}

#[rstest]
#[case::kmip_1_4_discover_versions_request(
    examples::DISCOVER_VERSIONS_REQUEST_VERSION14,
    104,
    TAG_REQUEST_MESSAGE,
    ProtocolVersion::Version14
)]
#[case::kmip_1_4_create_request(
    examples::CREATE_REQUEST_VERSION14,
    360,
    TAG_REQUEST_MESSAGE,
    ProtocolVersion::Version14
)]
#[case::kmip_2_0_create_request(
    examples::CREATE_REQUEST_VERSION20,
    216,
    TAG_REQUEST_MESSAGE,
    ProtocolVersion::Version20
)]
#[case::kmip_1_4_encrypt_request(
    examples::ENCRYPT_REQUEST_VERSION14,
    248,
    TAG_REQUEST_MESSAGE,
    ProtocolVersion::Version14
)]
#[case::kmip_1_4_create_response(
    examples::CREATE_RESPONSE_VERSION14,
    168,
    TAG_RESPONSE_MESSAGE,
    ProtocolVersion::Version14
)]
#[case::kmip_1_4_encrypt_response(
    examples::ENCRYPT_RESPONSE_VERSION14,
    192,
    TAG_RESPONSE_MESSAGE,
    ProtocolVersion::Version14
)]
#[case::kmip_1_4_encrypt_permission_denied_response(
    examples::ENCRYPT_PERMISSION_DENIED_RESPONSE_VERSION14,
    200,
    TAG_RESPONSE_MESSAGE,
    ProtocolVersion::Version14
)]
#[case::kmip_1_4_get_request(
    examples::GET_REQUEST_VERSION14,
    208,
    TAG_REQUEST_MESSAGE,
    ProtocolVersion::Version14
)]
#[case::kmip_1_4_get_response(
    examples::GET_RESPONSE_VERSION14,
    280,
    TAG_RESPONSE_MESSAGE,
    ProtocolVersion::Version14
)]
#[case::kmip_2_1_decrypt_response(
    examples::DECRYPT_RESPONSE_VERSION21,
    200,
    TAG_RESPONSE_MESSAGE,
    ProtocolVersion::Version21
)]
#[case::kmip_2_1_encrypt_request(
    examples::ENCRYPT_REQUEST_VERSION21,
    296,
    TAG_REQUEST_MESSAGE,
    ProtocolVersion::Version21
)]
#[case::kmip_2_1_encrypt_response(
    examples::ENCRYPT_RESPONSE_VERSION21,
    240,
    TAG_RESPONSE_MESSAGE,
    ProtocolVersion::Version21
)]
fn testIndependentWireExampleIsAWellFormedTtlvTree(
    #[case] example: &str,
    #[case] length: usize,
    #[case] tag: u32,
    #[case] version: ProtocolVersion,
) {
    let frame = examples::bytes(example);
    assert_eq!(length, frame.len());
    let item = root(&frame, version);
    assert_eq!((tag, ttlv::STRUCTURE), (item.tag, item.kind));
    assert_eq!(
        frame,
        ttlv::encode(item.tag, item.kind, &item.value).unwrap()
    );
    assert_well_formed_children(&item, version);
}

#[test]
fn testVersion21DecryptResponseFromOasisTestCase() {
    let decrypted = protocol_client(ProtocolVersion::Version21, None)
        .parse_response(
            &examples::bytes(examples::DECRYPT_RESPONSE_VERSION21),
            DECRYPT,
        )
        .unwrap();
    assert_eq!(b"1", &*decrypted[&UNIQUE_IDENTIFIER].value);
    assert_eq!(
        "010203040506070809101112131415160102030405060708091011121314151601",
        hex(&decrypted[&DATA].value)
    );
}

#[test]
fn testVersion21EncryptExchangeMatchesCapturedWireFrames() {
    let key_id = b"99c71963-0c84-426f-919c-6b25c7c06557";
    let payload = payload(key_id, b"kmip-2.1-wire-example", IV, b"context", AES_GCM).unwrap();
    assert_eq!(
        examples::bytes(examples::ENCRYPT_REQUEST_VERSION21),
        request(ProtocolVersion::Version21, ENCRYPT, &payload)
    );
    let encrypted = protocol_client(ProtocolVersion::Version21, None)
        .parse_response(
            &examples::bytes(examples::ENCRYPT_RESPONSE_VERSION21),
            ENCRYPT,
        )
        .unwrap();
    assert_eq!(key_id, &*encrypted[&UNIQUE_IDENTIFIER].value);
    assert_eq!(
        "01cb8746917945dff89d8855b0b6239a5247c7c58e",
        hex(&encrypted[&DATA].value)
    );
    assert_eq!(
        "b496155cbd6ae232fd99749e5b5fda8f",
        hex(&encrypted[&TAG].value)
    );
}

#[test]
fn testDiscoverVersionsRequestMatchesIndependentVector() {
    assert_eq!(
        examples::bytes(examples::DISCOVER_VERSIONS_REQUEST_VERSION14),
        request(ProtocolVersion::Version14, OPERATION_DISCOVER_VERSIONS, b"")
    );
}

#[test]
fn testVersionedCreateRequestsMatchIndependentVectors() {
    let object_type = ttlv::integer(
        TAG_OBJECT_TYPE,
        OBJECT_TYPE_SYMMETRIC_KEY,
        ttlv::ENUMERATION,
    )
    .unwrap();
    let name = [
        ttlv::text(TAG_NAME_VALUE, b"my-key").unwrap(),
        ttlv::integer(
            TAG_NAME_TYPE,
            NAME_TYPE_UNINTERPRETED_TEXT_STRING,
            ttlv::ENUMERATION,
        )
        .unwrap(),
    ]
    .concat();

    let attribute = |label: &str, value: Vec<u8>| {
        let name = ttlv::text(TAG_ATTRIBUTE_NAME, label.as_bytes()).unwrap();
        ttlv::structure(TAG_ATTRIBUTE, &[name, value].concat()).unwrap()
    };
    let number = |value: i64, kind: u8| ttlv::integer(TAG_ATTRIBUTE_VALUE, value, kind).unwrap();
    let attributes = [
        attribute(
            "Cryptographic Algorithm",
            number(AES_ALGORITHM, ttlv::ENUMERATION),
        ),
        attribute(
            "Cryptographic Length",
            number(AES_KEY_LENGTH_BITS, ttlv::INTEGER),
        ),
        attribute(
            "Cryptographic Usage Mask",
            number(USAGE_ENCRYPT_AND_DECRYPT, ttlv::INTEGER),
        ),
        attribute("Name", ttlv::structure(TAG_ATTRIBUTE_VALUE, &name).unwrap()),
    ]
    .concat();
    let template = ttlv::structure(TAG_TEMPLATE_ATTRIBUTE, &attributes).unwrap();
    assert_eq!(
        examples::bytes(examples::CREATE_REQUEST_VERSION14),
        request(
            ProtocolVersion::Version14,
            OPERATION_CREATE,
            &[&*object_type, &template].concat()
        )
    );

    let attributes = [
        ttlv::integer(CRYPTOGRAPHIC_ALGORITHM, AES_ALGORITHM, ttlv::ENUMERATION),
        ttlv::integer(TAG_CRYPTOGRAPHIC_LENGTH, AES_KEY_LENGTH_BITS, ttlv::INTEGER),
        ttlv::integer(
            TAG_CRYPTOGRAPHIC_USAGE_MASK,
            USAGE_ENCRYPT_AND_DECRYPT,
            ttlv::INTEGER,
        ),
        ttlv::structure(TAG_NAME, &name),
    ]
    .map(Result::unwrap)
    .concat();
    let attributes = ttlv::structure(TAG_ATTRIBUTES, &attributes).unwrap();
    assert_eq!(
        examples::bytes(examples::CREATE_REQUEST_VERSION20),
        request(
            ProtocolVersion::Version20,
            OPERATION_CREATE,
            &[object_type, attributes].concat()
        )
    );
}

#[test]
fn testEncryptRequestMatchesIndependentVectorAcrossVersions() {
    let payload = payload(b"1", b"hello", IV, b"aad", AES_GCM).unwrap();
    let mut expected = request(ProtocolVersion::Version14, ENCRYPT, &payload);
    assert_eq!(
        examples::bytes(examples::ENCRYPT_REQUEST_VERSION14),
        expected
    );
    expected[VERSION_MAJOR_VALUE_BYTE_OFFSET] = 2;
    expected[VERSION_MINOR_VALUE_BYTE_OFFSET] = 0;
    assert_eq!(
        expected,
        request(ProtocolVersion::Version20, ENCRYPT, &payload)
    );
    expected[VERSION_MINOR_VALUE_BYTE_OFFSET] = 1;
    assert_eq!(
        expected,
        request(ProtocolVersion::Version21, ENCRYPT, &payload)
    );
}

#[test]
fn testIndependentResponsesMapToExpectedFieldsAndReason() {
    let client = protocol_client(ProtocolVersion::Version14, None);
    let created = client
        .parse_response(
            &examples::bytes(examples::CREATE_RESPONSE_VERSION14),
            OPERATION_CREATE,
        )
        .unwrap();
    assert_eq!(b"1", &*created[&UNIQUE_IDENTIFIER].value);
    assert_eq!(
        OBJECT_TYPE_SYMMETRIC_KEY,
        ttlv::number(
            &created[&TAG_OBJECT_TYPE],
            TAG_OBJECT_TYPE,
            ttlv::ENUMERATION
        )
        .unwrap()
    );
    let encrypted = client
        .parse_response(
            &examples::bytes(examples::ENCRYPT_RESPONSE_VERSION14),
            ENCRYPT,
        )
        .unwrap();
    assert_eq!(b"1", &*encrypted[&UNIQUE_IDENTIFIER].value);
    assert_eq!(b"\x0B\xAD\xC0\xFF\xEE", &*encrypted[&DATA].value);
    assert_eq!([0; 16], *encrypted[&TAG].value);

    let denied = examples::bytes(examples::ENCRYPT_PERMISSION_DENIED_RESPONSE_VERSION14);
    let e = client.parse_response(&denied, ENCRYPT).unwrap_err();
    assert_eq!(
        Some(OperationFailed::new(REASON_PERMISSION_DENIED, true)),
        OperationFailed::of(&e)
    );
    assert!(!e.message.to_string_lossy().contains("Active state"));
}

#[test]
fn testGetExamplesPreserveWrappingFieldsAndRawAesKey() {
    let version = ProtocolVersion::Version14;
    let request = root(&examples::bytes(examples::GET_REQUEST_VERSION14), version);
    let number = |tag| {
        let item = find(&request, tag, version).unwrap();
        ttlv::number(&item, tag, ttlv::ENUMERATION).unwrap()
    };
    assert_eq!(OPERATION_GET, number(TAG_OPERATION));
    let identifier = find(&request, UNIQUE_IDENTIFIER, version).unwrap();
    assert_eq!(
        b"2",
        ttlv::require_type(&identifier, UNIQUE_IDENTIFIER, ttlv::TEXT).unwrap()
    );
    assert_eq!(MODE_NIST_KEY_WRAP, number(BLOCK_CIPHER_MODE));

    let response = root(&examples::bytes(examples::GET_RESPONSE_VERSION14), version);
    let material = find(&response, TAG_KEY_MATERIAL, version).unwrap();
    let expected: Vec<u8> = (0..32).collect();
    assert_eq!(
        expected,
        ttlv::require_type(&material, TAG_KEY_MATERIAL, ttlv::BYTES).unwrap()
    );
}
