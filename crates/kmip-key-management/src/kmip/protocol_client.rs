//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\Kmip\ProtocolClient.php.
//!
//! A request has one batch item, the selected version and, when the DSN has
//! them, a user name and a password in its header. An answer is checked:
//! its version, the fields that it must have and their order, the number of
//! batch items and the result. A success has to name the operation of the
//! request; a failure may leave it out. What the payload of an encryption
//! says is checked by [`Aead`](crate::kmip::Aead).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management Kmip/ProtocolClient.php

use std::fmt;

use php2rs_compatibility_tools::value::PhpString;
use symfony_key_management::exception::{Result, runtime};
use symfony_key_management::key_material::KeyMaterial;
use zeroize::Zeroizing;

use crate::kmip::failure::OperationFailed;
use crate::kmip::protocol_version::ProtocolVersion;
use crate::kmip::request_client_interface::{
    DATA, DECRYPT, ENCRYPT, Fields, IV, RequestClientInterface, TAG, UNIQUE_IDENTIFIER,
};
use crate::kmip::stream_transport::StreamTransport;
use crate::kmip::ttlv::{self, Item};

const ASYNCHRONOUS_CORRELATION_VALUE: u32 = 0x42_0006;
const AUTHENTICATION: u32 = 0x42_000c;
const BATCH_COUNT: u32 = 0x42_000d;
const BATCH_ITEM: u32 = 0x42_000f;
const CREDENTIAL: u32 = 0x42_0023;
const CREDENTIAL_TYPE: u32 = 0x42_0024;
const CREDENTIAL_VALUE: u32 = 0x42_0025;
const CRITICALITY_INDICATOR: u32 = 0x42_0026;
const MESSAGE_EXTENSION: u32 = 0x42_0051;
const OBJECT_TYPE: u32 = 0x42_0057;
const OPERATION: u32 = 0x42_005c;
const PROTOCOL_VERSION: u32 = 0x42_0069;
const PROTOCOL_VERSION_MAJOR: u32 = 0x42_006a;
const PROTOCOL_VERSION_MINOR: u32 = 0x42_006b;
const REQUEST_HEADER: u32 = 0x42_0077;
const REQUEST_MESSAGE: u32 = 0x42_0078;
const REQUEST_PAYLOAD: u32 = 0x42_0079;
const RESPONSE_HEADER: u32 = 0x42_007a;
const RESPONSE_MESSAGE: u32 = 0x42_007b;
const RESPONSE_PAYLOAD: u32 = 0x42_007c;
const RESULT_MESSAGE: u32 = 0x42_007d;
const RESULT_REASON: u32 = 0x42_007e;
const RESULT_STATUS: u32 = 0x42_007f;
const TIME_STAMP: u32 = 0x42_0092;
const UNIQUE_BATCH_ITEM_ID: u32 = 0x42_0093;
const USERNAME: u32 = 0x42_0099;
const VENDOR_EXTENSION: u32 = 0x42_009c;
const VENDOR_IDENTIFICATION: u32 = 0x42_009d;
const PASSWORD: u32 = 0x42_00a1;
const ATTESTATION_TYPE: u32 = 0x42_00c7;
const NONCE: u32 = 0x42_00c8;
const NONCE_ID: u32 = 0x42_00c9;
const NONCE_VALUE: u32 = 0x42_00ca;
const CORRELATION_VALUE: u32 = 0x42_00d6;
const CLIENT_CORRELATION_VALUE: u32 = 0x42_0105;
const SERVER_CORRELATION_VALUE: u32 = 0x42_0106;
const SERVER_HASHED_PASSWORD: u32 = 0x42_0155;

const CREATE: i64 = 1;
const USERNAME_AND_PASSWORD: i64 = 1;
const STATUS_SUCCESS: i64 = 0;
const STATUS_OPERATION_FAILED: i64 = 1;
const STATUS_OPERATION_PENDING: i64 = 2;
const STATUS_OPERATION_UNDONE: i64 = 3;
/// Some servers answer an outer failure in version 1.0.
const LEGACY_ERROR_VERSION: &str = "1.0";

