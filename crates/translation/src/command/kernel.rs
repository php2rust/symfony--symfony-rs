//! The kernel of `translation:extract` and `debug:translation`
//! (`\Closure|KernelInterface $kernel`): a Rust kernel, a closure that
//! gives one, or the `kernel` service of a container.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::exception::{ConsoleError, Result};
use symfony_dependency_injection::Error;
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::to_thrown;
use symfony_dependency_injection::kernel::{BundleInterface, BundleObject, KernelInterface};
use symfony_dependency_injection::service_object::call_method;

type GetKernel = dyn Fn() -> Arc<dyn KernelInterface> + Send + Sync;

/// `$kernel`.
#[derive(Clone)]
pub enum CommandKernel {
    /// A `KernelInterface`.
    Kernel(Arc<dyn KernelInterface>),
    /// A closure that gives a `KernelInterface`.
    Closure(Arc<GetKernel>),
    /// The object of a container's `kernel` service, or a closure of the
    /// container that gives it.
    Object(Value),
}

impl From<Arc<dyn KernelInterface>> for CommandKernel {
    fn from(kernel: Arc<dyn KernelInterface>) -> Self {
        Self::Kernel(kernel)
    }
}

fn thrown(error: Error) -> ConsoleError {
    ConsoleError::Thrown(to_thrown(error))
}

fn bundle_of(value: &Value) -> Result<Arc<dyn BundleInterface>> {
    BundleObject::of(value).ok_or_else(|| {
        thrown(Error::logic(format!(
            "A bundle of the kernel is no bundle object, {} given.",
            value.debug_type()
        )))
    })
}

/// `$kernel->$method(...$arguments)`; `$kernel` can be a closure.
fn call(kernel: &Value, method: &str, arguments: &[Value]) -> Result<Value> {
    let kernel = match Closure::from_value(kernel) {
        Some(closure) => closure.invoke(&[]).map_err(thrown)?,
        None => kernel.clone(),
    };
    call_method(&kernel, method, arguments).map_err(thrown)
}

impl CommandKernel {
    /// `getBundle($name)`.
    pub(super) fn get_bundle(&self, name: &str) -> Result<Arc<dyn BundleInterface>> {
        match self {
            Self::Kernel(kernel) => kernel.get_bundle(name).map_err(thrown),
            Self::Closure(kernel) => kernel().get_bundle(name).map_err(thrown),
            Self::Object(kernel) => bundle_of(&call(kernel, "getBundle", &[Value::from(name)])?),
        }
    }

    /// The bundles of `getBundles()`.
    pub(super) fn get_bundles(&self) -> Result<Vec<Arc<dyn BundleInterface>>> {
        let bundles = match self {
            Self::Kernel(kernel) => kernel.get_bundles(),
            Self::Closure(kernel) => kernel().get_bundles(),
            Self::Object(kernel) => {
                return call(kernel, "getBundles", &[])?
                    .as_array()
                    .into_iter()
                    .flat_map(PhpArray::values)
                    .map(bundle_of)
                    .collect();
            }
        };
        Ok(bundles.into_iter().map(|(_, bundle)| bundle).collect())
    }

    /// `getProjectDir()`.
    pub(super) fn get_project_dir(&self) -> Result<String> {
        Ok(match self {
            Self::Kernel(kernel) => kernel.get_project_dir(),
            Self::Closure(kernel) => kernel().get_project_dir(),
            Self::Object(kernel) => super::text(&call(kernel, "getProjectDir", &[])?),
        })
    }
}
