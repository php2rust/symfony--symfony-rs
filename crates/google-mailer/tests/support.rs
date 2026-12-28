//! What the tests share.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Value, base64};
use symfony_mailer::test::api::{array, at, json_body, json_response, string_of};

/// `Fixtures/private_key.pem`.
pub const PRIVATE_KEY: &str = include_str!("fixtures/private_key.pem");

/// `new JsonMockResponse($json)`.
pub fn json(json: &str) -> symfony_http_client::mock_http_client::Returned {
    json_response(&array(json), 200)
}

/// `base64_decode(strtr($data, '-_', '+/'))`, as text.
pub fn base64_url_decode(data: &str) -> String {
    String::from_utf8(base64::decode(
        data.replace('-', "+").replace('_', "/").as_bytes(),
    ))
    .expect("UTF-8")
}

/// The decoded `raw` message of a request.
pub fn raw_message(options: &php2rs_compatibility_tools::value::PhpArray) -> String {
    base64_url_decode(&string_of(at(&json_body(options), "raw")))
}

/// `json_decode($this->base64UrlDecode($part), true)`.
pub fn jwt_part(part: &str) -> Value {
    array(&base64_url_decode(part))
}
