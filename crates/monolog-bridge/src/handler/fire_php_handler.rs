//! Port of Symfony\Bridge\Monolog\Handler\FirePHPHandler.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Handler/FirePHPHandler.php

use std::cell::Cell;
use std::sync::Arc;

use monolog::handler::{
    FirePHPHandler as BaseFirePHPHandler, FormattableHandlerInterface, HandlerInterface,
    ProcessableHandlerInterface,
};
use monolog::{LevelSpec, LogRecord};
use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::Thrown;
use symfony_event_dispatcher::{Callable, EventDispatcherInterface, EventObject, UndefinedMethod};
use symfony_http_foundation::request::Request;
use symfony_http_kernel::event::ResponseEvent;

use super::browser_headers::{ResponseRequest, user_agent};
use crate::processor::listener_type_error;

/// `Symfony\Bridge\Monolog\Handler\FirePHPHandler`.
pub const CLASS: &str = "Symfony\\Bridge\\Monolog\\Handler\\FirePHPHandler";

thread_local! {
    /// `self::$sendHeaders`, which `onKernelResponse()` turns off for a
    /// client without the extension.
    static SEND_HEADERS: Cell<bool> = const { Cell::new(true) };
}

/// `FirePHPHandler`: Monolog's handler, its headers set on the kernel response.
#[derive(Debug)]
pub struct FirePHPHandler {
    inner: BaseFirePHPHandler,
    request: Arc<ResponseRequest>,
}

impl FirePHPHandler {
    /// `new FirePHPHandler($level, $bubble)`; `is_web_request` is
    /// `isWebRequest()` (`PHP_SAPI` is not `cli`).
    ///
    /// # Errors
    ///
    /// `Psr\Log\InvalidArgumentException` for an unknown level.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's two flags and isWebRequest()"
    )]
    pub fn new(
        level: impl Into<LevelSpec>,
        bubble: bool,
        is_web_request: bool,
    ) -> Result<Self, Thrown> {
        let request = ResponseRequest::new(&SEND_HEADERS, is_web_request, "FirePHP/1.0");
        Ok(Self {
            inner: BaseFirePHPHandler::new(level, bubble, Arc::clone(&request) as _)?,
            request,
        })
    }

    /// Resets the static properties (Monolog's and the bridge's), as a
    /// new PHP process has them.
    pub fn reset_static() {
        BaseFirePHPHandler::reset_static();
        SEND_HEADERS.set(true);
    }

    /// `onKernelResponse($event)`: adds the headers to the response once
    /// it's created.
    pub fn on_kernel_response(&self, event: &ResponseEvent) {
        self.request.on_kernel_response(event, accepts);
    }
}

/// A `FirePHP` user agent or an `X-FirePHP-Version` header.
fn accepts(request: &Request) -> bool {
    let agent = Pcre::new(br"{\bFirePHP/\d+\.\d+\b}")
        .ok()
        .and_then(|regex| regex.is_match(&user_agent(request)).ok())
        .unwrap_or(false);
    agent || request.headers().has("X-FirePHP-Version")
}

impl HandlerInterface for FirePHPHandler {
    fn is_handling(&self, record: &LogRecord) -> bool {
        self.inner.is_handling(record)
    }

    fn handle(&self, record: LogRecord) -> Result<bool, Thrown> {
        self.inner.handle(record)
    }

    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        self.inner.handle_batch(records)
    }

    fn close(&self) -> Result<(), Thrown> {
        self.inner.close()
    }

    fn reset(&self) {
        self.inner.reset();
    }

    fn class(&self) -> String {
        CLASS.to_owned()
    }

    fn as_processable(&self) -> Option<&dyn ProcessableHandlerInterface> {
        self.inner.as_processable()
    }

    fn as_formattable(&self) -> Option<&dyn FormattableHandlerInterface> {
        self.inner.as_formattable()
    }
}

impl Callable for FirePHPHandler {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _: &str,
        _: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "onKernelResponse" => {
                let event = event
                    .downcast_ref::<ResponseEvent>()
                    .ok_or_else(|| listener_type_error(CLASS, method, ResponseEvent::CLASS))?;
                self.on_kernel_response(event);
                Ok(())
            }
            _ => Err(UndefinedMethod::error(CLASS, method)),
        }
    }
}
