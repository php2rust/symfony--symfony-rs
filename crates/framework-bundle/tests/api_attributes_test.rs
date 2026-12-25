//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\ApiAttributesTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `ApiAttributesTest` test case (`functional_app`); the controllers and
//! the classes they map are in `functional_api_attributes`. The data sets
//! are PHP's providers, as `data/functional/ApiAttributesTest.json`
//! recorded them with PHP's responses; each case is one data set, by
//! its index. The responses are compared with the test's expectations
//! and with PHP's.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ApiAttributesTest.php
#![allow(non_snake_case)]

use php_value::{Key, PhpArray, PhpString, Value, php_array};
use rstest::rstest;
use serde_json::Value as Json;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_http_foundation::uploaded_file::UploadedFile;
use symfony_http_kernel::program;

use super::functional_api_attributes::api_attributes_program;
use super::functional_app::{Case, data, with_test_case};
use super::micro_kernel_trait::TempDir;

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ApiAttributesTest";

/// The data set `index` of the provider `group`, as PHP recorded it.
fn data_set(group: &str, index: usize) -> &'static Json {
    &data("ApiAttributesTest").expect("recorded")["kernels"]["config.yml"]["api_attributes_runs"]
        [group][index]
}

/// A JSON value of a data set as a PHP value.
fn php(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n
            .as_i64()
            .map_or_else(|| Value::Float(n.as_f64().unwrap_or_default()), Value::Int),
        Json::String(s) => Value::from(s.as_str()),
        Json::Array(items) => Value::Array(PhpArray::list(items.iter().map(php))),
        Json::Object(entries) => {
            let mut array = PhpArray::new();
            for (key, value) in entries {
                array.insert(Key::from(key.as_str()), php(value));
            }
            Value::Array(array)
        }
    }
}

/// The response: status, content, `Content-Type` and `X-Custom-Header`.
struct Answer {
    status: i64,
    content: String,
    content_type: Option<String>,
    custom_header: Option<String>,
}

/// `createClient(['test_case' => 'ApiAttributesTest'])`, then
/// `$client->request($method, $uri, $parameters, [], $server, $content)`.
fn request(
    case: &Case,
    method: &str,
    uri: &str,
    parameters: &Json,
    server: PhpArray,
    content: Option<&str>,
) -> Answer {
    let client = case
        .create_client(
            &php_array!["test_case" => "ApiAttributesTest"],
            &PhpArray::new(),
        )
        .expect("createClient");
    let options = RequestOptions {
        parameters: match php(parameters) {
            Value::Array(array) => array,
            _ => PhpArray::new(),
        },
        server,
        content: content.map(PhpString::from),
        ..RequestOptions::default()
    };
    client.with_mut(|browser| {
        browser.request(method, uri, options).expect("request");
        browser.get_response().expect("getResponse").with(|r| {
            let header = |name: &str| {
                r.headers()
                    .get(name, None)
                    .map(|v| v.to_string_lossy().into_owned())
            };
            Answer {
                status: r.get_status_code(),
                content: r
                    .get_content()
                    .map_or_default(|c| c.to_string_lossy().into_owned()),
                content_type: header("Content-Type"),
                custom_header: header("X-Custom-Header"),
            }
        })
    })
}

/// `assertJsonStringEqualsJsonString($expected, $actual)`.
fn assert_json_equals(expected: &str, actual: &str) {
    let expected: Json = serde_json::from_str(expected).expect("expected JSON");
    let actual: Json =
        serde_json::from_str(actual).unwrap_or_else(|e| panic!("not JSON ({e}): {actual}"));
    assert_eq!(expected, actual);
}

/// PHP's response compared with this one's: equal JSON, else equal text.
fn assert_recorded(set: &Json, answer: &Answer) {
    let recorded = &set["response"];
    assert_eq!(recorded["status"].as_i64(), Some(answer.status));
    let content = recorded["content"].as_str().expect("content");
    if recorded["content_type"].as_str() == Some("application/json") {
        assert_json_equals(content, &answer.content);
    } else {
        assert_eq!(content, answer.content);
    }
    assert_eq!(
        recorded["content_type"].as_str(),
        answer.content_type.as_deref()
    );
    assert_eq!(
        recorded["x_custom_header"].as_str(),
        answer.custom_header.as_deref()
    );
}

