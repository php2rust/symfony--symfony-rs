//! Port of Symfony\Component\Runtime\Runner\Symfony\HttpKernelRunner.php:
//! handles the request, sends the response without flushing, ends the
//! request (`fastcgi_finish_request()` where PHP-FPM gives it, unless in
//! debug mode; otherwise the output buffers are closed and flushed), then
//! terminates a terminable kernel.
//!
//! `\function_exists('fastcgi_finish_request')` and
//! `litespeed_finish_request` are this thread's `php::Output`
//! `finish_request`; calling them records the call and runs the hook the
//! HTTP adapter set ([`crate::server`]), which sends the response while
//! `terminate()` runs, as PHP-FPM does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/runtime Runner/Symfony/HttpKernelRunner.php

use std::sync::Arc;

use symfony_http_foundation::php::{FinishRequest, OutputCall, with_output};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernel, HttpKernelInterface, TerminableInterface};
use symfony_http_kernel::kernel::{AppKernel, KernelSubclass};

/// A kernel as the runner holds it: `HttpKernelInterface`, and
/// `instanceof TerminableInterface`.
pub trait RunnableKernel: HttpKernelInterface {
    /// The kernel as a `TerminableInterface`, when it is one.
    fn as_terminable(&self) -> Option<&dyn TerminableInterface> {
        None
    }

    /// `$kernel->shutdown()` when the kernel is a `KernelInterface`, for a
    /// worker that resets the kernel between requests.
    ///
    /// # Errors
    ///
    /// What a bundle throws at its shutdown.
    fn shutdown_kernel(&self) -> Result<(), Throwable> {
        Ok(())
    }

    /// `clone $kernel`, for a worker that resets the kernel between
    /// requests; `None` keeps the same kernel.
    fn clone_kernel(&self) -> Option<Arc<dyn RunnableKernel>> {
        None
    }
}

impl RunnableKernel for HttpKernel {
    fn as_terminable(&self) -> Option<&dyn TerminableInterface> {
        Some(self)
    }
}

/// The kernel of an application. `clone_kernel()` keeps the same kernel,
/// which boots again after its shutdown.
impl<K: KernelSubclass> RunnableKernel for AppKernel<K> {
    fn as_terminable(&self) -> Option<&dyn TerminableInterface> {
        Some(self)
    }

    fn shutdown_kernel(&self) -> Result<(), Throwable> {
        symfony_dependency_injection::kernel::KernelInterface::shutdown(self)
            .map_err(|error| Arc::new(error) as Throwable)
    }
}

/// A request that the application answers now. A service can keep the
/// request it worked for, and the request its services (the authenticators
/// of a lazy firewall). PHP's cycle collector frees such a ring at the end
/// of the script; here the end of the request frees its attributes.
pub(crate) struct ServedRequest<'a>(pub(crate) &'a RequestHandle);

impl Drop for ServedRequest<'_> {
    fn drop(&mut self) {
        let attributes = self
            .0
            .with_mut(|request| std::mem::take(request.attributes_mut()));
        // A value can use the request while it is freed.
        drop(attributes);
    }
}

/// `HttpKernelRunner`.
pub struct HttpKernelRunner {
    kernel: Arc<dyn RunnableKernel>,
    request: RequestHandle,
    debug: bool,
}

impl HttpKernelRunner {
    /// `new HttpKernelRunner($kernel, $request, $debug)`.
    pub fn new(kernel: Arc<dyn RunnableKernel>, request: RequestHandle, debug: bool) -> Self {
        Self {
            kernel,
            request,
            debug,
        }
    }

    /// `run()`: 0 once the response was sent and the kernel terminated.
    pub fn run(&self) -> Result<i64, Throwable> {
        let _served = ServedRequest(&self.request);
        let response =
            self.kernel
                .handle(&self.request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)?;

        response.with_mut(|r| r.send(false).map(|_| ()))?;

        let finish = with_output(|o| o.finish_request);
        if finish == FinishRequest::FastCgi && !self.debug {
            crate::finish_request(OutputCall::FastcgiFinishRequest);
        } else if finish == FinishRequest::LiteSpeed && !self.debug {
            crate::finish_request(OutputCall::LitespeedFinishRequest);
        } else {
            Response::close_output_buffers(0, true);
            symfony_http_foundation::php::flush();
        }

        if let Some(kernel) = self.kernel.as_terminable() {
            kernel.terminate(&self.request, &response)?;
        }

        Ok(0)
    }
}

impl crate::runtime_interface::RunnerInterface for HttpKernelRunner {
    fn run(&mut self) -> Result<i64, Throwable> {
        Self::run(self)
    }
}
