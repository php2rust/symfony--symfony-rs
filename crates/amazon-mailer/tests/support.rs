//! Shared test helpers: SES clients and the messages of the tests.
//!
//! Upstream: none

use async_aws_core::configuration::Configuration;
use async_aws_core::credentials::NullProvider;
use async_aws_ses::SesClient;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_http_client::mock_http_client::Returned;
use symfony_http_client::response::MockResponse;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mime::part::Body;
use symfony_mime::{Address, Email};

/// `Configuration::create($options)`.
pub fn configuration(options: &[(&str, Value)]) -> Configuration {
    let mut array = PhpArray::new();
    for (name, value) in options {
        array.insert(*name, value.clone());
    }
    Configuration::create(&array).unwrap()
}

/// `'sharedConfigFile' => false` and the string options.
pub fn options<'a>(strings: &[(&'a str, &str)]) -> Vec<(&'a str, Value)> {
    let mut options = vec![("sharedConfigFile", Value::Bool(false))];
    options.extend(
        strings
            .iter()
            .map(|(name, value)| (*name, Value::from(*value))),
    );
    options
}

/// `new SesClient(Configuration::create($options))`.
pub fn ses_client(options: &[(&str, Value)]) -> SesClient {
    SesClient::new(configuration(options), None, None, None).unwrap()
}

/// `new SesClient(Configuration::create($options), new NullProvider(),
/// $client)`.
pub fn mocked_ses_client(options: &[(&str, Value)], client: SharedHttpClient) -> SesClient {
    SesClient::new(
        configuration(options),
        Some(Box::new(NullProvider)),
        Some(client),
        None,
    )
    .unwrap()
}

/// `new MockResponse($body, $info)`.
pub fn mock_response(body: &str, info: &[(&str, Value)]) -> Returned {
    let mut array = PhpArray::new();
    for (name, value) in info {
        array.insert(*name, value.clone());
    }
    Returned::from(MockResponse::new(body.to_owned(), array))
}

/// `new MockResponse('{"MessageId": "foobar"}', ['http_code' => 200])`.
pub fn message_id_response() -> Returned {
    mock_response(
        r#"{"MessageId": "foobar"}"#,
        &[("http_code", Value::Int(200))],
    )
}

/// `new MockResponse(json_encode(['message' => "i'm a teapot", 'type' =>
/// 'sender']), ['http_code' => 418, 'response_headers' =>
/// ['x-amzn-errortype' => '418']])`.
pub fn teapot_response() -> Returned {
    let mut headers = PhpArray::new();
    headers.insert("x-amzn-errortype", Value::from("418"));
    mock_response(
        r#"{"message":"i'm a teapot","type":"sender"}"#,
        &[
            ("http_code", Value::Int(418)),
            ("response_headers", Value::Array(headers)),
        ],
    )
}

/// `new Address($address, $name)`.
pub fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).unwrap()
}

/// The email of the error tests: `Hello!` from Fabien to Saif Eddin.
pub fn hello_email() -> Email {
    let mut mail = Email::new(None, None);
    mail.subject("Hello!").unwrap();
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .unwrap();
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .unwrap();
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .unwrap();
    mail
}

/// `base64_decode($value)` of a JSON string.
pub fn base64_decoded(value: &Value) -> String {
    let text = symfony_mailer::test::api::string_of(value);
    String::from_utf8_lossy(&php2rs_compatibility_tools::value::base64::decode(
        text.as_bytes(),
    ))
    .into_owned()
}