#[rstest]
#[case::empty_query_string_mapping_nullable_attribute(0)]
#[case::valid_query_string_mapping_nullable_attribute(1)]
#[case::invalid_query_string_mapping_nullable_attribute(2)]
#[case::empty_query_string_mapping_attribute_with_default_value(3)]
#[case::valid_query_string_mapping_attribute_with_default_value(4)]
#[case::invalid_query_string_mapping_attribute_with_default_value(5)]
#[case::empty_query_string_mapping_non_nullable_attribute_without_default_value(6)]
#[case::valid_query_string_mapping_non_nullable_attribute_without_default_value(7)]
#[case::invalid_query_string_mapping_non_nullable_attribute_without_default_value(8)]
fn testMapQueryString(#[case] index: usize) {
    let set = data_set("map_query_string", index);
    symfony_http_kernel::program::declare(api_attributes_program());
    with_test_case(CLASS, "testMapQueryString", |case| {
        let answer = request(
            case,
            "GET",
            set["uri"].as_str().expect("uri"),
            &set["query"],
            PhpArray::new(),
            None,
        );

        let expected = set["expectedResponse"].as_str().expect("expectedResponse");
        if expected.is_empty() {
            assert_eq!("", answer.content);
        } else {
            assert_json_equals(expected, &answer.content);
        }
        assert_eq!(set["expectedStatusCode"].as_i64(), Some(answer.status));
        assert_recorded(set, &answer);
    });
}

#[rstest]
#[case::empty_request_mapping_nullable_attribute(0)]
#[case::valid_request_with_json_content_mapping_nullable_attribute(1)]
#[case::valid_request_with_xml_content_mapping_nullable_attribute(2)]
#[case::valid_request_mapping_nullable_attribute(3)]
#[case::malformed_json_request_mapping_nullable_attribute(4)]
#[case::request_with_unsupported_format_mapping_nullable_attribute(5)]
#[case::request_with_invalid_type_mapping_nullable_attribute(6)]
#[case::invalid_request_with_json_content_mapping_nullable_attribute(7)]
#[case::invalid_request_with_xml_content_mapping_nullable_attribute(8)]
#[case::invalid_request_mapping_nullable_attribute(9)]
#[case::empty_request_mapping_attribute_with_default_value(10)]
#[case::valid_request_with_json_content_mapping_attribute_with_default_value(11)]
#[case::valid_request_with_xml_content_mapping_attribute_with_default_value(12)]
#[case::valid_request_mapping_attribute_with_default_value(13)]
#[case::malformed_json_request_mapping_attribute_with_default_value(14)]
#[case::request_with_unsupported_format_mapping_attribute_with_default_value(15)]
#[case::request_with_invalid_type_mapping_attribute_with_default_value(16)]
#[case::invalid_request_with_json_content_mapping_attribute_with_default_value(17)]
#[case::invalid_request_with_xml_content_mapping_attribute_with_default_value(18)]
#[case::invalid_request_mapping_attribute_with_default_value(19)]
#[case::empty_request_mapping_non_nullable_attribute_without_default_value(20)]
#[case::valid_request_with_json_content_mapping_non_nullable_attribute_without_default_value(21)]
#[case::valid_request_with_xml_content_mapping_non_nullable_attribute_without_default_value(22)]
#[case::valid_request_mapping_non_nullable_attribute_without_default_value(23)]
#[case::malformed_json_request_mapping_non_nullable_attribute_without_default_value(24)]
#[case::request_with_unsupported_format_mapping_non_nullable_attribute_without_default_value(25)]
#[case::request_with_invalid_type_mapping_non_nullable_attribute_without_default_value(26)]
#[case::invalid_request_with_json_content_mapping_non_nullable_attribute_without_default_value(27)]
#[case::invalid_request_with_xml_content_mapping_non_nullable_attribute_without_default_value(28)]
#[case::invalid_request_mapping_non_nullable_attribute_without_default_value(29)]
fn testMapRequestPayload(#[case] index: usize) {
    let set = data_set("map_request_payload", index);
    symfony_http_kernel::program::declare(api_attributes_program());
    with_test_case(CLASS, "testMapRequestPayload", |case| {
        let accept_header = match set["format"].as_str() {
            Some("json") => "application/json",
            Some("xml") => "text/xml",
            _ => "application/dummy",
        };
        let answer = request(
            case,
            "POST",
            set["uri"].as_str().expect("uri"),
            &set["parameters"],
            php_array!["HTTP_ACCEPT" => accept_header, "CONTENT_TYPE" => accept_header],
            set["content"].as_str(),
        );

        // The data set's `$responseAssertion`, as PHP's response
        // satisfied it.
        if answer.status == 415 {
            assert!(
                answer.content.contains("415 Unsupported Media Type"),
                "{}",
                answer.content
            );
        }
        assert_eq!(set["expectedStatusCode"].as_i64(), Some(answer.status));
        assert_recorded(set, &answer);
    });
}

