//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\Tests\ProtocolClientTest.php.
//!
//! A Rust error holds no arguments of the calls, so there is no trace to
//! redact.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management Tests/ProtocolClientTest.php

use php2rs_rustfony_kmip_key_management::kmip::aead::{AES_GCM, payload};
use php2rs_rustfony_kmip_key_management::kmip::protocol_client::require_criticality_indicator;
use php2rs_rustfony_kmip_key_management::kmip::request_client_interface::{
    DATA, DECRYPT, ENCRYPT, IV, TAG, UNIQUE_IDENTIFIER,
};
use php2rs_rustfony_kmip_key_management::kmip::{
    Fields, Item, OperationFailed, ProtocolVersion, ttlv,
};
use rstest::rstest;
use symfony_key_management::exception::{RUNTIME, Result};

use crate::support::{assert_throws, assert_throws_message, hex, protocol_client};

const TAG_BATCH_COUNT: u32 = 0x42_000d;
const TAG_BATCH_ITEM: u32 = 0x42_000f;
const TAG_CRITICALITY_INDICATOR: u32 = 0x42_0026;
const TAG_MESSAGE_EXTENSION: u32 = 0x42_0051;
const TAG_OPERATION: u32 = 0x42_005c;
const TAG_PROTOCOL_VERSION: u32 = 0x42_0069;
const TAG_PROTOCOL_VERSION_MAJOR: u32 = 0x42_006a;
const TAG_PROTOCOL_VERSION_MINOR: u32 = 0x42_006b;
const TAG_REQUEST_MESSAGE: u32 = 0x42_0078;
const TAG_RESPONSE_HEADER: u32 = 0x42_007a;
const TAG_RESPONSE_MESSAGE: u32 = 0x42_007b;
const TAG_RESPONSE_PAYLOAD: u32 = 0x42_007c;
const TAG_RESULT_MESSAGE: u32 = 0x42_007d;
const TAG_RESULT_REASON: u32 = 0x42_007e;
const TAG_RESULT_STATUS: u32 = 0x42_007f;
const TAG_TIME_STAMP: u32 = 0x42_0092;
const TAG_UNIQUE_BATCH_ITEM_ID: u32 = 0x42_0093;
const TAG_VENDOR_EXTENSION: u32 = 0x42_009c;
const TAG_VENDOR_IDENTIFICATION: u32 = 0x42_009d;
const TAG_CORRELATION_VALUE: u32 = 0x42_00d6;
const TAG_ATTESTATION_TYPE: u32 = 0x42_00c7;
const TAG_NONCE: u32 = 0x42_00c8;
const TAG_NONCE_ID: u32 = 0x42_00c9;
const TAG_NONCE_VALUE: u32 = 0x42_00ca;
const TAG_CLIENT_CORRELATION_VALUE: u32 = 0x42_0105;
const TAG_SERVER_CORRELATION_VALUE: u32 = 0x42_0106;
const TAG_SERVER_HASHED_PASSWORD: u32 = 0x42_0155;
const TAG_UNKNOWN_TEST_FIELD: u32 = 0x42_0777;
const TAG_VENDOR_DEFINED_TEST_FIELD: u32 = 0x54_0001;
const REASON_PERMISSION_DENIED: i64 = 0x0c;
const REASON_GENERAL_FAILURE: i64 = 0x100;
const REASON_VENDOR_DEFINED: i64 = 0x8000_0002;
const REASON_ITEM_NOT_FOUND: i64 = 1;
const REASON_INVALID_MESSAGE: i64 = 4;
const STATUS_SUCCESS: u32 = 0;
const STATUS_OPERATION_FAILED: u32 = 1;
const STATUS_OPERATION_PENDING: u32 = 2;
const STATUS_OPERATION_UNDONE: u32 = 3;
const ITEM_HEADER_LENGTH: usize = 8;
const CRITICALITY_VALUE_LAST_BYTE_OFFSET: usize = 15;

/// `self::item($tag, $type, $value)`: an encoded item, also with a value
/// that its type does not permit.
fn item(tag: u32, kind: u8, value: impl AsRef<[u8]>) -> Vec<u8> {
    let value = value.as_ref();
    let mut item = tag.to_be_bytes()[1..].to_vec();
    item.push(kind);
    item.extend(u32::try_from(value.len()).unwrap().to_be_bytes());
    item.extend(value);
    item.resize(item.len().next_multiple_of(8), 0);
    item
}

