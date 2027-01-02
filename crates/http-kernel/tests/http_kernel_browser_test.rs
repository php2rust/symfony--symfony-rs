//! HttpKernelBrowserTest.php at symfony/http-kernel v8.2.3, on
//! `HttpKernelBrowser`. Names and assertions are PHPUnit's.
//!
//! Adapted where PHP has something Rust has not:
//! - `TestHttpKernel` is an `HttpKernel` whose resolver gives a controller
//!   answering `'Request: '.$request->getRequestUri()`;
//! - `assertInstanceOf()` on the browser's requests and responses is the
//!   type of the getters' answers, checked by the compiler;
//! - `filterResponse()`, protected in PHP, is the `Client` method;
//! - `expectOutputString('')` reads the recorded output calls;
//! - the mocked `UploadedFile` of
//!   `testUploadedFileWhenSizeExceedsUploadMaxFileSize` whose `getSize()`
//!   is `PHP_INT_MAX` is a real file larger than `getMaxFilesize()` (2M,
//!   PHP's default ini), which takes the same branch;
//! - `time-sensitive`: the cookie tests run on a mocked clock.
//!
//! Upstream: symfony/http-kernel Tests/HttpKernelBrowserTest.php

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::path::from_path;
use php2rs_compatibility_tools::value::{
    Handle, Key, PhpArray, PhpString, Value, clock, php_array,
};
use php2rs_rustfony_http_kernel::controller::{
    ArgumentResolverInterface, Controller, ControllerResolverInterface, ControllerResult,
    Parameter, ResponseHandle,
};
use php2rs_rustfony_http_kernel::exception::Throwable;
use php2rs_rustfony_http_kernel::http_kernel::{
    HttpKernel, HttpKernelInterface, Options, TerminableInterface,
};
use php2rs_rustfony_http_kernel::http_kernel_browser::HttpKernelBrowser;
use php2rs_rustfony_http_kernel::kernel::HttpKernelObject;
use symfony_browser_kit::{AbstractBrowser, Client, RequestOptions};
use symfony_event_dispatcher::EventDispatcher;
use symfony_http_foundation::cookie::{Cookie, Expire, Options as CookieOptions};
use symfony_http_foundation::file_bag::uploaded_file;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::php::{
    Globals, OutputCall, UPLOAD_ERR_INI_SIZE, UPLOAD_ERR_NO_FILE, UPLOAD_ERR_OK, set_globals,
    with_output,
};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::streamed_response::{self, CallbackOrChunks};
use symfony_http_foundation::uploaded_file::UploadedFile;

/// `getController()`: `$this->callController(...)`.
struct TestResolver;

impl ControllerResolverInterface for TestResolver {
    fn get_controller(&self, request: &RequestHandle) -> Result<Option<Controller>, Throwable> {
        let request = request.clone();
        Ok(Some(Controller::new(move |_| {
            let uri = request
                .with_mut(symfony_http_foundation::request::Request::get_request_uri)
                .map_err(|e| Arc::new(e) as Throwable)?;
            let mut content = b"Request: ".to_vec();
            content.extend_from_slice(uri.as_bytes());
            let response = Response::new(
                Some(PhpString::from(content)),
                200,
                ResponseHeaderBag::empty(),
            )
            .map_err(|e| Arc::new(e) as Throwable)?;
            Ok(ControllerResult::Response(Handle::new(response)))
        })))
    }
}

/// `getArguments()`: `[$request]`; the controller holds the request.
struct TestArguments;

impl ArgumentResolverInterface for TestArguments {
    fn get_arguments(
        &self,
        _request: &RequestHandle,
        _controller: &Controller,
        _reflector: &[Parameter],
    ) -> Result<Vec<Value>, Throwable> {
        Ok(Vec::new())
    }
}

/// `new TestHttpKernel()`.
fn test_http_kernel() -> HttpKernelObject {
    set_globals(Globals::default());
    let kernel = HttpKernel::new(
        Arc::new(EventDispatcher::new()),
        Arc::new(TestResolver),
        Options {
            request_stack: None,
            argument_resolver: Arc::new(TestArguments),
            handle_all_throwables: true,
        },
    );
    HttpKernelObject::terminable(
        "Symfony\\Component\\HttpKernel\\Tests\\TestHttpKernel",
        kernel,
    )
}

