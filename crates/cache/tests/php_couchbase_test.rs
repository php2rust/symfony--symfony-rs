//! Not upstream's: the ext-couchbase client (`php_couchbase`) against what
//! PHP 8.4.27 with php-couchbase 3.2.2 on libcouchbase 3.3.18 did with
//! Couchbase Server 6.5.1 (`tests/data/couchbase.json`, recorded by
//! `scripts/record.sh cache-couchbase`): the bytes and flags stored for
//! strings, `content()`, `exists()`, mutation tokens, expiry, the
//! exceptions of the calls the adapter makes and `createConnection()`.
//! The tests need the server (`COUCHBASE_HOST`, as
//! `couchbase_collection_adapter_test`) and skip without it.
//!
//! Upstream: none

use std::sync::OnceLock;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::couchbase_collection_adapter::create_connection;
use php2rs_rustfony_cache::marshaller::PhpException;
use php2rs_rustfony_cache::php_couchbase::{self as couchbase, Collection, LcbError};
use psr_cache::Throwable;
use serde_json::Value as Json;

use crate::couchbase_collection_adapter_test::{connect, couchbase_host, credentials};

fn data() -> &'static Json {
    static DATA: OnceLock<Json> = OnceLock::new();
    DATA.get_or_init(|| {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/couchbase.json");
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    })
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

/// A key of this test: apart from the recorder's and other tests' keys.
fn key(test: &str, name: &str) -> Vec<u8> {
    format!("php2rust-test-{test}-{name}").into_bytes()
}

/// The recorded exception, as `[class, message, parents]`.
fn recorded_error(case: &Json) -> (String, String, Vec<String>) {
    let error = &case["error"];
    (
        error["class"].as_str().unwrap().to_owned(),
        error["message"].as_str().unwrap().to_owned(),
        error["parents"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap().to_owned())
            .collect(),
    )
}

/// The thrown exception, with the parents of the extension's classes.
fn thrown(error: &Throwable) -> (String, String, Vec<String>) {
    if let Some(e) = php2rs_rustfony_cache::exception::Exception::of(&**error) {
        return (e.class().to_owned(), e.message.clone(), Vec::new());
    }
    let exception = PhpException::of(&**error).expect("a PHP exception");
    let parents = match LcbError::of(error) {
        Some(e) => e.parents().iter().map(|p| (*p).to_owned()).collect(),
        None if exception.class == "ErrorException" => vec!["Exception".to_owned()],
        None => Vec::new(),
    };
    (
        exception.class.to_owned(),
        exception.message.clone(),
        parents,
    )
}

fn cleanup(collection: &Collection, keys: &[Vec<u8>]) {
    for key in keys {
        let _ = collection.remove(key);
    }
}

#[test]
fn stores_strings_as_the_extension() {
    let Some(collection) = connect() else { return };
    let mut keys = Vec::new();
    for (i, case) in data()["stored"].as_array().unwrap().iter().enumerate() {
        let key = key("stored", &i.to_string());
        let value = hex(case["value"].as_str().unwrap());
        collection.upsert(&key, &value, 0).unwrap();
        let result = collection.get(&key).unwrap();
        let stored = &case["stored"];
        assert_eq!(
            result.bytes,
            stored[0].as_str().map_or_else(Vec::new, hex),
            "{case}"
        );
        assert_eq!(
            u64::from(result.flags),
            stored[1].as_u64().unwrap(),
            "{case}"
        );
        assert_eq!(
            result.content().unwrap(),
            case["content"]["result"]
                .as_str()
                .map_or_else(Vec::new, hex),
            "{case}"
        );
        keys.push(key);
    }
    cleanup(&collection, &keys);
}

#[test]
fn decodes_the_string_formats() {
    let Some(collection) = connect() else { return };
    let mut keys = Vec::new();
    for (i, case) in data()["decoded"].as_array().unwrap().iter().enumerate() {
        let key = key("decoded", &i.to_string());
        let stored = &case["stored"];
        let flags = u32::try_from(stored[1].as_u64().unwrap()).unwrap();
        collection
            .upsert_with_flags(&key, &hex(stored[0].as_str().unwrap()), flags, 0)
            .unwrap();
        let content = collection.get(&key).unwrap().content().unwrap();
        assert_eq!(
            content,
            hex(case["content"]["string"].as_str().unwrap()),
            "{case}"
        );
        keys.push(key);
    }
    cleanup(&collection, &keys);
}

#[test]
fn exists_is_false_for_missing_and_removed_documents() {
    let Some(collection) = connect() else { return };
    let present = key("exists", "present");
    let removed = key("exists", "removed");
    collection.upsert(&present, b"v", 0).unwrap();
    collection.upsert(&removed, b"v", 0).unwrap();
    collection.remove(&removed).unwrap();
    let recorded = &data()["exists"];
    for (name, key) in [
        ("present", &present),
        ("missing", &key("exists", "missing")),
        ("removed", &removed),
    ] {
        assert_eq!(
            Json::Bool(collection.exists(key).unwrap()),
            recorded[name]["result"],
            "{name}"
        );
    }
    cleanup(&collection, &[present]);
}

#[test]
fn mutations_give_tokens() {
    let Some(collection) = connect() else { return };
    let key = key("tokens", "token");
    let upsert = collection.upsert(&key, b"v", 0).unwrap();
    let remove = collection.remove(&key).unwrap();
    let recorded = &data()["tokens"];
    for (name, token) in [("upsert", upsert), ("remove", remove)] {
        assert_eq!(
            token.map(|t| t.bucket_name),
            recorded[name]["bucket"].as_str().map(str::to_owned),
            "{name}"
        );
    }
}