fn text(tag: u32, value: &str) -> Vec<u8> {
    item(tag, ttlv::TEXT, value)
}

fn bytes(tag: u32, value: &[u8]) -> Vec<u8> {
    item(tag, ttlv::BYTES, value)
}

fn structure(tag: u32, children: &[Vec<u8>]) -> Vec<u8> {
    item(tag, ttlv::STRUCTURE, children.concat())
}

fn number(tag: u32, kind: u8, value: u32) -> Vec<u8> {
    item(tag, kind, value.to_be_bytes())
}

fn identifier() -> Vec<u8> {
    text(UNIQUE_IDENTIFIER, "key")
}

fn authentication_tag() -> Vec<u8> {
    bytes(TAG, &[b't'; 16])
}

/// `self::validEncryptPayload()`.
fn valid_payload() -> Vec<u8> {
    [identifier(), bytes(DATA, b""), authentication_tag()].concat()
}

/// The arguments of `self::response()`.
#[derive(Debug, Clone)]
struct Response {
    version: (u32, u32),
    operation: Option<i64>,
    status: u32,
    reason: Option<i64>,
    payload: Option<Vec<u8>>,
    header_extra: Vec<u8>,
    batch_extra: Vec<u8>,
    omit_timestamp: bool,
    batch_count: u32,
}

const VERSION_14: (u32, u32) = (1, 4);
const VERSION_20: (u32, u32) = (2, 0);

const fn numbers(version: ProtocolVersion) -> (u32, u32) {
    match version {
        ProtocolVersion::Version14 => VERSION_14,
        ProtocolVersion::Version20 => VERSION_20,
        ProtocolVersion::Version21 => (2, 1),
    }
}

/// A successful encryption in version 2.0.
fn success(payload: Vec<u8>) -> Response {
    Response {
        payload: Some(payload),
        ..result(STATUS_SUCCESS, None)
    }
}

/// An answer in version 2.0 without a payload.
fn result(status: u32, reason: Option<i64>) -> Response {
    Response {
        version: VERSION_20,
        operation: Some(ENCRYPT),
        status,
        reason,
        payload: None,
        header_extra: Vec::new(),
        batch_extra: Vec::new(),
        omit_timestamp: false,
        batch_count: 1,
    }
}

fn response_with_fields(header: Vec<u8>, batch: Vec<u8>) -> Vec<u8> {
    structure(
        TAG_RESPONSE_MESSAGE,
        &[
            structure(TAG_RESPONSE_HEADER, &[header]),
            structure(TAG_BATCH_ITEM, &[batch]),
        ],
    )
}

fn protocol_version((major, minor): (u32, u32)) -> Vec<u8> {
    structure(
        TAG_PROTOCOL_VERSION,
        &[
            number(TAG_PROTOCOL_VERSION_MAJOR, ttlv::INTEGER, major),
            number(TAG_PROTOCOL_VERSION_MINOR, ttlv::INTEGER, minor),
        ],
    )
}

fn time_stamp(kind: u8) -> Vec<u8> {
    item(TAG_TIME_STAMP, kind, [0, 0, 0, 0, 0, 0, 0, 1])
}

fn status(status: u32) -> Vec<u8> {
    number(TAG_RESULT_STATUS, ttlv::ENUMERATION, status)
}

impl Response {
    fn in_version(self, version: ProtocolVersion) -> Self {
        Self {
            version: numbers(version),
            ..self
        }
    }

    fn header(&self) -> Vec<u8> {
        let time_stamp = if self.omit_timestamp {
            Vec::new()
        } else {
            time_stamp(ttlv::DATE_TIME)
        };
        [
            protocol_version(self.version),
            time_stamp,
            self.header_extra.clone(),
            number(TAG_BATCH_COUNT, ttlv::INTEGER, self.batch_count),
        ]
        .concat()
    }

