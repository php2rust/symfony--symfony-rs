//! The signature algorithms of `src/access_token/oidc/jose.rs` against
//! web-token/jwt-library 4.3.1 (`tests/data/jws.json`, recorded by
//! `scripts/record.sh security-http-jws`): its signatures verify, the
//! deterministic ones are equal, and changed keys, inputs and signatures
//! are refused as it refuses them.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::decode_assoc;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_security_http::access_token::oidc::jose::{
    Es256, Es384, Es512, Hs256, Hs384, Hs512, Jwk, Ps256, Ps384, Ps512, Rs256, Rs384, Rs512,
    SignatureAlgorithm, base64url_decode, base64url_encode,
};
use rstest::{fixture, rstest};

const DATA: &str = include_str!("data/jws.json");

#[fixture]
fn data() -> PhpArray {
    match decode_assoc(DATA.as_bytes(), 512, true) {
        Ok(Value::Array(data)) => data,
        other => panic!("tests/data/jws.json: {other:?}"),
    }
}

fn field<'a>(array: &'a PhpArray, key: &str) -> &'a Value {
    array.get(&Key::from(key)).unwrap_or(&Value::Null)
}

fn string(array: &PhpArray, key: &str) -> String {
    match field(array, key) {
        Value::String(s) => s.to_string_lossy().into_owned(),
        other => panic!("{key}: {other:?}"),
    }
}

fn array<'a>(array: &'a PhpArray, key: &str) -> &'a PhpArray {
    match field(array, key) {
        Value::Array(a) => a,
        other => panic!("{key}: {other:?}"),
    }
}

fn entries(array: &PhpArray) -> impl Iterator<Item = &PhpArray> {
    array.iter().map(|(_, value)| match value {
        Value::Array(a) => a,
        other => panic!("entry: {other:?}"),
    })
}

fn algorithm(case: &PhpArray) -> Arc<dyn SignatureAlgorithm> {
    let all: [Arc<dyn SignatureAlgorithm>; 12] = [
        Arc::new(Rs256),
        Arc::new(Rs384),
        Arc::new(Rs512),
        Arc::new(Ps256),
        Arc::new(Ps384),
        Arc::new(Ps512),
        Arc::new(Hs256),
        Arc::new(Hs384),
        Arc::new(Hs512),
        Arc::new(Es256),
        Arc::new(Es384),
        Arc::new(Es512),
    ];
    let name = string(case, "alg");
    all.into_iter().find(|a| a.name() == name).unwrap()
}

fn label(case: &PhpArray) -> String {
    format!("{} {}", string(case, "alg"), string(case, "case"))
}

/// The recorded `true`, `false` or exception message. The exceptions
/// without a message are RSASSA-PSS's refusals of a signature, `false`
/// here: the JWS verifier takes both for "not verified".
fn recorded(case: &PhpArray) -> Result<bool, String> {
    match field(case, "result") {
        Value::Bool(verified) => Ok(*verified),
        Value::Array(error) => match string(error, "message") {
            message if message.is_empty() => Ok(false),
            message => Err(message),
        },
        other => panic!("result: {other:?}"),
    }
}

#[rstest]
fn testThumbprints(data: PhpArray) {
    for key in entries(array(&data, "keys")) {
        let jwk = Jwk::new(array(key, "jwk").clone()).unwrap();
        assert_eq!(jwk.thumbprint().unwrap(), string(key, "thumbprint"));
    }
}

#[rstest]
fn testDeterministicSignaturesAreEqual(data: PhpArray) {
    let mut compared = 0;
    for case in entries(array(&data, "signatures")) {
        if field(case, "repeats") != &Value::Bool(true) {
            continue;
        }
        let key = array(array(&data, "keys"), &string(case, "key"));
        let jwk = Jwk::new(array(key, "jwk").clone()).unwrap();
        let signature = algorithm(case)
            .sign(&jwk, string(case, "input").as_bytes())
            .unwrap();
        assert_eq!(
            base64url_encode(&signature),
            string(case, "signature"),
            "{}",
            string(case, "alg")
        );
        compared += 1;
    }
    assert_eq!(compared, 6);
}

#[rstest]
fn testVerifications(data: PhpArray) {
    for case in entries(array(&data, "verify")) {
        let jwk = Jwk::new(array(case, "key").clone()).unwrap();
        let signature = base64url_decode(string(case, "signature").as_bytes()).unwrap();
        let verified = algorithm(case)
            .verify(&jwk, string(case, "input").as_bytes(), &signature)
            .map_err(|e| e.message);
        assert_eq!(verified, recorded(case), "{}", label(case));
    }
}

#[rstest]
fn testSigningKeys(data: PhpArray) {
    for case in entries(array(&data, "sign")) {
        let algorithm = algorithm(case);
        let jwk = Jwk::new(array(case, "key").clone()).unwrap();
        let signed = algorithm
            .sign(&jwk, b"input")
            .and_then(|signature| algorithm.verify(&jwk, b"input", &signature))
            .map_err(|e| e.message);
        assert_eq!(signed, recorded(case), "{}", label(case));
    }
}