/// The fields of the header of an answer, in their order.
const RESPONSE_HEADER_FIELDS: &[u32] = &[
    PROTOCOL_VERSION,
    TIME_STAMP,
    NONCE,
    SERVER_HASHED_PASSWORD,
    ATTESTATION_TYPE,
    CLIENT_CORRELATION_VALUE,
    SERVER_CORRELATION_VALUE,
    BATCH_COUNT,
];
/// The fields of a batch item of an answer, in their order.
const RESPONSE_BATCH_FIELDS: &[u32] = &[
    OPERATION,
    UNIQUE_BATCH_ITEM_ID,
    RESULT_STATUS,
    RESULT_REASON,
    RESULT_MESSAGE,
    ASYNCHRONOUS_CORRELATION_VALUE,
    RESPONSE_PAYLOAD,
    MESSAGE_EXTENSION,
];

/// `final class ProtocolClient implements RequestClientInterface`.
pub struct ProtocolClient {
    transport: StreamTransport,
    version: ProtocolVersion,
    username: Option<PhpString>,
    password: Option<KeyMaterial>,
}

impl fmt::Debug for ProtocolClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProtocolClient")
            .field("transport", &self.transport)
            .field("version", &self.version)
            .field("username", &self.username)
            .finish_non_exhaustive()
    }
}

/// `fields($items, $allowed, $repeatable)`: the items by their tag, which
/// come in the order of `allowed`. The last item of a repeated tag stays.
fn fields(items: Vec<Item>, allowed: &[u32], repeatable: Option<u32>) -> Result<Fields> {
    let mut fields = Fields::new();
    let mut previous = 0;
    for item in items {
        let is_repeatable = repeatable == Some(item.tag);
        let position = allowed
            .iter()
            .position(|&tag| tag == item.tag)
            .filter(|&position| position >= previous)
            .filter(|_| is_repeatable || !fields.contains_key(&item.tag));
        previous = position
            .ok_or_else(|| runtime(format!("Unknown or duplicate KMIP field 0x{:X}.", item.tag)))?;
        if is_repeatable {
            ttlv::number(&item, item.tag, ttlv::ENUMERATION)?;
        }
        fields.insert(item.tag, item);
    }
    Ok(fields)
}

/// `Ttlv::requireType()`, for a field that can be absent.
fn check_type(fields: &Fields, tag: u32, kind: u8) -> Result<()> {
    if let Some(field) = fields.get(&tag) {
        ttlv::require_type(field, tag, kind)?;
    }
    Ok(())
}

/// `requireCriticalityIndicator($field)`: whether the extension is
/// critical.
///
/// # Errors
///
/// `RuntimeException` for an item that is no Boolean.
pub fn require_criticality_indicator(field: &Item) -> Result<bool> {
    match ttlv::require_type(field, CRITICALITY_INDICATOR, ttlv::BOOLEAN)? {
        [0, 0, 0, 0, 0, 0, 0, 0] => Ok(false),
        [0, 0, 0, 0, 0, 0, 0, 1] => Ok(true),
        _ => Err(runtime("Malformed KMIP criticality indicator.")),
    }
}

impl ProtocolClient {
    /// `ProtocolClient::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\Kmip\\Kmip\\ProtocolClient";

    /// `new ProtocolClient($transport, $version, $username, $password)`.
    pub fn new(
        transport: StreamTransport,
        version: ProtocolVersion,
        username: Option<PhpString>,
        password: Option<&PhpString>,
    ) -> Self {
        Self {
            transport,
            version,
            username,
            password: password.map(|password| KeyMaterial::new(password.as_bytes().to_vec())),
        }
    }