/// `new HttpKernelBrowser($kernel)`.
fn browser(kernel: HttpKernelObject) -> AbstractBrowser<HttpKernelBrowser> {
    HttpKernelBrowser::browser(kernel, &PhpArray::new(), None, None)
}

fn get(client: &mut AbstractBrowser<HttpKernelBrowser>, uri: &str) {
    client
        .request("GET", uri, RequestOptions::default())
        .unwrap();
}

fn post_files(client: &mut AbstractBrowser<HttpKernelBrowser>, files: PhpArray) {
    let options = RequestOptions {
        files,
        ..RequestOptions::default()
    };
    client.request("POST", "/", options).unwrap();
}

fn response_content(client: &AbstractBrowser<HttpKernelBrowser>) -> String {
    client.get_response().unwrap().with(|r| {
        r.get_content()
            .map_or_else(String::new, |c| c.to_string_lossy().into_owned())
    })
}

/// `$client->getRequest()->files->all()`.
fn request_files(client: &AbstractBrowser<HttpKernelBrowser>) -> PhpArray {
    client
        .get_request()
        .unwrap()
        .with(|r| r.files().all().clone())
}

/// `tempnam(sys_get_temp_dir(), $prefix)` holding `size` bytes.
fn temp_file(prefix: &str, size: usize) -> PathBuf {
    let path = std::env::temp_dir().join(format!("{prefix}{}", std::process::id()));
    std::fs::write(&path, vec![b'1'; size]).unwrap();
    path
}

fn new_response() -> ResponseHandle {
    Handle::new(Response::new(None::<PhpString>, 200, ResponseHeaderBag::empty()).unwrap())
}

/// `new Cookie($name, $value, '1234728000', '/foo', 'example.com',
/// true, true, false, null)`: the expiry is
/// `createFromFormat('j-M-Y H:i:s T', '15-Feb-2009 20:00:00 GMT')->format('U')`.
fn cookie(name: &str, value: &str) -> Cookie {
    Cookie::new(
        name,
        CookieOptions {
            value: Some(PhpString::from(value)),
            expire: Expire::Text(PhpString::from("1234728000")),
            path: Some(PhpString::from("/foo")),
            domain: Some(PhpString::from("example.com")),
            secure: Some(true),
            http_only: true,
            raw: false,
            same_site: None,
            partitioned: false,
        },
    )
    .unwrap()
}

fn content_of(
    client: &mut AbstractBrowser<HttpKernelBrowser>,
    response: &ResponseHandle,
) -> String {
    client
        .client_mut()
        .filter_response(response)
        .unwrap()
        .get_content()
        .to_string_lossy()
        .into_owned()
}

#[test]
fn testDoRequest() {
    let mut client = browser(test_http_kernel());

    get(&mut client, "/");
    assert_eq!("Request: /", response_content(&client));
    assert!(client.get_internal_request().is_ok());
    assert!(client.get_request().is_ok());
    assert!(client.get_internal_response().is_ok());
    assert!(client.get_response().is_ok());

    get(&mut client, "http://www.example.com/");
    assert_eq!("Request: /", response_content(&client));
    let host = client
        .get_request()
        .unwrap()
        .with_mut(|r| r.get_host().unwrap());
    assert_eq!("www.example.com", host.to_string_lossy());

    get(
        &mut client,
        "http://www.example.com/?parameter=http://example.com",
    );
    let uri = client
        .get_request()
        .unwrap()
        .with_mut(|r| r.get_uri().unwrap());
    assert_eq!(
        "http://www.example.com/?parameter=http%3A%2F%2Fexample.com",
        uri.to_string_lossy()
    );
}

/// The anonymous kernel of
/// `testKernelIsTerminatedAfterTheResponseContentIsSent`.
#[derive(Default)]
struct CallsKernel {
    calls: Arc<Mutex<Vec<&'static str>>>,
}

impl HttpKernelInterface for CallsKernel {
    fn handle(
        &self,
        _request: &RequestHandle,
        _request_type: i64,
        _catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        let calls = self.calls.clone();
        let response = streamed_response::new(
            CallbackOrChunks::Callback(Arc::new(move || {
                calls.lock().unwrap().push("sendContent");
                streamed_response::echo("streamed content");
                Ok(())
            })),
            200,
            ResponseHeaderBag::empty(),
        )
        .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(Handle::new(response))
    }
}