#[rstest]
#[case::serialize_controller_result_into_json(0)]
#[case::serialize_controller_result_into_json_with_format_passed(1)]
#[case::serialize_controller_result_into_xml_with_format_passed(2)]
#[case::unsupported_format_should_throw_exception(3)]
fn testSerialize(#[case] index: usize) {
    let set = data_set("serialize", index);
    symfony_http_kernel::program::declare(api_attributes_program());
    with_test_case(CLASS, "testSerialize", |case| {
        let answer = request(
            case,
            "GET",
            set["uri"].as_str().expect("uri"),
            &Json::Null,
            PhpArray::new(),
            None,
        );

        assert_eq!(set["expectedStatusCode"].as_i64(), Some(answer.status));
        let expected = set["expectedResponse"].as_str().expect("expectedResponse");
        match set["format"].as_str() {
            Some("json") => assert_json_equals(expected, &answer.content),
            // `assertXmlStringEqualsXmlString()`: the elements, without
            // the white space between them.
            Some("xml") => {
                let strip = |xml: &str| {
                    xml.lines()
                        .map(str::trim)
                        .collect::<String>()
                        .trim_start_matches("<?xml version=\"1.0\"?>")
                        .to_owned()
                };
                assert_eq!(strip(expected), strip(&answer.content));
            }
            _ => {}
        }
        if let Some(headers) = set["expectedHeaders"].as_object() {
            assert_eq!(
                headers.get("Content-Type").and_then(Json::as_str),
                answer.content_type.as_deref()
            );
            assert_eq!(
                headers.get("X-Custom-Header").and_then(Json::as_str),
                answer.custom_header.as_deref()
            );
        }
        assert_recorded(set, &answer);
    });
}

#[test]
fn testMapRequestPayloadWithUploadedFiles() {
    program::declare(api_attributes_program());
    with_test_case(CLASS, "testMapRequestPayloadWithUploadedFiles", |case| {
        let client = case
            .create_client(
                &php_array!["test_case" => "ApiAttributesTest", "debug" => false],
                &PhpArray::new(),
            )
            .expect("createClient");
        let dir = TempDir::new("sf_api_attributes_uploads");
        let path = format!("{}/php1234", dir.0);
        std::fs::write(&path, "Lyon").expect("the file");
        let file = |name: &str| {
            Value::new_object(
                UploadedFile::new(path.as_str(), name, None, None, true).expect("UploadedFile"),
            )
        };
        let post = |files: PhpArray| {
            client.with_mut(|browser| {
                browser
                    .request(
                        "POST",
                        "/map-request-with-uploaded-files",
                        RequestOptions {
                            parameters: php_array!["title" => "Lyon"],
                            files,
                            server: php_array!["HTTP_ACCEPT" => "application/json"],
                            ..RequestOptions::default()
                        },
                    )
                    .expect("request");
                browser.get_response().expect("getResponse").with(|r| {
                    let content = r.get_content().map_or_default(PhpString::to_string_lossy);
                    (r.get_status_code(), content.into_owned())
                })
            })
        };

        let (status, content) = post(php_array![
            "image" => file("lyon.txt"),
            "gallery" => Value::Array(PhpArray::list([file("paris.txt")])),
        ]);

        assert_eq!(200, status, "{content}");
        assert_eq!(
            r#"{"title":"Lyon","image":"lyon.txt","gallery":["paris.txt"]}"#,
            content
        );

        let (status, content) = post(php_array!["nickname" => file("lyon.txt")]);

        assert_eq!(422, status, "{content}");
        assert!(
            content.contains(r#""propertyPath":"nickname""#),
            "{content}"
        );
        assert!(!content.contains("php1234"), "{content}");
    });
}
