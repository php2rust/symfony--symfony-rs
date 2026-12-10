//! Port of Symfony\Bundle\FrameworkBundle\Tests\Console\ApplicationTest.php.
//!
//! PHPUnit's kernel mock is [`MockKernel`] (its `boot()` calls are
//! counted: `expects($this->once())`), its dispatcher mock a
//! [`CountingDispatcher`] (`expects($this->atLeastOnce())`). The tests
//! of a bundle's deprecated `registerCommands()` override are pending:
//! the port has no such method on bundles.
//!
//! Upstream: symfony/framework-bundle Tests/Console/ApplicationTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php_value::{Handle, PhpArray, php_array};
use symfony_console::event::console_error_event::ConsoleErrorEvent;
use symfony_console::event::console_event::ConsoleEvent;
use symfony_console::event::event_output::EventOutput;
use symfony_console::exception::ConsoleError;
use symfony_console::input::input::Input;
use symfony_console::output::null_output::NullOutput;
use symfony_console::tester::application_tester::{ApplicationTester, RunOptions};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container::Container;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::{BundleInterface, KernelInterface as BaseKernel};
use symfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_dependency_injection::{Error, ErrorKind, Result as DiResult};
use symfony_event_dispatcher::dependency_injection::EventDispatcherObject;
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface as EventDispatcherInterface, EventObject, Throwable,
};
use symfony_framework_bundle::console::Application;
use symfony_framework_bundle::event_listener::SuggestMissingPackageSubscriber;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::KernelInterface;

const THROWING_COMMAND: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Console\\ThrowingCommand";

/// `$this->createMock(EventDispatcherInterface::class)`, counting
/// `dispatch()` calls.
#[derive(Default)]
struct CountingDispatcher {
    dispatched: AtomicUsize,
}

