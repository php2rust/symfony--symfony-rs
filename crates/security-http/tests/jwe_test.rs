//! The JWE subset of `src/access_token/oidc/jwe.rs` against
//! web-token/jwt-library 4.3.1 (`tests/data/jwe.json`, recorded by
//! `scripts/record.sh security-http-jwe`): its tokens decrypt, its
//! decryption outcomes and messages, its Concat KDF, and tokens built here
//! decrypt.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::decode_assoc;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_security_http::access_token::oidc::jose::{
    Algorithm, AlgorithmManager, Jwk, JwkSet,
};
use php2rs_rustfony_security_http::access_token::oidc::jwe::{
    A128CbcHs256, A128Gcm, A192CbcHs384, A192Gcm, A256CbcHs512, A256Gcm, EcdhEs, EcdhSs, Jwe,
    JweBuilder, JweDecrypter, check_jwe_header, concat_kdf,
};
use rstest::{fixture, rstest};

const DATA: &str = include_str!("data/jwe.json");

#[fixture]
fn data() -> PhpArray {
    match decode_assoc(DATA.as_bytes(), 512, true) {
        Ok(Value::Array(data)) => data,
        other => panic!("tests/data/jwe.json: {other:?}"),
    }
}

/// `new AlgorithmManager([new ECDHES(), new ECDHSS(), ...$contents])`, as
/// the recorder builds it.
#[fixture]
fn manager() -> AlgorithmManager {
    AlgorithmManager::from_algorithms(vec![
        Algorithm::KeyEncryption(Arc::new(EcdhEs)),
        Algorithm::KeyEncryption(Arc::new(EcdhSs)),
        Algorithm::ContentEncryption(Arc::new(A128Gcm)),
        Algorithm::ContentEncryption(Arc::new(A192Gcm)),
        Algorithm::ContentEncryption(Arc::new(A256Gcm)),
        Algorithm::ContentEncryption(Arc::new(A128CbcHs256)),
        Algorithm::ContentEncryption(Arc::new(A192CbcHs384)),
        Algorithm::ContentEncryption(Arc::new(A256CbcHs512)),
    ])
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

fn key_set(keys: &PhpArray) -> JwkSet {
    JwkSet::new(
        entries(keys)
            .map(|k| Jwk::new(k.clone()).unwrap())
            .collect(),
    )
}

/// What `decrypt()` gives: the payload, `false`, or the message.
fn outcome(
    manager: &AlgorithmManager,
    token: &str,
    keys: &JwkSet,
) -> Result<Option<String>, String> {
    let jwe = Jwe::unserialize(token.as_bytes()).map_err(|e| e.message)?;
    let decrypted = JweDecrypter::new(manager)
        .decrypt(&jwe, keys)
        .map_err(|e| e.message)?;
    Ok(decrypted.map(|jwe| jwe.get_payload().unwrap().to_string_lossy().into_owned()))
}

#[rstest]
fn testWebTokenTokensDecrypt(data: PhpArray, manager: AlgorithmManager) {
    let keys = array(&data, "keys");
    for token in entries(array(&data, "tokens")) {
        let key = array(keys, &string(token, "crv"));
        let jwkset = JwkSet::new(vec![Jwk::new(key.clone()).unwrap()]);
        assert_eq!(
            outcome(&manager, &string(token, "token"), &jwkset),
            Ok(Some(string(token, "payload"))),
            "{:?}",
            field(token, "header")
        );
    }
}

#[rstest]
fn testDecryptionOutcomes(data: PhpArray, manager: AlgorithmManager) {
    for case in entries(array(&data, "decrypt")) {
        let expected = match field(case, "payload") {
            Value::String(payload) => Ok(Some(payload.to_string_lossy().into_owned())),
            _ if matches!(field(case, "decrypted"), Value::Bool(false)) => Ok(None),
            _ => Err(string(case, "message")),
        };
        assert_eq!(
            outcome(
                &manager,
                &string(case, "token"),
                &key_set(array(case, "keys"))
            ),
            expected,
            "{}",
            string(case, "name")
        );
    }
}

fn hex_decode(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, b| {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

fn list(names: &[&str]) -> Value {
    let mut list = PhpArray::new();
    for name in names {
        list.push(Value::from(*name)).unwrap();
    }
    Value::Array(list)
}

#[rstest]
fn testConcatKdf(data: PhpArray) {
    for case in entries(array(&data, "concat_kdf")) {
        let z = hex_decode(&string(case, "z"));
        let size = match field(case, "size") {
            Value::Int(size) => usize::try_from(*size).unwrap(),
            other => panic!("size: {other:?}"),
        };
        let key = concat_kdf(
            &z,
            &string(case, "algorithm"),
            size,
            &string(case, "apu"),
            &string(case, "apv"),
        )
        .unwrap();
        assert_eq!(hex_encode(&key), string(case, "key"));
    }
}

#[rstest]
#[case::a128gcm("A128GCM")]
#[case::a192gcm("A192GCM")]
#[case::a256gcm("A256GCM")]
#[case::a128cbc_hs256("A128CBC-HS256")]
#[case::a192cbc_hs384("A192CBC-HS384")]
#[case::a256cbc_hs512("A256CBC-HS512")]
fn testBuiltTokensDecrypt(data: PhpArray, manager: AlgorithmManager, #[case] enc: &str) {
    for (_, key) in array(&data, "keys").iter() {
        let Value::Array(key) = key else {
            panic!("key")
        };
        let private = Jwk::new(key.clone()).unwrap();
        let mut public = key.clone();
        public.remove(&Key::from("d"));
        let mut header = PhpArray::new();
        header.insert("alg", Value::from("ECDH-ES"));
        header.insert("enc", Value::from(enc));
        let token = JweBuilder::new(manager.clone())
            .with_payload("built here")
            .with_shared_protected_header(header)
            .build(&Jwk::new(public).unwrap())
            .unwrap()
            .serialize();
        assert_eq!(
            outcome(&manager, &token, &JwkSet::new(vec![private])),
            Ok(Some("built here".to_owned()))
        );
    }
}

fn header_check(header: &[(&str, Value)]) -> Result<(), String> {
    let mut protected = PhpArray::new();
    for (key, value) in header {
        protected.insert(*key, value.clone());
    }
    let encoded = php2rs_rustfony_security_http::access_token::oidc::jose::base64url_encode(
        php2rs_rustfony_security_http::access_token::oidc::jose::json_encode(&Value::Array(
            protected,
        ))
        .unwrap()
        .as_bytes(),
    );
    let jwe = Jwe::unserialize(format!("{encoded}..AAAA.AAAA.AAAA").as_bytes()).unwrap();
    check_jwe_header(&jwe, &["ECDH-ES", "A128GCM"], 1000, 0).map_err(|e| e.message)
}

#[rstest]
#[case::valid(&[("alg", Value::from("ECDH-ES")), ("enc", Value::from("A128GCM")), ("cty", Value::from("JWT"))], Ok(()))]
#[case::alg_unsupported(&[("alg", Value::from("RSA-OAEP"))], Err("Unsupported algorithm."))]
#[case::alg_not_string(&[("alg", Value::Int(1))], Err("\"alg\" must be a string."))]
#[case::enc_unsupported(&[("enc", Value::from("A256GCM"))], Err("The \"enc\" header is invalid."))]
#[case::enc_loose(&[("enc", Value::Bool(true))], Ok(()))]
#[case::cty(&[("cty", Value::from("x-specific"))], Err("The \"cty\" header is invalid."))]
#[case::iat_future(&[("iat", Value::Int(1001))], Err("The JWT is issued in the future."))]
#[case::iat_type(&[("iat", Value::from("1"))], Err("The header \"iat\" must be an integer."))]
#[case::nbf_future(&[("nbf", Value::Int(1001))], Err("The JWT can not be used yet."))]
#[case::nbf_type(&[("nbf", Value::Null)], Err("\"nbf\" must be an integer."))]
#[case::exp_past(&[("exp", Value::Int(999))], Err("The token expired."))]
#[case::exp_now(&[("exp", Value::Int(1000))], Ok(()))]
#[case::exp_type(&[("exp", Value::Bool(false))], Err("\"exp\" must be an integer."))]
#[case::crit_checked(&[("alg", Value::from("ECDH-ES")), ("crit", list(&["alg"]))], Ok(()))]
#[case::crit_missing(&[("crit", list(&["zip", "alg"]))], Err("One or more header parameters are marked as critical, but they are missing or have not been checked: zip, alg."))]
fn testJweHeaderChecks(#[case] header: &[(&str, Value)], #[case] expected: Result<(), &str>) {
    assert_eq!(header_check(header), expected.map_err(str::to_owned));
}