impl TerminableInterface for CallsKernel {
    fn terminate(
        &self,
        _request: &RequestHandle,
        _response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        self.calls.lock().unwrap().push("terminate");
        Ok(())
    }
}

#[test]
fn testKernelIsTerminatedAfterTheResponseContentIsSent() {
    set_globals(Globals::default());
    let kernel = Arc::new(CallsKernel::default());
    let calls = kernel.calls.clone();

    let mut client = browser(HttpKernelObject::terminable("class@anonymous", kernel));
    get(&mut client, "/");

    assert_eq!(vec!["sendContent", "terminate"], *calls.lock().unwrap());
    assert_eq!(
        "streamed content",
        client
            .get_internal_response()
            .unwrap()
            .get_content()
            .to_string_lossy()
    );
}

/// The anonymous kernel of `testStreamedResponseThatFlushesIsCaptured`.
struct FlushingKernel;

impl HttpKernelInterface for FlushingKernel {
    fn handle(
        &self,
        _request: &RequestHandle,
        _request_type: i64,
        _catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        let response = streamed_response::new(
            CallbackOrChunks::Callback(Arc::new(|| {
                for chunk in ["strea", "med ", "content"] {
                    streamed_response::echo(chunk);
                    // @ob_flush();
                    with_output(|o| o.calls.push(OutputCall::ObFlush));
                    streamed_response::flush();
                }
                Ok(())
            })),
            200,
            ResponseHeaderBag::empty(),
        )
        .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(Handle::new(response))
    }
}

#[test]
fn testStreamedResponseThatFlushesIsCaptured() {
    set_globals(Globals::default());
    let mut client = browser(HttpKernelObject::new(
        "class@anonymous",
        Arc::new(FlushingKernel),
    ));

    get(&mut client, "/");

    // $this->expectOutputString('');
    let output: Vec<OutputCall> = with_output(|o| o.calls.clone());
    assert_eq!(Vec::<OutputCall>::new(), output);
    assert_eq!(0, with_output(|o| o.buffers.len()));
    assert_eq!(
        "streamed content",
        client
            .get_internal_response()
            .unwrap()
            .get_content()
            .to_string_lossy()
    );
}

#[test]
fn testFilterResponseConvertsCookies() {
    let _clock = clock::mock(1_700_000_000);
    let mut client = browser(test_http_kernel());

    let response = new_response();
    let cookie1 = cookie("foo", "bar");
    response.with_mut(|r| r.headers_mut().set_cookie(cookie1.clone()));
    let dom_response = client.client_mut().filter_response(&response).unwrap();
    assert_eq!(
        Some(cookie1.to_php_string().to_string_lossy().into_owned()),
        dom_response.get_header("Set-Cookie")
    );

    let response = new_response();
    let cookie1 = cookie("foo", "bar");
    let cookie2 = cookie("foo1", "bar1");
    response.with_mut(|r| {
        r.headers_mut().set_cookie(cookie1.clone());
        r.headers_mut().set_cookie(cookie2.clone());
    });
    let dom_response = client.client_mut().filter_response(&response).unwrap();
    assert_eq!(
        Some(cookie1.to_php_string().to_string_lossy().into_owned()),
        dom_response.get_header("Set-Cookie")
    );
    assert_eq!(
        vec![
            cookie1.to_php_string().to_string_lossy().into_owned(),
            cookie2.to_php_string().to_string_lossy().into_owned(),
        ],
        dom_response.get_header_values("Set-Cookie")
    );
}

#[test]
fn testFilterResponseSupportsStreamedResponses() {
    let mut client = browser(test_http_kernel());

    let response = Handle::new(
        streamed_response::new(
            CallbackOrChunks::Callback(Arc::new(|| {
                streamed_response::echo("foo");
                Ok(())
            })),
            200,
            ResponseHeaderBag::empty(),
        )
        .unwrap(),
    );

    assert_eq!("foo", content_of(&mut client, &response));
}

#[test]
fn testFilterResponseSupportsStreamedResponsesWithChunks() {
    let mut client = browser(test_http_kernel());

    let response = Handle::new(
        streamed_response::new(
            CallbackOrChunks::Chunks(vec![PhpString::from("foo")]),
            200,
            ResponseHeaderBag::empty(),
        )
        .unwrap(),
    );

    assert_eq!("foo", content_of(&mut client, &response));
}

