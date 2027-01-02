//! The kernel of an application (`AbstractKernel` with its subclass) is a
//! kernel that the runners can run.
//!
//! Upstream: none

#![expect(
    clippy::unwrap_used,
    reason = "the helpers of the tests stop a test as a test does"
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_rustfony_runtime::http_kernel_runner::RunnableKernel;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{AbstractKernel, BundleInterface};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dotenv::Globals;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelMethods as _, KernelSubclass};

/// Counts its shutdowns.
#[derive(Default)]
struct Application {
    shutdowns: AtomicUsize,
}

impl KernelSubclass for Application {
    fn class(&self) -> &'static str {
        "App\\Kernel"
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(Vec::new())
    }

    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        _container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        Ok(())
    }

    fn shutdown(&self, kernel: &AppKernel<Self>) -> Result<()> {
        self.shutdowns.fetch_add(1, Ordering::SeqCst);
        kernel.parent_kernel_shutdown()
    }
}

fn kernel() -> Arc<AppKernel<Application>> {
    let application = Kernel::wrap(Application::default());
    let globals = Arc::new(Mutex::new(Globals::default()));
    AbstractKernel::with_globals("test", false, application, globals).unwrap()
}

#[test]
fn the_kernel_of_an_application_is_terminable() {
    let kernel: Arc<dyn RunnableKernel> = kernel();
    assert!(kernel.as_terminable().is_some());
}

#[test]
fn a_worker_shuts_the_kernel_of_an_application_down() {
    let application = kernel();
    let kernel: Arc<dyn RunnableKernel> = application.clone();
    kernel.shutdown_kernel().unwrap();
    let shutdowns = &application.subclass().subclass().shutdowns;
    assert_eq!(shutdowns.load(Ordering::SeqCst), 1);
}