    fn batch(&self) -> Vec<u8> {
        let enumeration = |tag, value: i64| ttlv::integer(tag, value, ttlv::ENUMERATION).unwrap();
        let operation = self
            .operation
            .map(|value| enumeration(TAG_OPERATION, value));
        let reason = self
            .reason
            .map(|value| enumeration(TAG_RESULT_REASON, value));
        let payload = self
            .payload
            .as_ref()
            .map(|payload| item(TAG_RESPONSE_PAYLOAD, ttlv::STRUCTURE, payload));
        [
            operation.unwrap_or_default(),
            status(self.status),
            reason.unwrap_or_default(),
            payload.unwrap_or_default(),
            self.batch_extra.clone(),
        ]
        .concat()
    }

    fn frame(&self) -> Vec<u8> {
        response_with_fields(self.header(), self.batch())
    }

    /// The answer of the parser to a request for an encryption.
    fn parse(&self, version: ProtocolVersion) -> Result<Fields> {
        parse(version, &self.frame())
    }
}

/// `self::client($version)->parseResponse($frame, self::OPERATION_ENCRYPT)`.
fn parse(version: ProtocolVersion, frame: &[u8]) -> Result<Fields> {
    protocol_client(version, None).parse_response(frame, ENCRYPT)
}

#[track_caller]
fn assert_key(fields: Result<Fields>) {
    assert_eq!(b"key", &*fields.unwrap()[&UNIQUE_IDENTIFIER].value);
}

/// `str_replace($search, $replace, $subject)` of something that is there
/// once.
#[track_caller]
fn replace(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    let position = position(subject, search);
    let (before, rest) = subject.split_at(position);
    [before, replace, &rest[search.len()..]].concat()
}

#[track_caller]
fn position(subject: &[u8], search: &[u8]) -> usize {
    let mut windows = subject.windows(search.len());
    windows.position(|window| window == search).unwrap()
}

/// A message extension that is not critical.
fn extension(vendor: &str, content: Vec<u8>) -> Vec<u8> {
    structure(
        TAG_MESSAGE_EXTENSION,
        &[
            text(TAG_VENDOR_IDENTIFICATION, vendor),
            criticality(),
            structure(TAG_VENDOR_EXTENSION, &[content]),
        ],
    )
}

fn criticality() -> Vec<u8> {
    item(TAG_CRITICALITY_INDICATOR, ttlv::BOOLEAN, [0; 8])
}

#[rstest]
#[case::version_1_4(ProtocolVersion::Version14, "00000001", "00000004")]
#[case::version_2_0(ProtocolVersion::Version20, "00000002", "00000000")]
#[case::version_2_1(ProtocolVersion::Version21, "00000002", "00000001")]
fn testRequestHeaderHasTheSpecifiedBytes(
    #[case] version: ProtocolVersion,
    #[case] major: &str,
    #[case] minor: &str,
) {
    let frame = protocol_client(version, None)
        .build_request(ENCRYPT, b"")
        .unwrap();
    let expected = format!(
        "4200780100000060\
         4200770100000038\
         4200690100000020\
         42006a0200000004{major}00000000\
         42006b0200000004{minor}00000000\
         42000d02000000040000000100000000\
         42000f0100000018\
         42005c05000000040000001f00000000\
         4200790100000000"
    );
    assert_eq!(expected, hex(&frame));
}

#[rstest]
fn testCredentialsAreNestedAfterVersionAndBeforeBatchCount(
    #[values(
        ProtocolVersion::Version14,
        ProtocolVersion::Version20,
        ProtocolVersion::Version21
    )]
    version: ProtocolVersion,
) {
    let frame = protocol_client(version, Some(("é", "s€")))
        .build_request(ENCRYPT, b"")
        .unwrap();
    for (offset, expected) in [
        (0, "42007801000000a8"),
        (8, "4200770100000080"),
        (56, "42000c0100000040"),
        (64, "4200230100000038"),
        (72, "42002405000000040000000100000000"),
        (96, "4200990700000002c3a9000000000000"),
        (112, "4200a1070000000473e282ac00000000"),
        (128, "42000d02"),
    ] {
        assert_eq!(expected, hex(&frame[offset..][..expected.len() / 2]));
    }
}

#[test]
fn testBinarySuccessPayloadIsAccepted() {
    let payload = [identifier(), bytes(DATA, b"\0\xFF"), authentication_tag()];
    let fields = success(payload.concat()).parse(ProtocolVersion::Version20);
    assert_eq!(b"\0\xFF", &*fields.unwrap()[&DATA].value);
}