#[test]
fn testUploadedFile() {
    let source = temp_file("source_http_kernel_browser", 1);
    let source_bytes = from_path(&source);
    let target = std::env::temp_dir().join(format!("sf.moved.file{}", std::process::id()));
    let _ = std::fs::remove_file(&target);

    let mut client = browser(test_http_kernel());

    let files = [
        Value::Array(php_array! {
            "tmp_name" => Value::string(source_bytes.clone()),
            "name" => "original",
            "type" => "mime/original",
            "size" => Value::Null,
            "error" => UPLOAD_ERR_OK,
        }),
        Value::Object(Arc::new(
            UploadedFile::new(
                source_bytes,
                "original",
                Some(PhpString::from("mime/original")),
                Some(UPLOAD_ERR_OK),
                true,
            )
            .unwrap(),
        )),
    ];

    let mut last = None;
    for file in files {
        post_files(&mut client, php_array! { "foo" => file });

        let files = request_files(&client);

        assert_eq!(1, files.len());

        let file = files.get(&Key::from("foo")).unwrap().clone();
        let uploaded = uploaded_file(&file).unwrap();

        assert_eq!(
            "original",
            uploaded.get_client_original_name().to_string_lossy()
        );
        assert_eq!(
            "mime/original",
            uploaded.get_client_mime_type().to_string_lossy()
        );
        assert_eq!(Some(1), uploaded.get_size().unwrap());
        last = Some(file);
    }

    let file = last.unwrap();
    let target_bytes = from_path(&target);
    let directory = php2rs_compatibility_tools::value::path::dirname(&target_bytes);
    let name = php2rs_compatibility_tools::value::path::basename(&target_bytes);
    uploaded_file(&file)
        .unwrap()
        .move_to(&directory, Some(name))
        .unwrap();

    assert!(target.exists());
    std::fs::remove_file(&target).unwrap();
    let _ = std::fs::remove_file(&source);
}

#[test]
fn testUploadedFileWhenNoFileSelected() {
    let mut client = browser(test_http_kernel());

    let file = php_array! {
        "tmp_name" => "",
        "name" => "",
        "type" => "",
        "size" => 0,
        "error" => UPLOAD_ERR_NO_FILE,
    };

    post_files(&mut client, php_array! { "foo" => Value::Array(file) });

    let files = request_files(&client);

    assert_eq!(1, files.len());
    assert!(files.get(&Key::from("foo")).unwrap().is_null());
}

#[test]
fn testUploadedFileWhenSizeExceedsUploadMaxFileSize() {
    // Larger than getMaxFilesize(), 2M with PHP's default ini.
    let source = temp_file("source_http_kernel_browser_large", 3 * 1024 * 1024);

    let mut client = browser(test_http_kernel());

    let file = UploadedFile::new(
        from_path(&source),
        "original",
        Some(PhpString::from("mime/original")),
        Some(UPLOAD_ERR_OK),
        true,
    )
    .unwrap();

    post_files(&mut client, PhpArray::list([Value::Object(Arc::new(file))]));

    let files = request_files(&client);

    assert_eq!(1, files.len());

    let file = files.get(&Key::Int(0)).unwrap();
    let file = uploaded_file(file).unwrap();

    assert!(!file.is_valid());
    assert_eq!(UPLOAD_ERR_INI_SIZE, file.get_error());
    assert_eq!(
        "mime/original",
        file.get_client_mime_type().to_string_lossy()
    );
    assert_eq!(
        "original",
        file.get_client_original_name().to_string_lossy()
    );
    // getSize() of the path '' is false, which assertEquals(0, ...)
    // accepts.
    assert_eq!(None, file.get_size().unwrap());

    std::fs::remove_file(&source).unwrap();
}

#[test]
fn testAcceptHeaderNotSet() {
    let mut client = browser(test_http_kernel());

    get(&mut client, "/");
    assert!(
        !client
            .get_request()
            .unwrap()
            .with(|r| r.headers().has("Accept"))
    );

    let options = RequestOptions {
        server: php_array! { "HTTP_ACCEPT" => "application/ld+json" },
        ..RequestOptions::default()
    };
    client.request("GET", "/", options).unwrap();
    assert_eq!(
        Some(PhpString::from("application/ld+json")),
        client
            .get_request()
            .unwrap()
            .with(|r| r.headers().get("Accept", None))
    );
}
