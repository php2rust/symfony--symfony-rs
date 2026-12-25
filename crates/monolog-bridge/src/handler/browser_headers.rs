//! What `ChromePhpHandler` and `FirePHPHandler` share: their headers wait
//! for the response, which `onKernelResponse()` gives them.
//!
//! Monolog's handlers send their headers through a [`WebRequest`]; the
//! bridge gives them [`ResponseRequest`], which keeps the headers (or sets
//! them on the response once there is one) and accepts the headers, as
//! the bridge's `headersAccepted()` does: the user agent is checked on
//! the kernel response instead.
//!
//! Upstream: none

use std::cell::Cell;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::LocalKey;

use monolog::handler::web_request::WebRequest;
use symfony_http_foundation::request::Request;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::ResponseEvent;

/// The bridge's `self::$sendHeaders` of a handler class. PHP keeps it for
/// one request; a request has its own thread here, so a client without the
/// extension does not turn the headers off for the others.
pub type SendHeaders = LocalKey<Cell<bool>>;

/// The headers kept until the response, and the response.
#[derive(Debug, Default)]
struct Pending {
    /// `$this->headers`: a header set again keeps its place.
    headers: Vec<(String, String)>,
    /// `$this->response`.
    response: Option<ResponseHandle>,
}

/// The request a bridge browser handler gives to Monolog's handler.
#[derive(Debug)]
pub struct ResponseRequest {
    pending: Mutex<Pending>,
    send_headers: &'static SendHeaders,
    /// `isWebRequest()`.
    is_web_request: bool,
    /// A user agent Monolog's `headersAccepted()` accepts.
    accepted_user_agent: &'static str,
}

impl ResponseRequest {
    /// A request for a handler class whose `self::$sendHeaders` is
    /// `send_headers`.
    pub fn new(
        send_headers: &'static SendHeaders,
        is_web_request: bool,
        accepted_user_agent: &'static str,
    ) -> Arc<Self> {
        Arc::new(Self {
            pending: Mutex::default(),
            send_headers,
            is_web_request,
            accepted_user_agent,
        })
    }

    fn pending(&self) -> MutexGuard<'_, Pending> {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `onKernelResponse($event)`: for a main request, the headers go to
    /// the response when `accepts` the request, else no header is sent
    /// any more.
    pub fn on_kernel_response(
        &self,
        event: &ResponseEvent,
        accepts: impl FnOnce(&Request) -> bool,
    ) {
        if !event.is_main_request() {
            return;
        }

        let mut pending = self.pending();
        if !event.get_request().with(accepts) {
            self.send_headers.set(false);
            pending.headers.clear();
            return;
        }

        let response = event.get_response().clone();
        for (header, content) in pending.headers.drain(..) {
            set_header(&response, &header, &content);
        }
        pending.response = Some(response);
    }

    /// `sendHeader($header, $content)`.
    fn send_header(&self, header: &str, content: &str) {
        if !self.send_headers.get() {
            return;
        }

        let mut pending = self.pending();
        if let Some(response) = &pending.response {
            set_header(response, header, content);
        } else if let Some(entry) = pending.headers.iter_mut().find(|(name, _)| name == header) {
            content.clone_into(&mut entry.1);
        } else {
            pending
                .headers
                .push((header.to_owned(), content.to_owned()));
        }
    }
}

/// `$response->headers->set($header, $content)`.
fn set_header(response: &ResponseHandle, header: &str, content: &str) {
    response.with_mut(|response| {
        // A plain header never fails: only `Set-Cookie` values are parsed.
        let _ = response.headers_mut().set(header.as_bytes(), content, true);
    });
}

impl WebRequest for ResponseRequest {
    fn is_web_request(&self) -> bool {
        self.is_web_request
    }

    /// The user agent that makes Monolog's `headersAccepted()` true: the
    /// bridge's `headersAccepted()` is always true.
    fn server(&self, name: &str) -> Option<String> {
        (name == "HTTP_USER_AGENT").then(|| self.accepted_user_agent.to_owned())
    }

    fn headers_sent(&self) -> bool {
        false
    }

    /// Monolog's `header("$header: $content")`.
    fn header(&self, line: &str) {
        if let Some((header, content)) = line.split_once(": ") {
            self.send_header(header, content);
        }
    }

    fn headers_list(&self) -> Vec<String> {
        Vec::new()
    }

    fn echo(&self, _: &[u8]) {}
}

/// `$request->headers->get('User-Agent', '')`.
pub fn user_agent(request: &Request) -> Vec<u8> {
    request
        .headers()
        .get("User-Agent", Some(""))
        .map_or_default(|agent| agent.as_bytes().to_vec())
}