#[rstest]
fn testEncryptAndDecryptAcceptOptionalCorrelationValue(
    #[values(
        ProtocolVersion::Version14,
        ProtocolVersion::Version20,
        ProtocolVersion::Version21
    )]
    version: ProtocolVersion,
) {
    let decrypt = [
        identifier(),
        bytes(DATA, b"data"),
        bytes(TAG_CORRELATION_VALUE, b"\0stream"),
    ]
    .concat();
    let encrypt = [&*decrypt, &authentication_tag()].concat();
    for (operation, payload) in [(ENCRYPT, encrypt), (DECRYPT, decrypt)] {
        let response = Response {
            operation: Some(operation),
            ..success(payload).in_version(version)
        };
        let fields = protocol_client(version, None)
            .parse_response(&response.frame(), operation)
            .unwrap();
        assert_eq!(b"\0stream", &*fields[&TAG_CORRELATION_VALUE].value);
    }
}

#[test]
fn testCorrelationValueMustBeAByteString() {
    let payload = [
        identifier(),
        bytes(DATA, b"data"),
        text(TAG_CORRELATION_VALUE, "stream"),
        authentication_tag(),
    ];
    assert_throws(
        RUNTIME,
        success(payload.concat()).parse(ProtocolVersion::Version20),
    );
}

#[test]
fn testVersion14AcceptsAResultReasonOnSuccess() {
    let response = Response {
        version: VERSION_14,
        reason: Some(REASON_ITEM_NOT_FOUND),
        ..success(valid_payload())
    };
    assert_key(response.parse(ProtocolVersion::Version14));
}

#[rstest]
fn testDecryptSuccessRequiresUniqueIdentifier(
    #[values(
        ProtocolVersion::Version14,
        ProtocolVersion::Version20,
        ProtocolVersion::Version21
    )]
    version: ProtocolVersion,
) {
    let response = Response {
        operation: Some(DECRYPT),
        ..success(bytes(DATA, b"plaintext")).in_version(version)
    };
    assert_throws_message(
        RUNTIME,
        "Decrypt response",
        protocol_client(version, None).parse_response(&response.frame(), DECRYPT),
    );
}

#[rstest]
fn testEncryptAndDecryptPayloadUseTheSameFixedAesGcmFields(
    #[values(
        ProtocolVersion::Version14,
        ProtocolVersion::Version20,
        ProtocolVersion::Version21
    )]
    version: ProtocolVersion,
) {
    let payload = payload(b"key", b"\0A", &[1; 12], b"aad", AES_GCM).unwrap();
    let expected = "42009407000000036b65790000000000\
        42002b0100000040\
        42001105000000040000000900000000\
        42002805000000040000000300000000\
        4200cd02000000040000006000000000\
        4200ce02000000040000001000000000\
        4200c208000000020041000000000000\
        42003d080000000c01010101010101010101010100000000\
        4200fe08000000036161640000000000";
    assert_eq!(expected, hex(&payload));
    let client = protocol_client(version, None);
    let encrypt = client.build_request(ENCRYPT, &payload).unwrap();
    assert!(hex(&encrypt).ends_with(expected));
    let payload = [payload, bytes(TAG, &[2; 16])].concat();
    let decrypt = client.build_request(DECRYPT, &payload).unwrap();
    let expected = format!("{expected}4200ff0800000010{}", "02".repeat(16));
    assert!(hex(&decrypt).ends_with(&expected));
}

#[test]
fn testVendorDefinedFailureReasonIsPreservedOnBothIntegerArchitectures() {
    let response = Response {
        operation: Some(DECRYPT),
        ..result(STATUS_OPERATION_FAILED, Some(REASON_VENDOR_DEFINED))
    };
    let e = protocol_client(ProtocolVersion::Version20, None)
        .parse_response(&response.frame(), DECRYPT)
        .unwrap_err();
    assert_eq!(
        Some(OperationFailed::new(REASON_VENDOR_DEFINED, true)),
        OperationFailed::of(&e)
    );
    assert_eq!(
        "KMIP operation failed (reason 0x80000002).",
        e.message.to_string_lossy()
    );
}

