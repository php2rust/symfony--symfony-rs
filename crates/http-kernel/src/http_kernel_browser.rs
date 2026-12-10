//! Port of Symfony\Component\HttpKernel\HttpKernelBrowser.php: a browser
//! that sends its requests to an HTTP kernel, in this process.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel HttpKernelBrowser.php
//!
//! [`HttpKernelBrowser`] is the browser-kit [`Client`] (the methods the
//! PHP class overrides); [`HttpKernelBrowser::browser`] gives the
//! `AbstractBrowser` that upstream's constructor builds. `ob_start()` is
//! the output that http-foundation records: what the response echoes
//! while it is captured is taken out of [`with_output`]'s calls, and
//! `flush()` does not reach the SAPI. `getScript()` is not ported: there
//! is no PHP process to run the request in (see `insulate()`).

use php_value::{Handle, Key, Number, PhpArray, PhpString, Thrown, Value};
use symfony_browser_kit::{AbstractBrowser, Client, CookieJar, Error, History};
use symfony_http_foundation::file_bag::uploaded_file;
use symfony_http_foundation::php::{
    OutputBuffer, OutputCall, PHP_OUTPUT_HANDLER_CLEANABLE, PHP_OUTPUT_HANDLER_FLUSHABLE,
    PHP_OUTPUT_HANDLER_REMOVABLE, UPLOAD_ERR_INI_SIZE, set_flush_hook, take_flush_hook,
    with_output,
};
use symfony_http_foundation::request::{Content, Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::uploaded_file::UploadedFile;

use crate::controller::ResponseHandle;
use crate::exception::{class_of, message_of};
use crate::http_kernel::HttpKernelInterface;
use crate::kernel::HttpKernelObject;

/// `Symfony\Component\HttpKernel\HttpKernelBrowser`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\HttpKernelBrowser";

/// `ob_start()`'s flags: `PHP_OUTPUT_HANDLER_STDFLAGS`.
const STDFLAGS: i64 =
    PHP_OUTPUT_HANDLER_CLEANABLE | PHP_OUTPUT_HANDLER_FLUSHABLE | PHP_OUTPUT_HANDLER_REMOVABLE;

/// `HttpKernelBrowser`'s own state: the kernel and the response whose
/// content `doRequest()` sent.
#[derive(Debug)]
pub struct HttpKernelBrowser {
    kernel: HttpKernelObject,
    catch_exceptions: bool,
    sent: Option<(ResponseHandle, PhpString)>,
}

impl HttpKernelBrowser {
    /// The client side of `new HttpKernelBrowser($kernel)`.
    pub fn new(kernel: HttpKernelObject) -> Self {
        Self {
            kernel,
            catch_exceptions: true,
            sent: None,
        }
    }

    /// `new HttpKernelBrowser($kernel, $server, $history, $cookieJar)`:
    /// redirects are not followed.
    pub fn browser(
        kernel: HttpKernelObject,
        server: &PhpArray,
        history: Option<History>,
        cookie_jar: Option<CookieJar>,
    ) -> AbstractBrowser<Self> {
        let mut browser = AbstractBrowser::new(Self::new(kernel), server, history, cookie_jar);
        browser.follow_redirects(false);
        browser
    }

    /// `$this->kernel`.
    pub fn kernel(&self) -> &HttpKernelObject {
        &self.kernel
    }

    /// `catchExceptions($catchExceptions)`: whether the kernel catches
    /// what is thrown while it handles a request.
    pub fn catch_exceptions(&mut self, catch_exceptions: bool) {
        self.catch_exceptions = catch_exceptions;
    }

    /// `filterFiles($files)`: test instances of the uploaded files, so
    /// that `move()` works on them; a file larger than the allowed size
    /// (php.ini) becomes an invalid one with `UPLOAD_ERR_INI_SIZE`.
    ///
    /// # Errors
    ///
    /// `FileNotFoundException`, for a valid file that is not there.
    pub fn filter_files(files: &PhpArray) -> Result<PhpArray, Error> {
        let mut filtered = PhpArray::new();
        for (key, value) in files.iter() {
            if let Value::Array(array) = value {
                filtered.insert(key.clone(), Value::Array(Self::filter_files(array)?));
            } else if let Some(file) = uploaded_file(value) {
                let file = if file.is_valid()
                    && exceeds(file.get_size().map_err(|e| thrown(&e))?.unwrap_or(0))
                {
                    UploadedFile::new(
                        "",
                        file.get_client_original_name().clone(),
                        Some(file.get_client_mime_type().clone()),
                        Some(UPLOAD_ERR_INI_SIZE),
                        true,
                    )
                } else {
                    UploadedFile::new(
                        file.get_pathname(),
                        file.get_client_original_name().clone(),
                        Some(file.get_client_mime_type().clone()),
                        Some(file.get_error()),
                        true,
                    )
                }
                .map_err(|e| thrown(&e))?;
                filtered.insert(key.clone(), Value::Object(std::sync::Arc::new(file)));
            }
        }
        Ok(filtered)
    }
}

impl Client for HttpKernelBrowser {
    type Request = RequestHandle;
    type Response = ResponseHandle;

    /// `doRequest($request)`: the content is sent before the kernel is
    /// terminated, as when serving a real request.
    fn do_request(&mut self, request: &RequestHandle) -> Result<ResponseHandle, Error> {
        let response = self
            .kernel
            .http_kernel()
            .handle(
                request,
                <dyn HttpKernelInterface>::MAIN_REQUEST,
                self.catch_exceptions,
            )
            .map_err(|e| thrown(&*e))?;

        let (content, sent) = capture(|| {
            response
                .with_mut(|r| r.send_content().map(|_| ()))
                .map_err(|e| thrown(&*e))
        });
        self.sent = Some((response.clone(), content));
        sent?;

        if let Some(terminable) = self.kernel.as_terminable() {
            terminable
                .terminate(request, &response)
                .map_err(|e| thrown(&*e))?;
        }

        Ok(response)
    }

    /// `filterRequest($request)`.
    fn filter_request(
        &mut self,
        request: &symfony_browser_kit::Request,
    ) -> Result<RequestHandle, Error> {
        let server = request.get_server();
        let mut http_request = Request::create_with(
            request.get_uri(),
            Create {
                method: Some(PhpString::from(request.get_method())),
                parameters: request.get_parameters().clone(),
                cookies: request.get_cookies().clone(),
                files: request.get_files().clone(),
                server: server.clone(),
                content: request
                    .get_content()
                    .map_or(Content::Null, |c| Content::String(c.clone())),
            },
        )
        .map_err(|e| thrown(&e))?;
        // !isset($server['HTTP_ACCEPT'])
        if server
            .get(&Key::from("HTTP_ACCEPT"))
            .is_none_or(Value::is_null)
        {
            http_request.headers_mut().remove("Accept");
        }

        let files = Self::filter_files(http_request.files().all())?;
        for (key, value) in files.iter() {
            http_request
                .files_mut()
                .set(&key_string(key), value.clone())
                .map_err(|e| thrown(&e))?;
        }

        Ok(Handle::new(http_request))
    }

    /// `filterResponse($response)`.
    fn filter_response(
        &mut self,
        response: &ResponseHandle,
    ) -> Result<symfony_browser_kit::Response, Error> {
        let content = match self.sent.take() {
            Some((sent, content)) if sent.same(response) => content,
            sent => {
                self.sent = sent;
                let (content, sent) = capture(|| {
                    response
                        .with_mut(|r| r.send_content().map(|_| ()))
                        .map_err(|e| thrown(&*e))
                });
                sent?;
                content
            }
        };

        let (status, headers) = response.with(|r| {
            let mut headers = PhpArray::new();
            for (name, values) in r.headers().all().iter() {
                let values = PhpArray::list(
                    values
                        .iter()
                        .map(|v| v.clone().map_or(Value::Null, Value::String)),
                );
                headers.insert(name.clone(), Value::Array(values));
            }
            (r.get_status_code(), headers)
        });

        Ok(symfony_browser_kit::Response::new(content, status, headers))
    }
}

/// `$size > UploadedFile::getMaxFilesize()`.
fn exceeds(size: i64) -> bool {
    match UploadedFile::get_max_filesize() {
        Number::Int(max) => size > max,
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP compares an int with a float as floats"
        )]
        Number::Float(max) => size as f64 > max,
    }
}

