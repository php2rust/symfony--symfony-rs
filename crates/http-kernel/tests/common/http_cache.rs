//! Helpers the `HttpCache` tests share: requests and responses built as the
//! tests build them, and a cache directory of their own for each test.
//!
//! PHP's tests share `sys_get_temp_dir().'/http_cache'`; Rust runs tests
//! in parallel, so each test gets its own directory, removed on drop.
//!
//! Upstream: none

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value};
use php2rs_rustfony_http_kernel::controller::ResponseHandle;
use symfony_http_foundation::header_bag::{HeaderValues, ResponseHeaderBag};
use symfony_http_foundation::request::{Content, ContentValue, Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

/// A directory of the test's own, removed with it.
pub struct CacheDir(pub PathBuf);

impl CacheDir {
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "http_cache_rs_{}_{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }

    pub fn path(&self) -> PhpString {
        PhpString::from(self.0.to_string_lossy().into_owned())
    }
}

impl Drop for CacheDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `$headers` given to `new Response()`: one value or a list.
pub type Headers<'a> = &'a [(&'a str, HeaderValues)];

pub fn one(value: &str) -> HeaderValues {
    HeaderValues::from(value)
}

pub fn many(values: &[&str]) -> HeaderValues {
    HeaderValues::from(values.to_vec())
}

/// `new Response($content, $status, $headers)`.
pub fn new_response(content: &str, status: i64, headers: Headers<'_>) -> ResponseHandle {
    Handle::new(
        Response::new(
            Some(content),
            status,
            ResponseHeaderBag::new(headers.iter().map(|(k, v)| (*k, v.clone()))).unwrap(),
        )
        .unwrap(),
    )
}

/// `Request::create($uri)`.
pub fn create(uri: &str) -> RequestHandle {
    Handle::new(Request::create(uri).unwrap())
}

/// `Request::create($uri, $method, [], [], [], $server, $content)`.
pub fn create_with(
    uri: &str,
    method: &str,
    server: &[(&str, &str)],
    content: Option<&str>,
) -> RequestHandle {
    let mut array = PhpArray::new();
    for (k, v) in server {
        array.insert(*k, Value::string(*v));
    }
    Handle::new(
        Request::create_with(
            uri,
            Create {
                method: Some(PhpString::from(method)),
                server: array,
                content: content.map_or(Content::Null, Content::from),
                ..Create::default()
            },
        )
        .unwrap(),
    )
}

/// `$response->headers->get($name)`.
pub fn header(response: &ResponseHandle, name: &str) -> Option<String> {
    response.with(|r| {
        r.headers()
            .get(name, None)
            .map(|v| v.to_string_lossy().into_owned())
    })
}

/// `$response->getContent()`.
pub fn content(response: &ResponseHandle) -> Option<String> {
    response.with(|r| r.get_content().map(|c| c.to_string_lossy().into_owned()))
}

/// `getCache($request, $response)`: a mocked `HttpCache` whose
/// `getRequest()` returns the request (expected at least once) and whose
/// `handle()` returns the responses in turn.
pub struct MockCache {
    pub request: RequestHandle,
    pub responses: std::sync::Mutex<std::collections::VecDeque<ResponseHandle>>,
    pub last: ResponseHandle,
    pub get_request_calls: AtomicUsize,
}

impl MockCache {
    pub fn new(request: RequestHandle, responses: Vec<ResponseHandle>) -> Self {
        let last = responses.last().cloned().unwrap();
        Self {
            request,
            responses: std::sync::Mutex::new(responses.into()),
            last,
            get_request_calls: AtomicUsize::new(0),
        }
    }
}

impl Drop for MockCache {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            // $cache->expects($this->atLeastOnce())->method('getRequest')
            assert!(self.get_request_calls.load(Ordering::SeqCst) >= 1);
        }
    }
}

impl php2rs_rustfony_http_kernel::http_cache::SurrogateCache for MockCache {
    fn get_request(&self) -> RequestHandle {
        self.get_request_calls.fetch_add(1, Ordering::SeqCst);
        self.request.clone()
    }

    fn handle(
        &self,
        _request: &RequestHandle,
        _request_type: i64,
        _catch: bool,
    ) -> Result<ResponseHandle, php2rs_rustfony_http_kernel::exception::Throwable> {
        Ok(self
            .responses
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| self.last.clone()))
    }
}

/// `explode(substr($content, 0, 24), $content)`.
pub fn explode_boundary(response: &ResponseHandle) -> Vec<String> {
    let content = content(response).unwrap();
    let boundary = &content[..24];
    content.split(boundary).map(str::to_string).collect()
}

/// `new Response($content)` with `setStatusCode($status)`.
pub fn status_response(content: &str, status: i64) -> ResponseHandle {
    let r = new_response(content, 200, &[]);
    r.with_mut(|r| r.set_status_code(status, None).map(|_| ()))
        .unwrap();
    r
}

/// `$request->getContent()` with `$input` in `php://input`.
pub fn body_read_with_input(request: &RequestHandle, input: &str) -> String {
    symfony_http_foundation::php::with_globals(|g| g.input = input.as_bytes().into());
    let body = request.with_mut(|r| r.get_content(false).unwrap());
    symfony_http_foundation::php::with_globals(|g| g.input = [].into());
    let ContentValue::String(body) = body else {
        panic!("the content is a resource")
    };
    body.to_string_lossy().into_owned()
}