#[rstest]
fn testSuccessAndFailureKeepTheSameMeaningAcrossVersions(
    #[values(
        ProtocolVersion::Version14,
        ProtocolVersion::Version20,
        ProtocolVersion::Version21
    )]
    version: ProtocolVersion,
) {
    assert_key(success(valid_payload()).in_version(version).parse(version));
    let denied = result(STATUS_OPERATION_FAILED, Some(REASON_PERMISSION_DENIED));
    let e = denied.in_version(version).parse(version).unwrap_err();
    assert_eq!(
        Some(OperationFailed::new(REASON_PERMISSION_DENIED, true)),
        OperationFailed::of(&e)
    );
}

#[test]
fn testOuterFailureWithNoOperationIsOperational() {
    let response = Response {
        version: (1, 0),
        operation: None,
        batch_extra: text(TAG_RESULT_MESSAGE, "server secret"),
        ..result(STATUS_OPERATION_FAILED, Some(REASON_INVALID_MESSAGE))
    };
    let e = response.parse(ProtocolVersion::Version20).unwrap_err();
    assert_eq!(
        Some(OperationFailed::new(REASON_INVALID_MESSAGE, false)),
        OperationFailed::of(&e)
    );
    assert!(!e.message.to_string_lossy().contains("server secret"));

    let response = Response {
        operation: None,
        ..result(STATUS_OPERATION_FAILED, Some(REASON_GENERAL_FAILURE))
    };
    let e = protocol_client(ProtocolVersion::Version20, None)
        .parse_response(&response.frame(), DECRYPT)
        .unwrap_err();
    assert!(!OperationFailed::of(&e).unwrap().has_operation);
}

/// A success with more fields in its header.
fn with_header(extra: Vec<u8>) -> Response {
    Response {
        header_extra: extra,
        ..success(valid_payload())
    }
}

#[rstest]
#[case::wrong_success_version(Response { version: VERSION_14, ..success(valid_payload()) })]
#[case::wrong_operation(Response { operation: Some(DECRYPT), ..success(valid_payload()) })]
#[case::no_operation_on_success(Response { operation: None, ..success(valid_payload()) })]
#[case::unknown_header_field(with_header(text(TAG_UNKNOWN_TEST_FIELD, "x")))]
#[case::duplicate_header_field(with_header(number(TAG_BATCH_COUNT, ttlv::INTEGER, 1)))]
#[case::failure_without_reason(result(STATUS_OPERATION_FAILED, None))]
#[case::pending_result(result(STATUS_OPERATION_PENDING, None))]
#[case::undone_result(result(STATUS_OPERATION_UNDONE, None))]
#[case::failure_at_unrelated_version(Response {
    version: VERSION_14,
    operation: None,
    ..result(STATUS_OPERATION_FAILED, Some(REASON_INVALID_MESSAGE))
})]
#[case::header_out_of_order(with_header(
    [text(TAG_CLIENT_CORRELATION_VALUE, "client"), structure(TAG_NONCE, &[])].concat()
))]
#[case::batch_out_of_order(Response {
    batch_extra: bytes(TAG_UNIQUE_BATCH_ITEM_ID, b"id"),
    ..success(valid_payload())
})]
#[case::reason_on_success(Response {
    reason: Some(REASON_ITEM_NOT_FOUND),
    ..success(valid_payload())
})]
#[case::empty_nonce(with_header(structure(TAG_NONCE, &[])))]
#[case::missing_time_stamp(Response { omit_timestamp: true, ..success(valid_payload()) })]
#[case::two_batches_declared(Response { batch_count: 2, ..success(valid_payload()) })]
#[case::duplicate_payload_field(success([valid_payload(), bytes(DATA, b"again")].concat()))]
fn testInvalidResponseIsRejected(#[case] response: Response) {
    assert_throws(RUNTIME, response.parse(ProtocolVersion::Version20));
}

#[test]
fn testOptionalHeaderAndNoncriticalExtensionAreAccepted() {
    let content = text(TAG_VENDOR_DEFINED_TEST_FIELD, "anything");
    let response = Response {
        batch_extra: extension("vendor", content),
        ..with_header(text(TAG_CLIENT_CORRELATION_VALUE, "client"))
    };
    let mut frame = response.frame();
    assert_key(parse(ProtocolVersion::Version20, &frame));

    let critical = position(&frame, &criticality());
    frame[critical + CRITICALITY_VALUE_LAST_BYTE_OFFSET] = 1;
    assert_throws_message(
        RUNTIME,
        "critical",
        parse(ProtocolVersion::Version20, &frame),
    );
}

