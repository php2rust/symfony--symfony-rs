//! Port of Symfony\Component\HttpKernel\Debug\TraceableEventDispatcher.php:
//! the event-dispatcher's `TraceableEventDispatcher` with stopwatch
//! sections per request (`_stopwatch_token`) and the `controller` event.
//!
//! Upstream: symfony/http-kernel Debug/TraceableEventDispatcher.php

use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher::debug::{
    DispatchHooks, Options, TraceableEventDispatcher as BaseTraceableEventDispatcher,
};
use symfony_event_dispatcher::{EventDispatcherInterface, EventObject, Throwable};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_stopwatch::Stopwatch;

use crate::event::{RequestEvent, ResponseEvent, TerminateEvent};
use crate::exception::{PhpClass, PhpException};

/// `$this->disabled`: while it returns true, nothing is traced.
pub type Disabled = Arc<dyn Fn() -> bool + Send + Sync>;

/// `bin2hex(random_bytes(3))`.
fn stopwatch_token() -> Result<String, Throwable> {
    let mut bytes = [0u8; 3];
    getrandom::fill(&mut bytes).map_err(|e| -> Throwable {
        Box::new(PhpException::new(PhpClass::RuntimeException, e.to_string()))
    })?;
    Ok(bytes.iter().fold(String::new(), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    }))
}

/// `$event->getRequest()` of the kernel events the hooks read.
fn request_of(event: &dyn EventObject) -> Option<RequestHandle> {
    if let Some(e) = event.downcast_ref::<RequestEvent>() {
        return Some(e.get_request().clone());
    }
    if let Some(e) = event.downcast_ref::<ResponseEvent>() {
        return Some(e.get_request().clone());
    }
    event
        .downcast_ref::<TerminateEvent>()
        .map(|e| e.get_request().clone())
}

/// `$event->getRequest()->attributes->get('_stopwatch_token')` as a
/// section id.
fn section_id(event: &dyn EventObject) -> Option<String> {
    let token = request_of(event)?.with(|r| r.attributes().get("_stopwatch_token", Value::Null));
    (!token.is_null()).then(|| {
        token
            .to_php_string()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    })
}

/// `beforeDispatch()` and `afterDispatch()`.
struct Hooks {
    stopwatch: Arc<Stopwatch>,
    disabled: Option<Disabled>,
}

impl Hooks {
    fn disabled(&self) -> bool {
        self.disabled.as_ref().is_some_and(|disabled| disabled())
    }
}

impl DispatchHooks for Hooks {
    fn before_dispatch(
        &self,
        event_name: &str,
        event: &mut dyn EventObject,
    ) -> Result<(), Throwable> {
        if self.disabled() {
            return Ok(());
        }
        match event_name {
            "kernel.request" => {
                if let Some(request) = request_of(event) {
                    let token = stopwatch_token()?;
                    request.with_mut(|r| {
                        r.attributes_mut()
                            .set("_stopwatch_token", Value::string(token));
                    });
                }
                // The root section is always there to open a child of.
                let _ = self.stopwatch.open_section(None);
            }
            "kernel.view" | "kernel.response" => {
                // stop only if a controller has been executed
                if self.stopwatch.is_started("controller") {
                    let _ = self.stopwatch.stop("controller");
                }
            }
            "kernel.terminate" => {
                // There is a very special case when using built-in AppCache class as kernel wrapper, in the case
                // of an ESI request leading to a `stale` response [B]  inside a `fresh` cached response [A].
                // In this case, `$token` contains the [B] debug token, but the  open `stopwatch` section ID
                // is equal to the [A] debug token. Trying to reopen section with the [B] token throws an exception
                // which must be caught.
                if let Some(id) = section_id(event) {
                    let _ = self.stopwatch.open_section(Some(&id));
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn after_dispatch(
        &self,
        event_name: &str,
        event: &mut dyn EventObject,
    ) -> Result<(), Throwable> {
        if self.disabled() {
            return Ok(());
        }
        match event_name {
            "kernel.controller_arguments" => {
                self.stopwatch.start("controller", Some("section"));
            }
            // The stop watch service might have been reset in the meantime;
            // in the special case described in `before_dispatch`, the
            // `$token` section does not exist: the LogicException is caught.
            "kernel.response" | "kernel.terminate" => {
                if let Some(id) = section_id(event) {
                    let _ = self.stopwatch.stop_section(&id);
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// `new TraceableEventDispatcher($dispatcher, $stopwatch, $logger,
/// $requestStack, $disabled)`; `options.hooks` is replaced by this
/// class's.
pub fn traceable_event_dispatcher<D: EventDispatcherInterface + 'static>(
    dispatcher: D,
    stopwatch: Arc<Stopwatch>,
    mut options: Options,
    disabled: Option<Disabled>,
) -> Arc<BaseTraceableEventDispatcher<D>> {
    options.disabled = disabled
        .clone()
        .map(|d| -> Box<dyn Fn() -> bool + Send + Sync> { Box::new(move || d()) });
    options.hooks = Some(Box::new(Hooks {
        stopwatch: Arc::clone(&stopwatch),
        disabled,
    }));
    BaseTraceableEventDispatcher::with_options(dispatcher, stopwatch, options)
}
