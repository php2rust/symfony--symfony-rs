//! What the tests of the bridge share.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::url::bin2hex;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_kmip_key_management::kmip::request_client_interface::{
    AAD, CRYPTOGRAPHIC_PARAMETERS, DATA, DECRYPT, ENCRYPT, IV, TAG, UNIQUE_IDENTIFIER,
};
use php2rs_rustfony_kmip_key_management::kmip::stream_transport::Files;
use php2rs_rustfony_kmip_key_management::kmip::{
    Fields, Item, OperationFailed, ProtocolClient, ProtocolVersion, RequestClientInterface,
    StreamTransport, ttlv,
};
use symfony_key_management::crypto::hmac_sha256;
use symfony_key_management::exception::{Result, is_a};
use symfony_key_management::{DataKey, Dsn};

/// `expectException($class)`, with a class of the component or its parent.
#[track_caller]
pub fn assert_throws<T>(class: &str, result: Result<T>) -> Thrown {
    let Err(e) = result else {
        panic!("no exception, {class} expected");
    };
    assert!(is_a(&e, class), "{class} expected, got {e:?}");
    e
}

/// `expectException($class)` and `expectExceptionMessage($message)`.
#[track_caller]
pub fn assert_throws_message<T>(class: &str, message: &str, result: Result<T>) -> Thrown {
    let e = assert_throws(class, result);
    let given = e.message.to_string_lossy();
    assert!(
        given.contains(message),
        "{message:?} expected, got {given:?}"
    );
    e
}

/// `$dataKey->use(static fn (string $p): string => $p)`.
pub fn plaintext(data_key: &DataKey) -> Vec<u8> {
    data_key.use_key(|key| Ok(key.to_vec())).unwrap()
}

pub fn hex(data: &[u8]) -> String {
    String::from_utf8(bin2hex(data)).unwrap()
}

pub fn dsn(dsn: &str) -> Dsn {
    Dsn::from_string(dsn.as_bytes()).unwrap()
}

/// `new Dsn('kmip', $host, null, null, null, '', $options)`.
pub fn kmip_dsn<const N: usize>(host: &str, options: [(&str, Value); N]) -> Dsn {
    Dsn {
        host: Some(host.into()),
        options: PhpArray::from_iter(options),
        ..Dsn::new("kmip")
    }
}

type Handler = dyn Fn(i64, &Fields) -> Result<Vec<Item>> + Send + Sync;

/// The anonymous class that answers with a closure, which gets the items of
/// the payload.
struct Client(Box<Handler>);

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Client")
    }
}

impl RequestClientInterface for Client {
    fn request(&self, operation: i64, payload: &[u8]) -> Result<Fields> {
        let answer = (self.0)(operation, &by_tag(fields(payload)))?;
        Ok(by_tag(answer))
    }
}

fn fields(payload: &[u8]) -> Vec<Item> {
    ttlv::items(payload, ProtocolVersion::Version20).unwrap()
}

fn by_tag(items: Vec<Item>) -> Fields {
    items.into_iter().map(|item| (item.tag, item)).collect()
}

pub fn client(
    handler: impl Fn(i64, &Fields) -> Result<Vec<Item>> + Send + Sync + 'static,
) -> Arc<dyn RequestClientInterface> {
    Arc::new(Client(Box::new(handler)))
}

pub fn key(id: &str) -> Item {
    Item::new(UNIQUE_IDENTIFIER, ttlv::TEXT, id)
}

pub fn bytes(tag: u32, value: impl Into<Vec<u8>>) -> Item {
    Item::new(tag, ttlv::BYTES, value)
}

/// The authentication tag of the simple clients.
pub fn tag() -> Item {
    bytes(TAG, "t".repeat(16))
}

/// A client whose tag covers the data, the IV and the additional data.
/// It checks the parameters of a decryption when they are given.
pub fn authenticated_client(
    decryption_parameters: Option<&'static str>,
) -> Arc<dyn RequestClientInterface> {
    client(move |operation, fields| {
        if let Some(expected) = decryption_parameters
            && operation == DECRYPT
        {
            assert_eq!(expected, hex(&fields[&CRYPTOGRAPHIC_PARAMETERS].value));
        }
        let data = &fields[&DATA].value;
        let reversed: Vec<u8> = data.iter().rev().copied().collect();
        let encrypted = if operation == ENCRYPT {
            &reversed
        } else {
            data
        };
        let message = [&**encrypted, &fields[&IV].value, &fields[&AAD].value].concat();
        let expected = bytes(TAG, &hmac_sha256(&message, b"unit-test-key")[..16]);
        let answer = vec![key("key"), bytes(DATA, reversed)];
        if operation == ENCRYPT {
            return Ok([answer, vec![expected]].concat());
        }
        if fields[&TAG] != expected {
            return Err(OperationFailed::new(0x0a, true).into_thrown());
        }
        Ok(answer)
    })
}

/// A client for the messages only: its files do not exist.
pub fn protocol_client(
    version: ProtocolVersion,
    credentials: Option<(&str, &str)>,
) -> ProtocolClient {
    let files = Files {
        client_certificate: "/missing/cert".into(),
        client_private_key: "/missing/key".into(),
        certificate_authority: None,
    };
    let transport = StreamTransport::new("localhost", 5696, files, "localhost", None, 10.0);
    let (user, password) = credentials.unzip();
    ProtocolClient::new(
        transport,
        version,
        user.map(PhpString::from),
        password.map(PhpString::from).as_ref(),
    )
}
