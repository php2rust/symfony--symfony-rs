//! Port of symfony/http-kernel HttpClientKernelTest.php (the kernel lives
//! in this crate, feature `http-kernel`). The PHPUnit mock client is a
//! client that records its calls; the stub response answers 200, no
//! headers and an empty body, as PHPUnit's stub does.
//!
//! Upstream: symfony/http-kernel Tests/HttpClientKernelTest.php

use std::any::Any;
use std::sync::{Arc, Mutex};

use php_value::handle::Handle;
use php_value::{PhpArray, PhpString, Value};
use symfony_http_client::contracts::{
    HttpClientInterface, Response, ResponseInterface, ResponseStream,
};
use symfony_http_client::exception::Result;
use symfony_http_client::http_client_kernel::HttpClientKernel;
use symfony_http_foundation::request::Request;
use symfony_http_kernel::http_kernel::HttpKernelInterface;

/// `$this->createStub(ResponseInterface::class)` with `getStatusCode()`
/// returning 200.
#[derive(Debug)]
struct StubResponse;

impl ResponseInterface for StubResponse {
    fn get_status_code(&self) -> Result<i64> {
        Ok(200)
    }

    fn get_headers(&self, _: bool) -> Result<PhpArray> {
        Ok(PhpArray::new())
    }

    fn get_content(&self, _: bool) -> Result<PhpString> {
        Ok(PhpString::from(""))
    }

    fn to_array(&self, _: bool) -> Result<PhpArray> {
        Ok(PhpArray::new())
    }

    fn cancel(&self) {}

    fn get_info(&self, _: Option<&str>) -> Value {
        Value::Null
    }

    fn into_any(self: Arc<Self>) -> Arc<dyn Any + Send + Sync> {
        self
    }
}

/// `$this->createMock(HttpClientInterface::class)`: records each
/// `request()` call.
#[derive(Default)]
struct MockClient {
    calls: Mutex<Vec<(String, Vec<u8>, PhpArray)>>,
}

impl HttpClientInterface for MockClient {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        self.calls
            .lock()
            .unwrap()
            .push((method.to_owned(), url.to_vec(), options));
        Ok(Arc::new(StubResponse))
    }

    fn stream(&self, _: Vec<Response>, _: Option<f64>) -> ResponseStream {
        Box::new(std::iter::empty())
    }

    fn with_options(&self, _: PhpArray) -> Result<Self> {
        Ok(Self::default())
    }
}

#[test]
fn testHandlePassesMaxRedirectsHttpClientOption() {
    let mut request = Request::default();
    let mut client_options = PhpArray::new();
    client_options.insert("max_redirects", Value::Int(50));
    request
        .attributes_mut()
        .set("http_client_options", Value::Array(client_options));
    let expected_method = request.get_method().unwrap();
    let expected_uri = request.get_uri().unwrap();
    let request = Handle::new(request);

    let client = Arc::new(MockClient::default());
    let kernel = HttpClientKernel::new(Some(Arc::clone(&client) as _)).unwrap();
    kernel
        .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)
        .unwrap();

    let calls = client.calls.lock().unwrap();
    assert_eq!(1, calls.len(), "request() is called once");
    let (method, uri, options) = &calls[0];
    assert_eq!(expected_method.as_bytes(), method.as_bytes());
    assert_eq!(expected_uri.as_bytes(), uri.as_slice());
    assert_eq!(Some(&Value::Int(50)), options.get(&"max_redirects".into()));
}
