//! The mocks of the cache pool command tests: PHPUnit's kernel mock
//! ([`MockKernel`], whose `getBundles()` calls are counted: `expects(
//! $this->once())`) and pool mocks ([`MockPool`], an object of the given
//! interfaces whose methods return what the test configures and are
//! counted with their arguments).
//!
//! Upstream: none

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php_value::value::Thrown;
use php_value::{Handle, PhpArray, PhpObject, Value};
use symfony_dependency_injection::container::Container;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::kernel::{BundleInterface, KernelInterface as BaseKernel};
use symfony_dependency_injection::{Error, Result as DiResult};
use symfony_framework_bundle::console::Application;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::KernelInterface;

/// `$this->createMock(KernelInterface::class)` whose `getContainer()`
/// returns the container and `getBundles()` `[]`.
pub struct MockKernel {
    container: Arc<dyn ContainerInterface>,
    get_bundles: AtomicUsize,
    /// `locateResource($name)` returns the path.
    resource: Option<(String, String)>,
    locate_resource: Mutex<Vec<String>>,
}

impl MockKernel {
    /// The kernel over `new Container()`.
    pub fn new() -> Arc<Self> {
        Self::with_container(Container::new(None))
    }

    pub fn with_container(container: Arc<dyn ContainerInterface>) -> Arc<Self> {
        Arc::new(Self {
            container,
            get_bundles: AtomicUsize::new(0),
            resource: None,
            locate_resource: Mutex::new(Vec::new()),
        })
    }

    /// The kernel whose `locateResource($name)` returns `path`.
    pub fn with_resource(name: &str, path: &str) -> Arc<Self> {
        Arc::new(Self {
            container: Container::new(None),
            get_bundles: AtomicUsize::new(0),
            resource: Some((name.to_owned(), path.to_owned())),
            locate_resource: Mutex::new(Vec::new()),
        })
    }

    /// The names `locateResource()` was called with.
    pub fn locate_resource_calls(&self) -> Vec<String> {
        self.locate_resource.lock().unwrap().clone()
    }

    /// How many times `getBundles()` was called.
    pub fn get_bundles_calls(&self) -> usize {
        self.get_bundles.load(Ordering::SeqCst)
    }

    /// `new Application($kernel)`.
    pub fn application(self: &Arc<Self>) -> Application {
        Application::new(Arc::clone(self) as Arc<dyn KernelInterface>).unwrap()
    }
}

impl HttpKernelInterface for MockKernel {
    fn handle(
        &self,
        _: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, symfony_http_kernel::exception::Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

impl BaseKernel for MockKernel {
    fn boot(&self) -> DiResult<()> {
        Ok(())
    }

    fn shutdown(&self) -> DiResult<()> {
        Ok(())
    }

    fn get_bundles(&self) -> Vec<(String, Arc<dyn BundleInterface>)> {
        self.get_bundles.fetch_add(1, Ordering::SeqCst);
        Vec::new()
    }

    fn get_bundle(&self, name: &str) -> DiResult<Arc<dyn BundleInterface>> {
        Err(Error::invalid_argument(format!("no bundle {name}")))
    }

    fn locate_resource(&self, name: &str) -> DiResult<String> {
        self.locate_resource.lock().unwrap().push(name.to_owned());
        match &self.resource {
            Some((resource, path)) if resource == name => Ok(path.clone()),
            _ => Err(Error::invalid_argument(format!("no resource {name}"))),
        }
    }

    fn get_environment(&self) -> String {
        String::new()
    }

    fn is_debug(&self) -> bool {
        false
    }

    fn get_container(&self) -> DiResult<Arc<dyn ContainerInterface>> {
        Ok(Arc::clone(&self.container))
    }

    fn get_start_time(&self) -> f64 {
        0.0
    }

    fn get_project_dir(&self) -> String {
        String::new()
    }

    fn get_cache_dir(&self) -> String {
        String::new()
    }

    fn get_build_dir(&self) -> String {
        String::new()
    }

    fn get_share_dir(&self) -> Option<String> {
        None
    }

    fn get_log_dir(&self) -> Option<String> {
        None
    }
}

impl KernelInterface for MockKernel {
    fn register_bundles(&self) -> DiResult<Vec<Arc<dyn BundleInterface>>> {
        Ok(Vec::new())
    }

    fn get_charset(&self) -> String {
        "UTF-8".to_owned()
    }
}

/// `$this->createMock($interface)` of a pool: each method returns the
/// value the test gives (`null` otherwise), and its calls are recorded.
#[derive(Debug)]
pub struct MockPool {
    interface: &'static str,
    returns: Vec<(&'static str, Value)>,
    calls: Mutex<Vec<(String, Vec<Value>)>>,
}

impl MockPool {
    pub fn new(interface: &'static str, returns: Vec<(&'static str, Value)>) -> Arc<Self> {
        Arc::new(Self {
            interface,
            returns,
            calls: Mutex::new(Vec::new()),
        })
    }

    /// The arguments of each call of `method`.
    pub fn calls(&self, method: &str) -> Vec<Vec<Value>> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(m, _)| m == method)
            .map(|(_, arguments)| arguments.clone())
            .collect()
    }

    pub fn value(self: &Arc<Self>) -> Value {
        Value::Object(Arc::clone(self) as Arc<dyn PhpObject>)
    }
}

impl PhpObject for MockPool {
    fn class(&self) -> &'static str {
        "MockObject"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(self.interface)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.calls
            .lock()
            .unwrap()
            .push((name.to_owned(), arguments.to_vec()));
        Some(Ok(self
            .returns
            .iter()
            .find(|(m, _)| m.eq_ignore_ascii_case(name))
            .map_or(Value::Null, |(_, v)| v.clone())))
    }
}