    /// The field Authentication, or nothing without a user name.
    fn authentication(&self) -> Result<Vec<u8>> {
        let Some(username) = &self.username else {
            return Ok(Vec::new());
        };
        let password = self.password.as_ref().and_then(KeyMaterial::get);
        let password = password.unwrap_or_default();
        let value = Zeroizing::new(
            [
                ttlv::text(USERNAME, username.as_bytes())?,
                ttlv::text(PASSWORD, &password)?,
            ]
            .concat(),
        );
        let credential = [
            ttlv::integer(CREDENTIAL_TYPE, USERNAME_AND_PASSWORD, ttlv::ENUMERATION)?,
            ttlv::structure(CREDENTIAL_VALUE, &value)?,
        ]
        .concat();
        ttlv::structure(AUTHENTICATION, &ttlv::structure(CREDENTIAL, &credential)?)
    }

    /// `buildRequest($operation, $payload)`: the frame of a request.
    ///
    /// # Errors
    ///
    /// `RuntimeException` for a name or a password that is not UTF-8,
    /// `FrameTooLarge` for a payload that does not fit in one frame.
    pub fn build_request(&self, operation: i64, payload: &[u8]) -> Result<Vec<u8>> {
        let (major, minor) = self.version.numbers();
        let version = [
            ttlv::integer(PROTOCOL_VERSION_MAJOR, major, ttlv::INTEGER)?,
            ttlv::integer(PROTOCOL_VERSION_MINOR, minor, ttlv::INTEGER)?,
        ]
        .concat();
        let header = [
            ttlv::structure(PROTOCOL_VERSION, &version)?,
            self.authentication()?,
            ttlv::integer(BATCH_COUNT, 1, ttlv::INTEGER)?,
        ]
        .concat();
        let batch = [
            ttlv::integer(OPERATION, operation, ttlv::ENUMERATION)?,
            ttlv::structure(REQUEST_PAYLOAD, payload)?,
        ]
        .concat();
        let message = [
            ttlv::structure(REQUEST_HEADER, &header)?,
            ttlv::structure(BATCH_ITEM, &batch)?,
        ]
        .concat();
        ttlv::structure(REQUEST_MESSAGE, &message)
    }

    /// `parseResponse($frame, $expectedOperation)`: the items of the
    /// payload.
    ///
    /// # Errors
    ///
    /// [`OperationFailed`] for a failure that the server reports,
    /// `RuntimeException` for an answer that is not as KMIP says.
    pub fn parse_response(&self, frame: &[u8], expected_operation: i64) -> Result<Fields> {
        if frame.len() > ttlv::MAX_FRAME {
            return Err(runtime("KMIP response exceeds the maximum frame size."));
        }
        let outer = ttlv::items(frame, self.version)?;
        let [root] = &*outer else {
            return Err(runtime("Invalid KMIP response message."));
        };
        let message = ttlv::children(root, RESPONSE_MESSAGE, self.version)?;
        let [header, batch] = &*message else {
            return Err(runtime("KMIP response must contain one batch item."));
        };
        let version = self.parse_header(header)?;

        let batch = ttlv::children(batch, BATCH_ITEM, self.version)?;
        let batch = fields(batch, RESPONSE_BATCH_FIELDS, None)?;
        let payload = self.parse_batch(&batch, &version, expected_operation)?;
        self.parse_payload(payload, expected_operation)
    }

