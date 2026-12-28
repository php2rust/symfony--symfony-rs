//! Port of Symfony\Component\HttpClient\Tests\Response\StreamWrapperTest.php.
//!
//! Upstream: symfony/http-client Tests/Response/StreamWrapperTest.php

use php2rs_compatibility_tools::value::stream::fstat;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_http_client::response::stream_wrapper::StreamWrapper;
use php2rs_rustfony_http_client::{MockHttpClient, MockResponse, ResponseFactory};
use rstest::rstest;

use crate::http_client_test_case::request;

/// `fstat($client->request('GET', 'http://example.com/')->toStream())` of
/// a response with these headers.
fn stat(headers: PhpArray) -> Option<PhpArray> {
    let response = MockResponse::new("body", php_array!["response_headers" => headers]);
    let client = MockHttpClient::with_factory(ResponseFactory::response(response));
    let stream = request(&client, "GET", "http://example.com/", PhpArray::new())
        .to_stream(true)
        .expect("a stream")
        .unwrap();
    fstat(&StreamWrapper::into_resource(stream)).unwrap()
}

#[rstest]
#[case("Wed, 21 Oct 2015 07:28:00 GMT", 1_445_412_480)]
#[case("Sunday, 06-Nov-94 08:49:37 GMT", 784_111_777)]
#[case("Sun Nov  6 08:49:37 1994", 784_111_777)]
#[case("-1", 0)]
#[case("Thu, 21 Oct 2015 07:28:00 GMT", 0)]
#[case("Thu, 31 Nov 1994 08:49:37 GMT", 0)]
#[case("Sun, 06 Nov 1994 24:49:37 GMT", 0)]
#[case("Sun, 06 Nov 1994 08:60:37 GMT", 0)]
#[case("Sun, 06 Nov 1994 08:49:60 GMT", 0)]
#[case("Sun, 06 Nov 94 08:49:37 GMT", 0)]
fn testMtimeIsReadFromLastModified(#[case] last_modified: &str, #[case] mtime: i64) {
    let stat = stat(php_array!["Content-Length" => "4", "Last-Modified" => last_modified]);

    assert_eq!(
        Some(&Value::Int(mtime)),
        stat.unwrap().get(&Key::from("mtime"))
    );
}

#[rstest]
#[case(php_array!["Content-Length" => "4"], Some(4))]
#[case(PhpArray::new(), None)]
#[case(php_array!["Content-Length" => "4", "Content-Encoding" => "gzip"], None)]
#[case(php_array!["Content-Length" => "4", "Transfer-Encoding" => "chunked"], None)]
fn testSizeIsReadFromContentLength(#[case] headers: PhpArray, #[case] size: Option<i64>) {
    let stat = stat(headers);

    assert_eq!(size.is_some(), stat.is_some());
    assert_eq!(
        size.map(Value::Int).as_ref(),
        stat.as_ref().and_then(|stat| stat.get(&Key::from("size")))
    );
}