#[test]
fn expiry_goes_as_given() {
    let Some(collection) = connect() else { return };
    let recorded = &data()["expiry"];
    let mut keys = Vec::new();
    for (name, expiry) in [("expiry-day", 86400), ("expiry-31-days", 31 * 86400)] {
        let key = key("expiry", name);
        collection.upsert(&key, b"v", expiry).unwrap();
        assert_eq!(
            Json::Bool(collection.exists(&key).unwrap()),
            recorded[name]["exists"]["result"],
            "{name}"
        );
        let content = collection.get(&key).unwrap().content().unwrap();
        assert_eq!(
            Json::String(String::from_utf8(content).unwrap()),
            recorded[name]["get"]["result"],
            "{name}"
        );
        keys.push(key);
    }
    cleanup(&collection, &keys);
}

#[test]
fn errors_of_the_calls_the_adapter_makes() {
    let Some(collection) = connect() else { return };
    let errors = &data()["errors"];
    let cases: [(&str, Throwable); 4] = [
        (
            "get_missing",
            collection.get(&key("errors", "missing")).unwrap_err(),
        ),
        (
            "remove_missing",
            collection.remove(&key("errors", "missing")).unwrap_err(),
        ),
        ("get_key_251", collection.get(&[b'k'; 251]).unwrap_err()),
        (
            "upsert_21_mib",
            collection
                .upsert(&key("errors", "big"), &vec![b'v'; 21 * 1024 * 1024], 0)
                .unwrap_err(),
        ),
    ];
    for (name, error) in cases {
        assert_eq!(thrown(&error), recorded_error(&errors[name]), "{name}");
    }
}

#[test]
fn named_collections_need_collections_on_the_server() {
    let Some(_) = connect() else { return };
    let errors = &data()["errors"];
    let dsn = |path: &str| Value::from(format!("couchbase://{}/cache{path}", couchbase_host()));
    let named = create_connection(&dsn("/scope1/collection1"), &credentials()).unwrap();
    let get = named.get(&key("named", "missing")).unwrap_err();
    assert_eq!(
        thrown(&get),
        recorded_error(&errors["named_collection_get"])
    );
    let upsert = named.upsert(&key("named", "named"), b"v", 0).unwrap_err();
    assert_eq!(
        thrown(&upsert),
        recorded_error(&errors["named_collection_upsert"])
    );
    let default = create_connection(&dsn("/_default/_default"), &credentials()).unwrap();
    let present = key("named", "present");
    assert!(default.upsert(&present, b"v", 0).is_ok());
    assert_eq!(
        errors["default_collection_by_name"]["result"],
        "Couchbase\\StoreResultImpl"
    );
    cleanup(&default, &[present]);
}

#[test]
fn connections() {
    let Some(_) = connect() else { return };
    let host = couchbase_host();
    let user = std::env::var("COUCHBASE_USER").unwrap_or_else(|_| "Administrator".to_owned());
    let pass = std::env::var("COUCHBASE_PASS").unwrap_or_else(|_| "111111@".to_owned());
    let mut wrong = credentials();
    wrong.insert("password", Value::from("wrong"));
    let encode = |s: &str| {
        String::from_utf8(php2rs_compatibility_tools::value::url::rawurlencode(
            s.as_bytes(),
        ))
        .unwrap()
    };
    let mut two = php2rs_compatibility_tools::value::PhpArray::new();
    two.push(Value::from(format!("couchbase://{host}/cache")))
        .unwrap();
    two.push(Value::from(format!("couchbase://{host}/cache")))
        .unwrap();
    let cases = [
        (
            "not_couchbase",
            Value::from("redis://127.0.0.1"),
            credentials(),
        ),
        (
            "wrong_password",
            Value::from(format!("couchbase://{host}/cache")),
            wrong,
        ),
        (
            "credentials_in_dsn",
            Value::from(format!(
                "couchbase://{}:{}@{host}/cache",
                encode(&user),
                encode(&pass)
            )),
            php2rs_compatibility_tools::value::PhpArray::new(),
        ),
        (
            "port_dropped",
            Value::from(format!("couchbase://{host}:1/cache")),
            credentials(),
        ),
        (
            "unparsable",
            Value::from(format!("couchbase://{host}:1,{host}/cache")),
            credentials(),
        ),
        ("two_dsns", Value::Array(two), credentials()),
        (
            "missing_bucket",
            Value::from(format!("couchbase://{host}/missing")),
            credentials(),
        ),
    ];
    let recorded = &data()["connections"];
    for (name, dsn, options) in cases {
        match create_connection(&dsn, &options) {
            Ok(_) => assert_eq!(recorded[name]["result"], "Couchbase\\Collection", "{name}"),
            Err(error) => {
                let (class, message, _) = recorded_error(&recorded[name]);
                let (thrown_class, thrown_message, _) = thrown(&error);
                assert_eq!((thrown_class, thrown_message), (class, message), "{name}");
            }
        }
    }
}

#[test]
fn keys_hash_as_libcouchbase() {
    // crc32("foo") = 0x8c736521: bits 16 to 30.
    assert_eq!(couchbase::key_hash(b"foo"), 0x0c73);
    assert_eq!(couchbase::key_hash(b""), 0);
}