    /// The version that the header of an answer names.
    fn parse_header(&self, header: &Item) -> Result<String> {
        let items = ttlv::children(header, RESPONSE_HEADER, self.version)?;
        let header = fields(items, RESPONSE_HEADER_FIELDS, Some(ATTESTATION_TYPE))?;
        let required = [PROTOCOL_VERSION, TIME_STAMP, BATCH_COUNT].map(|tag| header.get(&tag));
        let [Some(version), Some(time_stamp), Some(batch_count)] = required else {
            return Err(runtime("Missing KMIP response header field."));
        };
        let version = ttlv::children(version, PROTOCOL_VERSION, self.version)?;
        let version = fields(
            version,
            &[PROTOCOL_VERSION_MAJOR, PROTOCOL_VERSION_MINOR],
            None,
        )?;
        let (Some(major), Some(minor)) = (
            version.get(&PROTOCOL_VERSION_MAJOR),
            version.get(&PROTOCOL_VERSION_MINOR),
        ) else {
            return Err(runtime("Invalid KMIP response version."));
        };
        let version = format!(
            "{}.{}",
            ttlv::number(major, PROTOCOL_VERSION_MAJOR, ttlv::INTEGER)?,
            ttlv::number(minor, PROTOCOL_VERSION_MINOR, ttlv::INTEGER)?
        );
        if time_stamp.kind != ttlv::DATE_TIME || time_stamp.value.len() != 8 {
            return Err(runtime("Invalid KMIP response time stamp."));
        }
        if ttlv::number(batch_count, BATCH_COUNT, ttlv::INTEGER)? != 1 {
            return Err(runtime("Invalid KMIP response batch count."));
        }

        if let Some(nonce) = header.get(&NONCE) {
            let nonce = ttlv::children(nonce, NONCE, self.version)?;
            let nonce = fields(nonce, &[NONCE_ID, NONCE_VALUE], None)?;
            if nonce.len() != 2 {
                return Err(runtime("Malformed KMIP response nonce."));
            }
            check_type(&nonce, NONCE_ID, ttlv::BYTES)?;
            check_type(&nonce, NONCE_VALUE, ttlv::BYTES)?;
        }
        if header.contains_key(&SERVER_HASHED_PASSWORD)
            && self.version == ProtocolVersion::Version14
        {
            return Err(runtime(
                "KMIP response header field is unavailable in this protocol version.",
            ));
        }
        check_type(&header, SERVER_HASHED_PASSWORD, ttlv::BYTES)?;
        // `fields()` has checked the attestation types
        check_type(&header, CLIENT_CORRELATION_VALUE, ttlv::TEXT)?;
        check_type(&header, SERVER_CORRELATION_VALUE, ttlv::TEXT)?;
        Ok(version)
    }

