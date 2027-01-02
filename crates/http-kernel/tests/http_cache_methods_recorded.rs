//! A subclass of `HttpCache` that overrides its methods, checked against
//! `tests/data/http_cache_methods.json`, recorded by
//! `oracle/recorders/http_kernel_http_cache_methods.php`
//! (`scripts/record.sh http-kernel-http-cache-methods`): the methods in the
//! order of their calls, the trace and the answer.
//!
//! Upstream: none

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Handle;
use php2rs_rustfony_http_kernel::controller::ResponseHandle;
use php2rs_rustfony_http_kernel::exception::Throwable;
use php2rs_rustfony_http_kernel::http_cache::{
    CacheWasLockedException, Esi, HttpCache, HttpCacheMethods, Options, Store,
};
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernelInterface, TerminableInterface};
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_http_foundation::exception::Error;
use symfony_http_foundation::header_bag::{HeaderValues, ResponseHeaderBag};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

use crate::http_cache::{CacheDir, content, create_with, new_response};

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;

fn answer(request: &mut Request) -> Result<Response, Error> {
    let added = request.headers().get("X-Added", None);
    let added = added.unwrap_or_else(|| "none".into());
    let content = format!("{added} {}", request.get_method()?);
    let mut response = Response::new(
        Some(content.as_str()),
        200,
        ResponseHeaderBag::new([] as [(&str, HeaderValues); 0])?,
    )?;
    match &*request.get_path_info()?.to_string_lossy() {
        "/public" => {
            response.set_public()?.set_max_age(600)?;
        }
        "/etag" => {
            response.set_public()?.set_max_age(0)?;
            response.set_etag(Some(b"one"), false)?;
            response.is_not_modified(request)?;
        }
        "/parts" => {
            let parts = r#"[<esi:include src="/public" />]"#;
            response.set_content(Some(parts.into()))?;
            let control = r#"content="ESI/1.0""#;
            let headers = response.headers_mut();
            headers.set(b"Surrogate-Control", control, true)?;
        }
        _ => {}
    }
    Ok(response)
}

/// `Backend` of the recorder.
struct Backend;

impl HttpKernelInterface for Backend {
    fn handle(
        &self,
        request: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, Throwable> {
        let response = request.with_mut(answer).unwrap();
        Ok(Handle::new(response))
    }

    fn as_terminable_kernel(&self) -> Option<&dyn TerminableInterface> {
        Some(self)
    }
}

impl TerminableInterface for Backend {
    fn terminate(&self, _: &RequestHandle, _: &ResponseHandle) -> Result<(), Throwable> {
        Ok(())
    }
}

/// `OwnCache` of the recorder.
struct OwnCache {
    change: &'static str,
    calls: Mutex<Vec<String>>,
    was_locked: AtomicBool,
}

impl OwnCache {
    fn called(&self, method: impl Into<String>) {
        self.calls.lock().unwrap().push(method.into());
    }
}

impl HttpCacheMethods for OwnCache {
    fn handle(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        request_type: i64,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.called(format!("handle {request_type}"));
        if self.change == "handle" && request.with(|request| request.headers().has("X-Stop")) {
            return Ok(new_response("stopped", 403, &[]));
        }
        cache.handle_request(request, request_type, catch)
    }

    fn terminate(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        self.called("terminate");
        cache.terminate_request(request, response)
    }

    fn pass(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.called("pass");
        cache.parent_pass(request, catch)
    }

    fn invalidate(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.called("invalidate");
        if self.change == "invalidate" {
            return self.pass(cache, request, catch);
        }
        cache.parent_invalidate(request, catch)
    }

    fn lookup(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.called("lookup");
        if self.change == "lookup" && !self.was_locked.swap(true, Ordering::Relaxed) {
            return Err(Arc::new(CacheWasLockedException));
        }
        cache.parent_lookup(request, catch)
    }

    fn validate(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        entry: &ResponseHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.called("validate");
        cache.parent_validate(request, entry, catch)
    }

    fn fetch(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.called("fetch");
        cache.parent_fetch(request, catch)
    }

    fn forward(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        catch: bool,
        entry: Option<&ResponseHandle>,
    ) -> Result<ResponseHandle, Throwable> {
        self.called("forward");
        if self.change == "forward" {
            request
                .with_mut(|request| request.headers_mut().set(b"X-Added", "added", true))
                .unwrap();
        }
        cache.parent_forward(request, catch, entry)
    }

    fn store(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        self.called("store");
        if self.change == "store" {
            return Ok(());
        }
        cache.parent_store(request, response)
    }

    fn is_fresh_enough(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        entry: &ResponseHandle,
    ) -> Result<bool, Throwable> {
        self.called("isFreshEnough");
        Ok(self.change != "isFreshEnough" && cache.parent_is_fresh_enough(request, entry)?)
    }

    fn lock(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        entry: &ResponseHandle,
    ) -> Result<bool, Throwable> {
        self.called("lock");
        cache.parent_lock(request, entry)
    }

    fn process_response_body(
        &self,
        cache: &HttpCache,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        self.called("processResponseBody");
        cache.parent_process_response_body(request, response)
    }
}

#[rstest]
#[case::nothing("nothing")]
#[case::handle("handle")]
#[case::invalidate("invalidate")]
#[case::lookup("lookup")]
#[case::forward("forward")]
#[case::is_fresh_enough("isFreshEnough")]
#[case::store("store")]
fn a_subclass_overrides_the_methods(#[case] change: &'static str) {
    let recorded: Json =
        serde_json::from_str(include_str!("data/http_cache_methods.json")).unwrap();
    let recorded = recorded[change].as_array().unwrap();
    let directory = CacheDir::new();
    let options = Options {
        debug: true,
        ..Options::default()
    };
    let store = Store::new(directory.path(), None).unwrap();
    let cache = HttpCache::new(
        Arc::new(Backend),
        Arc::new(store),
        Some(Arc::new(Esi::new())),
        options,
    );
    let methods = Arc::new(OwnCache {
        change,
        calls: Mutex::default(),
        was_locked: AtomicBool::new(false),
    });
    cache.set_methods(Arc::clone(&methods) as _);
    let made: Vec<Json> = recorded
        .iter()
        .map(|step| {
            methods.calls.lock().unwrap().clear();
            let wanted = step["request"].as_str().unwrap();
            let request = match wanted.split_once(' ').unwrap() {
                ("STOP", path) => create_with(path, "GET", &[("HTTP_X_STOP", "1")], None),
                (method, path) => create_with(path, method, &[], None),
            };
            let response = cache.handle(&request, MAIN_REQUEST, true).unwrap();
            cache.terminate(&request, &response).unwrap();
            json!({
                "request": wanted,
                "calls": *methods.calls.lock().unwrap(),
                "log": cache.get_log().to_string_lossy(),
                "status": response.with(Response::get_status_code),
                "content": content(&response),
            })
        })
        .collect();
    assert_eq!(&made, recorded);
}