/// What `f` echoes, as an `ob_start()` callback that keeps the chunks
/// and returns `''` collects it, then `ob_end_clean()`.
fn capture<R>(f: impl FnOnce() -> R) -> (PhpString, R) {
    let start = with_output(|o| {
        o.buffers.push(OutputBuffer {
            flags: Some(STDFLAGS),
            del: None,
        });
        o.calls.len()
    });
    let hook = take_flush_hook();
    let result = f();
    set_flush_hook(hook);

    let content = with_output(|o| {
        o.buffers.pop();
        let mut content = Vec::new();
        let mut kept = Vec::new();
        for call in o.calls.drain(start..) {
            match call {
                OutputCall::Echo(text) => content.extend_from_slice(text.as_bytes()),
                // Output calls end in the buffer, which is cleaned.
                OutputCall::Flush
                | OutputCall::ObFlush
                | OutputCall::ObEndFlush
                | OutputCall::ObEndClean => {}
                call => kept.push(call),
            }
        }
        o.calls.extend(kept);
        content
    });
    (PhpString::from(content), result)
}

/// A file bag key as `FileBag::set()` takes it; the bag's keys were
/// already checked to be UTF-8 when the request was created.
fn key_string(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

/// A PHP throwable as browser-kit passes it on.
fn thrown(e: &(dyn std::error::Error + 'static)) -> Error {
    if let Some(e) = e.downcast_ref::<Thrown>() {
        return Error::Thrown(e.clone());
    }
    Error::Thrown(Thrown::new(class_of(e), message_of(e), 0))
}