impl EventDispatcherInterface for CountingDispatcher {
    fn dispatch(
        &self,
        _event: &mut dyn EventObject,
        _event_name: Option<&str>,
    ) -> Result<(), Throwable> {
        self.dispatched.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// `$this->createMock(KernelInterface::class)` (or a stub): the bundles
/// and the container it returns, and its `boot()` calls.
struct MockKernel {
    bundles: Vec<(String, Arc<dyn BundleInterface>)>,
    container: Arc<dyn ContainerInterface>,
    boots: AtomicUsize,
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
        self.boots.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn shutdown(&self) -> DiResult<()> {
        Ok(())
    }

    fn get_bundles(&self) -> Vec<(String, Arc<dyn BundleInterface>)> {
        self.bundles.clone()
    }

    fn get_bundle(&self, name: &str) -> DiResult<Arc<dyn BundleInterface>> {
        Err(Error::invalid_argument(format!("no bundle {name}")))
    }

    fn locate_resource(&self, name: &str) -> DiResult<String> {
        Err(Error::invalid_argument(format!("no resource {name}")))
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

/// `$this->createStub(BundleInterface::class)`.
struct StubBundle;

impl BundleInterface for StubBundle {
    fn class(&self) -> &'static str {
        "MockObject_BundleInterface"
    }

    fn boot(&self) -> DiResult<()> {
        Ok(())
    }

    fn shutdown(&self) -> DiResult<()> {
        Ok(())
    }

    fn build(&self, _container: &mut ContainerBuilder) -> DiResult<()> {
        Ok(())
    }

    fn get_container_extension(&self) -> DiResult<Option<Arc<dyn ExtensionInterface>>> {
        Ok(None)
    }

    fn get_name(&self) -> String {
        String::new()
    }

    fn get_path(&self) -> String {
        String::new()
    }

    fn set_container(&self, _container: Option<Arc<dyn ContainerInterface>>) {}
}

/// `new class extends Bundle {}`.
struct AnonymousBundle;

impl BundleSubclass for AnonymousBundle {
    fn file_name(&self) -> String {
        file!().to_owned()
    }
}

/// `getKernel($bundles, $useDispatcher)`: the kernel, and the dispatcher
/// mock when there is one.
fn get_kernel(
    bundles: Vec<Arc<dyn BundleInterface>>,
    use_dispatcher: bool,
) -> (Arc<MockKernel>, Option<Arc<CountingDispatcher>>) {
    let container = Container::new(Some(
        ParameterBag::new(&php_array![
            "console.command.ids" => PhpArray::new(),
            "console.lazy_command.ids" => PhpArray::new(),
        ])
        .unwrap(),
    ));

    let dispatcher = use_dispatcher.then(|| {
        let dispatcher = Arc::new(CountingDispatcher::default());
        let object = EventDispatcherObject::with_class(
            "MockObject_EventDispatcherInterface",
            Arc::clone(&dispatcher) as Arc<dyn EventDispatcherInterface>,
        );
        container
            .set("event_dispatcher", Some(object.into_value()))
            .unwrap();
        dispatcher
    });

    let kernel = Arc::new(MockKernel {
        bundles: bundles
            .into_iter()
            .map(|bundle| (bundle.get_name(), bundle))
            .collect(),
        container,
        boots: AtomicUsize::new(0),
    });
    (kernel, dispatcher)
}

/// The kernel's `expects($this->once())->method('boot')` and the
/// dispatcher's `expects($this->atLeastOnce())->method('dispatch')`.
fn verify(kernel: &MockKernel, dispatcher: Option<&CountingDispatcher>) {
    assert_eq!(1, kernel.boots.load(Ordering::SeqCst));
    if let Some(dispatcher) = dispatcher {
        assert!(dispatcher.dispatched.load(Ordering::SeqCst) >= 1);
    }
}

fn do_run_list(kernel: &Arc<MockKernel>) {
    let mut application = Application::new(Arc::clone(kernel) as Arc<dyn KernelInterface>).unwrap();
    let mut input = Input::array(php_array!["list"], None).unwrap();
    application
        .do_run(&mut input, &mut NullOutput::new())
        .unwrap();
}

#[test]
fn testBundleInterfaceImplementation() {
    let bundle: Arc<dyn BundleInterface> = Arc::new(StubBundle);

    let (kernel, dispatcher) = get_kernel(vec![bundle], true);

    do_run_list(&kernel);
    verify(&kernel, dispatcher.as_deref());
}

#[test]
fn testNotOverridingRegisterCommandsAvoidsDeprecation() {
    let bundle: Arc<dyn BundleInterface> = Arc::new(Bundle::new(
        "Symfony\\Component\\HttpKernel\\Bundle\\Bundle@anonymous",
        AnonymousBundle,
    ));

    let (kernel, dispatcher) = get_kernel(vec![bundle], true);

    let ((), deprecations) = symfony_deprecation_contracts::collect(|| do_run_list(&kernel));
    assert!(deprecations.is_empty(), "{deprecations:?}");
    verify(&kernel, dispatcher.as_deref());
}

#[test]
fn testEagerCommandRegistrationFailureIsRethrown() {
    let mut classes = ClassRegistry::new();
    symfony_event_dispatcher::dependency_injection::register_classes(&mut classes);
    classes.add_class(
        ClassMetadata::class(THROWING_COMMAND).with_constructor(|_| {
            Err(Error::new(
                ErrorKind::Other("Exception".to_owned()),
                "throwing",
            ))
        }),
    );

    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(classes));
    container
        .register(
            "event_dispatcher",
            Some("Symfony\\Component\\EventDispatcher\\EventDispatcher"),
        )
        .unwrap();
    container
        .register(THROWING_COMMAND, Some(THROWING_COMMAND))
        .unwrap();
    container
        .set_parameter(
            "console.command.ids",
            php_array![THROWING_COMMAND => THROWING_COMMAND],
        )
        .unwrap();

    let kernel = Arc::new(MockKernel {
        bundles: Vec::new(),
        container: Arc::new(Mutex::new(container)),
        boots: AtomicUsize::new(0),
    });

    let mut application = Application::new(kernel as Arc<dyn KernelInterface>).unwrap();
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);

    let error = ApplicationTester::new(application.into_base())
        .run(php_array!["command" => "fine"], RunOptions::default())
        .unwrap_err();
    assert_eq!("RuntimeException", error.class());
    assert!(
        error.message().contains(&format!(
            "Eagerly loading command \"{THROWING_COMMAND}\" failed"
        )),
        "{}",
        error.message()
    );
}

/// `createEventForSuggestingPackages($command, $alternatives)`: the
/// error message after the subscriber ran.
fn create_event_for_suggesting_packages(command: &str, alternatives: &[&str]) -> String {
    let error = ConsoleError::CommandNotFound(
        String::new(),
        alternatives.iter().map(ToString::to_string).collect(),
    );
    let input = Input::array(php_array![command], None).unwrap();
    let mut output = NullOutput::new();
    let mut event = ConsoleErrorEvent::new(
        ConsoleEvent::new(None, input, EventOutput::of(&mut output)),
        error,
    );
    let subscriber = SuggestMissingPackageSubscriber::new();
    subscriber.on_console_error(&mut event).unwrap();

    event.get_error().message().to_owned()
}

#[test]
fn testSuggestingPackagesWithExactMatch() {
    let result = create_event_for_suggesting_packages("doctrine:fixtures", &[]);
    assert!(result.contains("You may be looking for a command provided by"));
}

#[test]
fn testSuggestingPackagesWithPartialMatchAndNoAlternatives() {
    let result = create_event_for_suggesting_packages("server", &[]);
    assert!(result.contains("You may be looking for a command provided by"));
}

#[test]
fn testSuggestingPackagesWithPartialMatchAndAlternatives() {
    let result = create_event_for_suggesting_packages("server", &["server:run"]);
    assert!(!result.contains("You may be looking for a command provided by"));
}

#[test]
fn long_version_has_the_kernel_environment() {
    let (kernel, _) = get_kernel(Vec::new(), false);
    let application = Application::new(kernel as Arc<dyn KernelInterface>).unwrap();
    assert_eq!(
        "Symfony <info>8.1</info> (env: <comment></>, debug: <comment>false</>)",
        application.get_long_version()
    );
}
