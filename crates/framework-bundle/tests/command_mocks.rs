//! The mock of the lint command tests: PHPUnit's kernel mock
//! ([`MockKernel`]), whose `locateResource()` calls are recorded.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Handle;
use php2rs_rustfony_framework_bundle::console::Application;
use symfony_console::command::command::Command;
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::{CompletionSuggestions, PathSuggestion};
use symfony_dependency_injection::container::Container;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::kernel::{BundleInterface, KernelInterface as BaseKernel};
use symfony_dependency_injection::{Error, Result as DiResult};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::KernelInterface;

/// `$this->createMock(KernelInterface::class)` whose `getContainer()`
/// returns the container and `getBundles()` `[]`.
pub struct MockKernel {
    container: Arc<dyn ContainerInterface>,
    /// `locateResource($name)` returns the path.
    resource: Option<(String, String)>,
    locate_resource: Mutex<Vec<String>>,
}

impl MockKernel {
    /// The kernel whose `locateResource($name)` returns `path`.
    pub fn with_resource(name: &str, path: &str) -> Arc<Self> {
        Arc::new(Self {
            container: Container::new(None),
            resource: Some((name.to_owned(), path.to_owned())),
            locate_resource: Mutex::new(Vec::new()),
        })
    }

    /// The names `locateResource()` was called with.
    pub fn locate_resource_calls(&self) -> Vec<String> {
        self.locate_resource.lock().unwrap().clone()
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

/// `$command->complete(CompletionInput::fromTokens($tokens,
/// $currentIndex), $suggestions)`: `$suggestions->getPathSuggestion()`.
pub fn path_suggestion(
    command: &mut Command,
    tokens: &[&str],
    current_index: usize,
) -> Option<PathSuggestion> {
    let tokens = tokens.iter().map(|&token| token.to_owned()).collect();
    let mut input = CompletionInput::from_tokens(tokens, current_index);
    input.bind(command.get_definition().clone()).unwrap();
    let mut suggestions = CompletionSuggestions::default();
    command.complete(&input, &mut suggestions).unwrap();

    suggestions.get_path_suggestion()
}
