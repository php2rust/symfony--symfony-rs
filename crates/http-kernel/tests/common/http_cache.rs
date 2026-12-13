//! Helpers the HttpCache tests share: requests and responses built as the
//! tests build them, and a cache directory of their own for each test.
//!
//! PHP's tests share `sys_get_temp_dir().'/http_cache'`; Rust runs tests
//! in parallel, so each test gets its own directory, removed on drop.
//!
//! Upstream: none

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::{Handle, PhpArray, PhpString, Value};
use symfony_http_foundation::header_bag::{HeaderValues, ResponseHeaderBag};
use symfony_http_foundation::request::{Content, Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;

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
pub fn response(content: &str, status: i64, headers: Headers<'_>) -> ResponseHandle {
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
pub fn create_with(uri: &str, method: &str, server: &[(&str, &str)], content: Option<&str>) -> RequestHandle {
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
    response.with(|r| r.headers().get(name, None).map(|v| v.to_string_lossy().into_owned()))
}

/// `$response->getContent()`.
pub fn content(response: &ResponseHandle) -> Option<String> {
    response.with(|r| r.get_content().map(|c| c.to_string_lossy().into_owned()))
}
