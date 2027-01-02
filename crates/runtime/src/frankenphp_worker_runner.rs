//! Port of Symfony\Component\Runtime\Runner\FrankenPhpWorkerRunner.php:
//! `FrankenPHP`'s worker mode. Each request runs the handler, which merges
//! the worker's `$_SERVER` (without `HTTP_*` entries, with
//! `APP_RUNTIME_MODE` set) into the request's, handles a `Request` made
//! from the globals, sends the response and terminates the kernel; the
//! kernel is then shut down and cloned when `FRANKENPHP_RESET_KERNEL` is
//! set.
//!
//! `$_SERVER` is `symfony-http-foundation`'s [`Globals`] `server` (what
//! `Request::createFromGlobals()` reads). `frankenphp_handle_request()`
//! is [`frankenphp_handle_request`]: the hook an adapter for `FrankenPHP` sets on
//! the thread, or, with none, one call of the handler and `false`, as the
//! function upstream's tests declare. `ignore_user_abort()`,
//! `xdebug_connect_to_client()`, `gc_status()`,
//! `gc_collect_cycles()` and `memory_reset_peak_usage()` have no
//! counterpart: Rust has no cycle collector. `clone $kernel` is
//! [`RunnableKernel::clone_kernel`], `$kernel->shutdown()` is
//! [`RunnableKernel::shutdown_kernel`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/runtime Runner/FrankenPhpWorkerRunner.php

use std::cell::RefCell;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, Key, Value};
use symfony_http_foundation::php::{Globals, with_globals};
use symfony_http_foundation::request::Request;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::http_kernel::HttpKernelInterface;

use crate::http_kernel_runner::{RunnableKernel, ServedRequest};
use crate::runtime_interface::{RunnerInterface, Throwable, filter_bool};

/// A request handler, as `frankenphp_handle_request()` receives it.
pub type Handler<'h> = dyn FnMut() -> Result<(), Throwable> + 'h;

/// What `frankenphp_handle_request()` does on a thread.
pub type HandleRequestHook = Box<dyn FnMut(&mut Handler<'_>) -> Result<bool, Throwable>>;

thread_local! {
    static HANDLE_REQUEST: RefCell<Option<HandleRequestHook>> = const { RefCell::new(None) };
}

/// Sets what [`frankenphp_handle_request`] does on this thread.
pub fn set_handle_request_hook(hook: Option<HandleRequestHook>) {
    HANDLE_REQUEST.with(|h| *h.borrow_mut() = hook);
}

/// `frankenphp_handle_request($handler)`: whether the worker should wait
/// for another request.
pub fn frankenphp_handle_request(handler: &mut Handler<'_>) -> Result<bool, Throwable> {
    let hook = HANDLE_REQUEST.with(|h| h.borrow_mut().take());
    let Some(mut hook) = hook else {
        handler()?;
        return Ok(false);
    };
    let answer = hook(handler);
    HANDLE_REQUEST.with(|h| {
        let mut slot = h.borrow_mut();
        if slot.is_none() {
            *slot = Some(hook);
        }
    });
    answer
}

/// What the worker runs: `HttpKernelInterface|Response`.
pub enum WorkerApplication {
    Kernel(Arc<dyn RunnableKernel>),
    Response(ResponseHandle),
}

/// `FrankenPhpWorkerRunner`.
pub struct FrankenPhpWorkerRunner {
    application: WorkerApplication,
    loop_max: i64,
}

impl FrankenPhpWorkerRunner {
    /// `new FrankenPhpWorkerRunner($application, $loopMax)`.
    pub const fn new(application: WorkerApplication, loop_max: i64) -> Self {
        Self {
            application,
            loop_max,
        }
    }
}

/// `$response->send()`.
fn send(response: &ResponseHandle) -> Result<(), Throwable> {
    response.with_mut(|r| r.send(true).map(|_| ()))
}

impl RunnerInterface for FrankenPhpWorkerRunner {
    fn run(&mut self) -> Result<i64, Throwable> {
        let mut server = with_globals(|g: &mut Globals| g.server.clone());
        let keys: Vec<Key> = server.keys().cloned().collect();
        for key in keys {
            if let Key::Str(name) = &key
                && name.as_bytes().starts_with(b"HTTP_")
            {
                server.remove(&key);
            }
        }
        let reset_kernel = matches!(self.application, WorkerApplication::Kernel(_))
            && filter_bool(server.get(&Key::from("FRANKENPHP_RESET_KERNEL")));
        server.insert(
            "APP_RUNTIME_MODE",
            Value::from(if reset_kernel {
                "web=1&worker=2"
            } else {
                "web=1&worker=1"
            }),
        );

        let mut loops = 0;
        loop {
            let mut termination_exception: Option<Throwable> = None;
            let application = &self.application;
            let mut handler = || -> Result<(), Throwable> {
                with_globals(|g| {
                    for (key, value) in server.iter() {
                        if g.server.get(key).is_none() {
                            g.server.insert(key.clone(), value.clone());
                        }
                    }
                });
                match application {
                    WorkerApplication::Kernel(kernel) => {
                        let request = Handle::new(
                            Request::create_from_globals().map_err(|e| Arc::new(e) as Throwable)?,
                        );
                        let _served = ServedRequest(&request);
                        let response = kernel.handle(
                            &request,
                            <dyn HttpKernelInterface>::MAIN_REQUEST,
                            true,
                        )?;
                        let sent = send(&response);
                        if let Some(terminable) = kernel.as_terminable() {
                            // FrankenPHP reports exceptions escaping the callback instead of propagating them
                            termination_exception = terminable.terminate(&request, &response).err();
                        }
                        sent
                    }
                    WorkerApplication::Response(response) => send(response),
                }
            };
            let ret = frankenphp_handle_request(&mut handler)?;

            if let Some(e) = termination_exception {
                return Err(e);
            }
            if reset_kernel && let WorkerApplication::Kernel(kernel) = &self.application {
                kernel.shutdown_kernel()?;
                if let Some(clone) = kernel.clone_kernel() {
                    self.application = WorkerApplication::Kernel(clone);
                }
            }

            if !ret {
                break;
            }
            if self.loop_max > 0 {
                loops += 1;
                if loops >= self.loop_max {
                    break;
                }
            }
        }

        Ok(0)
    }
}