#[rstest]
fn testDateTimeExtendedInVendorExtensionRespectsProtocolVersion(
    #[values(
        ProtocolVersion::Version14,
        ProtocolVersion::Version20,
        ProtocolVersion::Version21
    )]
    version: ProtocolVersion,
) {
    let content = item(
        TAG_VENDOR_DEFINED_TEST_FIELD,
        ttlv::DATE_TIME_EXTENDED,
        [0, 0, 0, 0, 0, 0x0f, 0x42, 0x41],
    );
    let response = Response {
        batch_extra: extension("vendor", content),
        ..success(valid_payload()).in_version(version)
    };
    let fields = response.parse(version);
    if version == ProtocolVersion::Version14 {
        assert_throws(RUNTIME, fields);
    } else {
        assert_key(fields);
    }
}

#[rstest]
fn testResponseHeaderTimeStampAlwaysRequiresLegacyDateTime(
    #[values(
        ProtocolVersion::Version14,
        ProtocolVersion::Version20,
        ProtocolVersion::Version21
    )]
    version: ProtocolVersion,
) {
    let frame = success(valid_payload()).in_version(version).frame();
    let frame = replace(
        &frame,
        &time_stamp(ttlv::DATE_TIME),
        &time_stamp(ttlv::DATE_TIME_EXTENDED),
    );
    assert_throws(RUNTIME, parse(version, &frame));
}

#[test]
fn testAllDefinedOptionalResponseHeaderFieldsAreAccepted() {
    let nonce = [
        bytes(TAG_NONCE_ID, b"id"),
        bytes(TAG_NONCE_VALUE, b"server"),
    ];
    let extra = [
        structure(TAG_NONCE, &nonce),
        bytes(TAG_SERVER_HASHED_PASSWORD, b"hash"),
        number(TAG_ATTESTATION_TYPE, ttlv::ENUMERATION, 1),
        text(TAG_CLIENT_CORRELATION_VALUE, "client"),
        text(TAG_SERVER_CORRELATION_VALUE, "server"),
    ];
    assert_key(with_header(extra.concat()).parse(ProtocolVersion::Version20));
}

#[test]
fn testWrongRootAndGarbageAreRejected() {
    let frame = success(Vec::new()).frame();
    for malformed in [
        item(
            TAG_REQUEST_MESSAGE,
            ttlv::STRUCTURE,
            &frame[ITEM_HEADER_LENGTH..],
        ),
        [&*frame, b"\0"].concat(),
    ] {
        assert_throws(RUNTIME, parse(ProtocolVersion::Version20, &malformed));
    }
}

/// A header whose version has no minor number.
fn header_without_minor_version() -> Vec<u8> {
    let major = number(TAG_PROTOCOL_VERSION_MAJOR, ttlv::INTEGER, 2);
    replace(
        &success(Vec::new()).header(),
        &protocol_version(VERSION_20),
        &structure(TAG_PROTOCOL_VERSION, &[major]),
    )
}

#[rstest]
#[case::oversized_frame(
    vec![b'x'; ttlv::MAX_FRAME + 1],
    "KMIP response exceeds the maximum frame size."
)]
#[case::multiple_roots(
    structure(TAG_RESPONSE_MESSAGE, &[]).repeat(2),
    "Invalid KMIP response message."
)]
#[case::missing_batch_item(
    structure(TAG_RESPONSE_MESSAGE, &[structure(TAG_RESPONSE_HEADER, &[])]),
    "KMIP response must contain one batch item."
)]
#[case::missing_version_minor(
    response_with_fields(header_without_minor_version(), success(Vec::new()).batch()),
    "Invalid KMIP response version."
)]
#[case::missing_result_status(
    response_with_fields(
        success(Vec::new()).header(),
        replace(&success(Vec::new()).batch(), &status(STATUS_SUCCESS), b"")
    ),
    "Missing KMIP result status."
)]
#[case::incomplete_extension(
    Response {
        batch_extra: structure(
            TAG_MESSAGE_EXTENSION,
            &[text(TAG_VENDOR_IDENTIFICATION, "vendor")]
        ),
        ..success(Vec::new())
    }
    .frame(),
    "Malformed KMIP message extension."
)]
fn testMalformedResponseEnvelopeIsRejected(#[case] frame: Vec<u8>, #[case] message: &str) {
    assert_throws_message(RUNTIME, message, parse(ProtocolVersion::Version20, &frame));
}

