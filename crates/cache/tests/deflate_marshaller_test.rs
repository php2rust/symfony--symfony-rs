//! DeflateMarshallerTest.php at symfony/cache. Names and assertions are
//! PHPUnit's; `gzinflate()` is `deflate_marshaller::gzinflate`.
//!
//! Upstream: symfony/cache Tests/Marshaller/DeflateMarshallerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value, php_array};
use php2rs_rustfony_cache::deflate_marshaller::{DeflateMarshaller, gzinflate};
use php2rs_rustfony_cache::marshaller::to_array;
use php2rs_rustfony_cache::{DefaultMarshaller, MarshallerInterface};

/// `['abc' => [str_repeat('def', 100)]]`.
fn values() -> Vec<(Vec<u8>, Value)> {
    vec![(b"abc".to_vec(), Value::Array(php_array!["def".repeat(100)]))]
}

#[test]
fn testMarshall() {
    let default_marshaller = Arc::new(DefaultMarshaller::default());
    let deflate_marshaller = DeflateMarshaller::new(default_marshaller.clone());

    let (default_result, _) = default_marshaller.marshall(&values()).unwrap();

    let (mut deflate_result, _) = deflate_marshaller.marshall(&values()).unwrap();
    deflate_result[0].1 = PhpString::from(gzinflate(deflate_result[0].1.as_bytes()).unwrap());

    assert_eq!(to_array(&default_result), to_array(&deflate_result));
}

#[test]
fn testUnmarshall() {
    let default_marshaller = Arc::new(DefaultMarshaller::default());
    let deflate_marshaller = DeflateMarshaller::new(default_marshaller.clone());

    let (default_result, _) = default_marshaller.marshall(&values()).unwrap();
    let (deflate_result, _) = deflate_marshaller.marshall(&values()).unwrap();

    let expected = values().remove(0).1;
    assert_eq!(
        expected,
        deflate_marshaller
            .unmarshall(deflate_result[0].1.as_bytes())
            .unwrap()
    );
    assert_eq!(
        expected,
        deflate_marshaller
            .unmarshall(default_result[0].1.as_bytes())
            .unwrap()
    );
}