    /// The item with the payload of a batch item that reports a success.
    fn parse_batch<'a>(
        &self,
        batch: &'a Fields,
        version: &str,
        expected_operation: i64,
    ) -> Result<&'a Item> {
        let status = batch
            .get(&RESULT_STATUS)
            .ok_or_else(|| runtime("Missing KMIP result status."))?;
        let status = ttlv::number(status, RESULT_STATUS, ttlv::ENUMERATION)?;
        let operation = batch.get(&OPERATION);
        if let Some(operation) = operation
            && ttlv::number(operation, OPERATION, ttlv::ENUMERATION)? != expected_operation
        {
            return Err(runtime(
                "KMIP response operation does not match the request.",
            ));
        }
        check_type(batch, RESULT_MESSAGE, ttlv::TEXT)?;
        check_type(batch, UNIQUE_BATCH_ITEM_ID, ttlv::BYTES)?;
        if let Some(extension) = batch.get(&MESSAGE_EXTENSION) {
            self.check_extension(extension)?;
        }

        let reason = batch.get(&RESULT_REASON);
        let payload = batch.get(&RESPONSE_PAYLOAD);
        let is_version = version == self.version.value();
        match status {
            STATUS_OPERATION_FAILED => {
                let is_legacy = version == LEGACY_ERROR_VERSION;
                let reason = reason
                    .filter(|_| payload.is_none())
                    .filter(|_| is_version || is_legacy && operation.is_none())
                    .ok_or_else(|| runtime("Malformed KMIP operation failure."))?;
                let reason = ttlv::number(reason, RESULT_REASON, ttlv::ENUMERATION)?;
                return Err(OperationFailed::new(reason, operation.is_some()).into_thrown());
            }
            STATUS_OPERATION_PENDING => {
                return Err(runtime(
                    "KMIP operation is pending, which this client does not support.",
                ));
            }
            STATUS_OPERATION_UNDONE => return Err(runtime("KMIP operation was undone.")),
            _ => {}
        }
        // Only version 1.4 has a reason with a success
        let is_version14 = version == ProtocolVersion::Version14.value();
        if let Some(reason) = reason
            && status == STATUS_SUCCESS
            && is_version14
        {
            ttlv::number(reason, RESULT_REASON, ttlv::ENUMERATION)?;
        }
        payload
            .filter(|_| status == STATUS_SUCCESS && is_version && operation.is_some())
            .filter(|_| reason.is_none() || is_version14)
            .filter(|_| {
                !batch.contains_key(&RESULT_MESSAGE)
                    && !batch.contains_key(&ASYNCHRONOUS_CORRELATION_VALUE)
            })
            .ok_or_else(|| runtime("Malformed KMIP operation success."))
    }

    /// The items of a payload, checked for the operations of the bridge.
    fn parse_payload(&self, payload: &Item, operation: i64) -> Result<Fields> {
        let allowed: &[u32] = match operation {
            CREATE => &[OBJECT_TYPE, UNIQUE_IDENTIFIER],
            ENCRYPT => &[UNIQUE_IDENTIFIER, DATA, IV, CORRELATION_VALUE, TAG],
            DECRYPT => &[UNIQUE_IDENTIFIER, DATA, CORRELATION_VALUE],
            _ => &[UNIQUE_IDENTIFIER],
        };
        let items = ttlv::children(payload, RESPONSE_PAYLOAD, self.version)?;
        let payload = fields(items, allowed, None)?;
        let (required, missing): (&[u32], _) = match operation {
            ENCRYPT => (
                &[UNIQUE_IDENTIFIER, DATA, TAG],
                "Missing KMIP Encrypt response field.",
            ),
            DECRYPT => (
                &[UNIQUE_IDENTIFIER, DATA],
                "Missing KMIP Decrypt response field.",
            ),
            _ => (&[], ""),
        };
        if !required.is_empty() {
            if !required.iter().all(|tag| payload.contains_key(tag)) {
                return Err(runtime(missing));
            }
            check_type(&payload, UNIQUE_IDENTIFIER, ttlv::TEXT)?;
            for tag in [DATA, TAG, IV] {
                check_type(&payload, tag, ttlv::BYTES)?;
            }
        }
        check_type(&payload, CORRELATION_VALUE, ttlv::BYTES)?;
        Ok(payload)
    }

    /// `checkExtension($extension)`: an extension that is not critical can
    /// be ignored.
    fn check_extension(&self, extension: &Item) -> Result<()> {
        let items = ttlv::children(extension, MESSAGE_EXTENSION, self.version)?;
        let allowed = [
            VENDOR_IDENTIFICATION,
            CRITICALITY_INDICATOR,
            VENDOR_EXTENSION,
        ];
        let fields = fields(items, &allowed, None)?;
        let [Some(vendor), Some(critical), Some(content)] = allowed.map(|tag| fields.get(&tag))
        else {
            return Err(runtime("Malformed KMIP message extension."));
        };
        // A text item is UTF-8. KMIP 2 limits the characters.
        let vendor = ttlv::require_type(vendor, VENDOR_IDENTIFICATION, ttlv::TEXT)?;
        let is_plain = vendor
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_.".contains(byte));
        if vendor.is_empty() || self.version != ProtocolVersion::Version14 && !is_plain {
            return Err(runtime("Invalid KMIP vendor identification."));
        }
        let is_critical = require_criticality_indicator(critical)?;
        ttlv::children(content, VENDOR_EXTENSION, self.version)?;
        if is_critical {
            return Err(runtime("Unsupported critical KMIP message extension."));
        }
        Ok(())
    }
}

impl RequestClientInterface for ProtocolClient {
    fn request(&self, operation: i64, payload: &[u8]) -> Result<Fields> {
        let request = Zeroizing::new(self.build_request(operation, payload)?);
        let response = Zeroizing::new(self.transport.exchange(&request)?);
        self.parse_response(&response, operation)
    }
}
