//! Port of symfony/http-client-contracts: `HttpClientInterface`'s
//! `OPTIONS_DEFAULTS` and the exception interfaces.
//!
//! Options are a php-value [`PhpArray`], as PHP passes them, so that the
//! client crates can check and merge them as `HttpClientTrait` does. The
//! client, response and chunk interfaces are in symfony-http-client, whose
//! exception type their methods return. The feature `test-server` adds the
//! test server of the `Test` namespace (`test`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-client-contracts HttpClientInterface.php

#![forbid(unsafe_code)]

pub mod exception;
#[cfg(feature = "test-server")]
pub mod test;

use php2rs_compatibility_tools::value::{PhpArray, Value};

/// `Symfony\Contracts\HttpClient\HttpClientInterface`.
pub const HTTP_CLIENT_INTERFACE: &str = "Symfony\\Contracts\\HttpClient\\HttpClientInterface";

/// PHP's `STREAM_CRYPTO_METHOD_TLSv1_0_CLIENT`.
pub const STREAM_CRYPTO_METHOD_TLSV1_0_CLIENT: i64 = 9;
/// PHP's `STREAM_CRYPTO_METHOD_TLSv1_1_CLIENT`.
pub const STREAM_CRYPTO_METHOD_TLSV1_1_CLIENT: i64 = 17;
/// PHP's `STREAM_CRYPTO_METHOD_TLSv1_2_CLIENT`.
pub const STREAM_CRYPTO_METHOD_TLSV1_2_CLIENT: i64 = 33;
/// PHP's `STREAM_CRYPTO_METHOD_TLSv1_3_CLIENT`.
pub const STREAM_CRYPTO_METHOD_TLSV1_3_CLIENT: i64 = 65;

/// `HttpClientInterface::OPTIONS_DEFAULTS`, in upstream's key order (the
/// order shows in "did you mean" messages).
pub fn options_defaults() -> PhpArray {
    let mut extra = PhpArray::new();
    extra.insert("use_persistent_connections", Value::Bool(false));

    let mut options = PhpArray::new();
    options.insert("auth_basic", Value::Null);
    options.insert("auth_bearer", Value::Null);
    options.insert("query", Value::Array(PhpArray::new()));
    options.insert("headers", Value::Array(PhpArray::new()));
    options.insert("body", Value::from(""));
    options.insert("json", Value::Null);
    options.insert("user_data", Value::Null);
    options.insert("max_redirects", Value::Int(20));
    options.insert("http_version", Value::Null);
    options.insert("base_uri", Value::Null);
    options.insert("buffer", Value::Bool(true));
    options.insert("on_progress", Value::Null);
    options.insert("resolve", Value::Array(PhpArray::new()));
    options.insert("proxy", Value::Null);
    options.insert("no_proxy", Value::Null);
    options.insert("timeout", Value::Null);
    options.insert("max_duration", Value::Int(0));
    options.insert("max_connect_duration", Value::Int(0));
    options.insert("bindto", Value::from("0"));
    options.insert("verify_peer", Value::Bool(true));
    options.insert("verify_host", Value::Bool(true));
    options.insert("cafile", Value::Null);
    options.insert("capath", Value::Null);
    options.insert("local_cert", Value::Null);
    options.insert("local_pk", Value::Null);
    options.insert("passphrase", Value::Null);
    options.insert("ciphers", Value::Null);
    options.insert("peer_fingerprint", Value::Null);
    options.insert("capture_peer_cert_chain", Value::Bool(false));
    options.insert(
        "crypto_method",
        Value::Int(STREAM_CRYPTO_METHOD_TLSV1_2_CLIENT),
    );
    options.insert("extra", Value::Array(extra));
    options
}
