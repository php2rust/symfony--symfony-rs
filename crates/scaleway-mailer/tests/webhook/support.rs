//! What the tests of the Scaleway request parser share: the upstream test
//! keys and certificates (`tests/fixtures`) and signed requests.
//!
//! Upstream: none

use std::path::PathBuf;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use rsa::PrivateKey;
use rsa::pkcs1v15::SigningKey;
use rsa::pkcs8::DecodePrivateKey as _;
use rsa::signature::{SignatureEncoding as _, Signer as _};
use sha1::Sha1;
use sha2::Sha256;
use symfony_http_client::{
    HttpClientInterface, MockHttpClient, MockResponse, ResponseFactory, Returned,
};
use symfony_http_foundation::request::{Create, Request};

pub const TOPIC_ARN: &str = "arn:scw:sns:fr-par:project-8c8bfa06:mailer-events";
pub const CERT_URL: &str = "https://messaging.s3.fr-par.scw.cloud/certs/cert-11111111.pem";
/// The time of [`TIMESTAMP`].
pub const NOW: i64 = 1_768_473_001;
pub const TIMESTAMP: &str = "2026-01-15T10:30:01.000Z";

/// `__DIR__.'/Fixtures/'.$name`.
pub fn path(name: &str) -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "tests", "fixtures", name]
        .iter()
        .collect()
}

/// `file_get_contents(__DIR__.'/Fixtures/'.$name)`.
pub fn fixture(name: &str) -> String {
    std::fs::read_to_string(path(name)).expect("a fixture")
}

/// `new MockHttpClient(static fn ($method, $url) => new MockResponse($answer($method, $url)))`.
pub fn client(
    answer: impl Fn(&str, &str) -> String + Send + Sync + 'static,
) -> Arc<dyn HttpClientInterface> {
    Arc::new(MockHttpClient::new(
        ResponseFactory::callback(move |method, url, _| {
            let body = answer(method, &String::from_utf8_lossy(url));
            Ok(Returned::from(MockResponse::new(body, PhpArray::new())))
        }),
        None,
    ))
}

/// `openssl_sign($data, $signature, file_get_contents($key), $algo)`.
fn sign(data: &str, key: &str, sha1: bool) -> Vec<u8> {
    let key = PrivateKey::from_pkcs8_pem(&fixture(key)).expect("a private key");
    if sha1 {
        SigningKey::<Sha1>::new(key).sign(data.as_bytes()).to_vec()
    } else {
        SigningKey::<Sha256>::new(key)
            .sign(data.as_bytes())
            .to_vec()
    }
}

/// `openssl_sign()` over the envelope's `keys`, and `$envelope['Signature']`.
pub fn sign_envelope(envelope: &mut PhpArray, keys: &[&str], key: &str) {
    let text = |name: &str| match envelope.get(&Key::from(name)) {
        Some(Value::String(value)) => value.to_string_lossy().into_owned(),
        _ => panic!("no string {name}"),
    };
    let data = keys
        .iter()
        .flat_map(|name| [(*name).to_owned(), text(name)])
        .map(|line| line + "\n")
        .collect::<Vec<_>>()
        .concat();
    let signature = sign(&data, key, text("SignatureVersion") == "1");
    envelope.insert(
        "Signature",
        Value::string(php2rs_compatibility_tools::value::base64::encode(
            &signature,
        )),
    );
}

/// `Request::create('/', 'POST', [], [], [], ['CONTENT_TYPE' => ...], json_encode($envelope))`.
pub fn request(envelope: &PhpArray) -> Request {
    let mut server = PhpArray::new();
    server.insert("CONTENT_TYPE", Value::from("text/plain; charset=UTF-8"));
    let content =
        php2rs_compatibility_tools::value::json::encode(&Value::Array(envelope.clone()), 0, 512)
            .expect("JSON")
            .json
            .expect("JSON");
    Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("POST")),
            server,
            content: content.as_str().into(),
            ..Create::default()
        },
    )
    .expect("a request")
}