#[rstest]
#[case::pending(
    STATUS_OPERATION_PENDING,
    "KMIP operation is pending, which this client does not support."
)]
#[case::undone(STATUS_OPERATION_UNDONE, "KMIP operation was undone.")]
fn testUnsupportedResultStatusIsReportedClearly(#[case] status: u32, #[case] message: &str) {
    assert_throws_message(
        RUNTIME,
        message,
        result(status, None).parse(ProtocolVersion::Version20),
    );
}

#[test]
fn testVersion14RejectsServerHashedPasswordInResponseHeader() {
    let response = Response {
        version: VERSION_14,
        header_extra: bytes(TAG_SERVER_HASHED_PASSWORD, b"hash"),
        ..success(Vec::new())
    };
    assert_throws_message(
        RUNTIME,
        "KMIP response header field is unavailable in this protocol version.",
        response.parse(ProtocolVersion::Version14),
    );
}

#[test]
fn testUniqueBatchItemIdentifierIsAccepted() {
    let response = success(valid_payload());
    let status = status(STATUS_SUCCESS);
    let identified = [bytes(TAG_UNIQUE_BATCH_ITEM_ID, b"id"), status.clone()].concat();
    let batch = replace(&response.batch(), &status, &identified);
    let frame = response_with_fields(response.header(), batch);
    assert_key(parse(ProtocolVersion::Version20, &frame));
}

#[rstest]
#[case::short_boolean(b"\0\0\0\0\0\0\0")]
#[case::nonzero_leading_byte(b"\x01\0\0\0\0\0\0\0")]
#[case::value_other_than_zero_or_one(b"\0\0\0\0\0\0\0\x02")]
fn testProtocolClientRejectsMalformedCriticalityIndicators(#[case] value: &[u8]) {
    let field = Item::new(TAG_CRITICALITY_INDICATOR, ttlv::BOOLEAN, value);
    assert_throws_message(
        RUNTIME,
        "Malformed KMIP criticality indicator.",
        require_criticality_indicator(&field),
    );
}

#[rstest]
#[case::missing_identifier(
    &[bytes(DATA, b"plaintext"), authentication_tag()],
    "Missing KMIP Encrypt response field."
)]
#[case::missing_data(
    &[identifier(), authentication_tag()],
    "Missing KMIP Encrypt response field."
)]
#[case::missing_authentication_tag(
    &[identifier(), bytes(DATA, b"plaintext")],
    "Missing KMIP Encrypt response field."
)]
#[case::wrong_iv_type(
    &[
        identifier(),
        bytes(DATA, b"plaintext"),
        number(IV, ttlv::ENUMERATION, 1),
        authentication_tag(),
    ],
    "Unexpected KMIP tag or type."
)]
fn testEncryptResponseRequiresAuthenticatedFields(
    #[case] payload: &[Vec<u8>],
    #[case] message: &str,
) {
    assert_throws_message(
        RUNTIME,
        message,
        success(payload.concat()).parse(ProtocolVersion::Version20),
    );
}

/// A success with the extension of a vendor.
fn with_vendor(vendor: &str) -> Response {
    Response {
        batch_extra: extension(vendor, text(TAG_VENDOR_DEFINED_TEST_FIELD, "data")),
        ..success(valid_payload())
    }
}

#[test]
fn testVersion14AcceptsUnrestrictedVendorIdentification() {
    let response = with_vendor("vendor-name");
    let version = ProtocolVersion::Version14;
    assert_key(response.clone().in_version(version).parse(version));
    assert_throws(RUNTIME, response.parse(ProtocolVersion::Version20));
}

#[test]
fn testInvalidVendorIdentificationIsRejected() {
    assert_throws(
        RUNTIME,
        with_vendor("vendor!").parse(ProtocolVersion::Version20),
    );
}
