//! Port of Symfony\Bundle\FrameworkBundle\Tests\Console\ApplicationTest.php.
//!
//! PHPUnit's kernel mock is [`MockKernel`] (its `boot()` calls are
//! counted: `expects($this->once())`), its dispatcher mock a
//! [`CountingDispatcher`] (`expects($this->atLeastOnce())`). The bundle
//! mock of `createBundleMock()` is a [`Bundle`] over [`MockBundle`],
//! whose `registerCommands()` override adds the commands and counts its
//! calls (`expects($this->once())`).
//!
//! Upstream: symfony/framework-bundle Tests/Console/ApplicationTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::event_listener::SuggestMissingPackageSubscriber;
use rstest::rstest;
use symfony_console::application::{Application as BaseApplication, SharedCommand};
use symfony_console::command::command::Command;
use symfony_console::event::console_error_event::ConsoleErrorEvent;
use symfony_console::event::console_event::ConsoleEvent;
use symfony_console::event::event_output::EventOutput;
use symfony_console::exception::{ConsoleError, Result as ConsoleResult};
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
    get_bundles: AtomicUsize,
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
        self.get_bundles.fetch_add(1, Ordering::SeqCst);
        self.bundles.clone()
    }

    fn get_bundle(&self, name: &str) -> DiResult<Arc<dyn BundleInterface>> {
        self.bundles
            .iter()
            .find(|(bundle, _)| bundle == name)
            .map(|(_, bundle)| Arc::clone(bundle))
            .ok_or_else(|| Error::invalid_argument(format!("no bundle {name}")))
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

/// The deprecation of `registerCommands()` overrides, for `$bundle`.
fn register_commands_deprecation(bundle_class: &str) -> String {
    format!(
        "Since symfony/framework-bundle 8.1: Overriding the \"Symfony\\Component\\HttpKernel\\Bundle\\Bundle::registerCommands()\" method in \"{bundle_class}\" is deprecated, use the \"#[AsCommand]\" attribute or the \"console.command\" service tag instead."
    )
}

/// `get_debug_type()` of the `Bundle` mock.
const MOCK_BUNDLE: &str = "MockObject_Bundle";

/// `$this->createMock(Bundle::class)` whose `registerCommands()` adds
/// `$commands`.
struct MockBundle {
    commands: Vec<SharedCommand>,
    calls: AtomicUsize,
}

impl BundleSubclass for MockBundle {
    fn file_name(&self) -> String {
        file!().to_owned()
    }

    fn register_commands(
        bundle: &Bundle<Self>,
        application: &mut BaseApplication,
    ) -> Option<ConsoleResult<()>> {
        let mock = bundle.subject();
        mock.calls.fetch_add(1, Ordering::SeqCst);
        Some(application.add_commands(mock.commands.clone()))
    }
}

/// `createBundleMock($commands)`.
fn create_bundle_mock(commands: Vec<SharedCommand>) -> Arc<Bundle<MockBundle>> {
    Arc::new(Bundle::new(
        MOCK_BUNDLE,
        MockBundle {
            commands,
            calls: AtomicUsize::new(0),
        },
    ))
}

/// The bundle mock's `expects($this->once())->method('registerCommands')`.
fn verify_bundle(bundle: &Bundle<MockBundle>) {
    assert_eq!(1, bundle.subject().calls.load(Ordering::SeqCst));
}

/// `expectUserDeprecationMessage()`: the deprecations include the
/// message.
fn assert_deprecated(deprecations: &[symfony_deprecation_contracts::Deprecation], message: &str) {
    assert!(
        deprecations.iter().any(|d| d.message == message.as_bytes()),
        "{deprecations:?}"
    );
}

/// `new Command('example')`.
fn example_command() -> SharedCommand {
    SharedCommand::new(Command::new(Some("example"), None).unwrap())
}

fn new_application(kernel: &Arc<MockKernel>) -> Application {
    Application::new(Arc::clone(kernel) as Arc<dyn KernelInterface>).unwrap()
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
        get_bundles: AtomicUsize::new(0),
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
fn testBundleCommandsAreRegistered() {
    let bundle = create_bundle_mock(Vec::new());

    let (kernel, dispatcher) = get_kernel(vec![bundle.clone()], true);

    let mut application = new_application(&kernel);

    let ((), deprecations) = symfony_deprecation_contracts::collect(|| {
        let mut input = Input::array(php_array!["list"], None).unwrap();
        application
            .do_run(&mut input, &mut NullOutput::new())
            .unwrap();

        // Calling twice: registration should only be done once.
        let mut input = Input::array(php_array!["list"], None).unwrap();
        application
            .do_run(&mut input, &mut NullOutput::new())
            .unwrap();
    });
    assert_deprecated(&deprecations, &register_commands_deprecation(MOCK_BUNDLE));
    verify(&kernel, dispatcher.as_deref());
    verify_bundle(&bundle);
}

#[test]
fn testBundleCommandsAreRetrievable() {
    let bundle = create_bundle_mock(Vec::new());

    let (kernel, _) = get_kernel(vec![bundle.clone()], false);

    let mut application = new_application(&kernel);

    let ((), deprecations) = symfony_deprecation_contracts::collect(|| {
        application.all(None).unwrap();

        // Calling twice: registration should only be done once.
        application.all(None).unwrap();
    });
    assert_deprecated(&deprecations, &register_commands_deprecation(MOCK_BUNDLE));
    verify(&kernel, None);
    verify_bundle(&bundle);
}

#[test]
fn testBundleSingleCommandIsRetrievable() {
    let command = example_command();

    let bundle = create_bundle_mock(vec![command.clone()]);

    let (kernel, _) = get_kernel(vec![bundle.clone()], false);

    let mut application = new_application(&kernel);

    let (found, deprecations) =
        symfony_deprecation_contracts::collect(|| application.get("example").unwrap());
    assert_deprecated(&deprecations, &register_commands_deprecation(MOCK_BUNDLE));
    assert!(command.ptr_eq(&found));
    verify(&kernel, None);
    verify_bundle(&bundle);
}

#[test]
fn testBundleCommandCanBeFound() {
    let command = example_command();

    let bundle = create_bundle_mock(vec![command.clone()]);

    let (kernel, _) = get_kernel(vec![bundle.clone()], false);

    let mut application = new_application(&kernel);

    let (found, deprecations) =
        symfony_deprecation_contracts::collect(|| application.find("example").unwrap());
    assert_deprecated(&deprecations, &register_commands_deprecation(MOCK_BUNDLE));
    assert!(command.ptr_eq(&found));
    verify(&kernel, None);
    verify_bundle(&bundle);
}

#[test]
fn testBundleCommandCanBeFoundByAlias() {
    let mut command = Command::new(Some("example"), None).unwrap();
    command.set_aliases(["alias"]).unwrap();
    let command = SharedCommand::new(command);

    let bundle = create_bundle_mock(vec![command.clone()]);

    let (kernel, _) = get_kernel(vec![bundle.clone()], false);

    let mut application = new_application(&kernel);

    let (found, deprecations) =
        symfony_deprecation_contracts::collect(|| application.find("alias").unwrap());
    assert_deprecated(&deprecations, &register_commands_deprecation(MOCK_BUNDLE));
    assert!(command.ptr_eq(&found));
    verify(&kernel, None);
    verify_bundle(&bundle);
}

#[test]
fn testBundleCommandCanOverriddeAPreExistingCommandWithTheSameName() {
    let command = example_command();

    let bundle = create_bundle_mock(vec![command]);

    let (kernel, _) = get_kernel(vec![bundle.clone()], false);

    let mut application = new_application(&kernel);
    let new_command = example_command();

    let (found, deprecations) = symfony_deprecation_contracts::collect(|| {
        application.add_command(new_command.clone()).unwrap();
        application.get("example").unwrap()
    });
    assert_deprecated(&deprecations, &register_commands_deprecation(MOCK_BUNDLE));
    assert!(new_command.ptr_eq(&found));
    verify(&kernel, None);
    verify_bundle(&bundle);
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
        get_bundles: AtomicUsize::new(0),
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

/// `new class extends Bundle { registerCommands() throws }`.
struct ThrowingBundle;

impl BundleSubclass for ThrowingBundle {
    fn file_name(&self) -> String {
        file!().to_owned()
    }

    fn register_commands(
        _bundle: &Bundle<Self>,
        _application: &mut BaseApplication,
    ) -> Option<ConsoleResult<()>> {
        Some(Err(ConsoleError::thrown_at(
            "LogicException",
            "bundle boom",
            0,
            None,
            None,
        )))
    }
}

#[test]
fn testBundleCommandRegistrationFailureIsRethrown() {
    let mut classes = ClassRegistry::new();
    symfony_event_dispatcher::dependency_injection::register_classes(&mut classes);

    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(classes));
    container
        .register(
            "event_dispatcher",
            Some("Symfony\\Component\\EventDispatcher\\EventDispatcher"),
        )
        .unwrap();

    let bundle_class = "Symfony\\Component\\HttpKernel\\Bundle\\Bundle@anonymous";
    let bundle: Arc<dyn BundleInterface> = Arc::new(Bundle::new(bundle_class, ThrowingBundle));

    let kernel = Arc::new(MockKernel {
        bundles: vec![(bundle.get_name(), bundle)],
        container: Arc::new(Mutex::new(container)),
        boots: AtomicUsize::new(0),
        get_bundles: AtomicUsize::new(0),
    });

    let mut application = Application::new(kernel as Arc<dyn KernelInterface>).unwrap();
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);

    let (result, _) = symfony_deprecation_contracts::collect(|| {
        ApplicationTester::new(application.into_base())
            .run(php_array!["command" => "fine"], RunOptions::default())
    });
    let error = result.unwrap_err();
    assert_eq!("RuntimeException", error.class());
    assert!(
        error
            .message()
            .contains(&format!("\"{bundle_class}::registerCommands()\" failed")),
        "{}",
        error.message()
    );
    assert_eq!(
        Some("bundle boom"),
        error.previous().as_ref().map(ConsoleError::message)
    );
}

/// `getKernelWithCommandBundles($bundles)`.
fn get_kernel_with_command_bundles(
    bundles: Vec<(String, Arc<dyn BundleInterface>)>,
) -> Arc<MockKernel> {
    let names = PhpArray::list(bundles.iter().map(|(name, _)| Value::from(name.as_str())));
    let container = Container::new(Some(
        ParameterBag::new(&php_array![
            "console.command.ids" => PhpArray::new(),
            "console.lazy_command.ids" => PhpArray::new(),
            "console.command.bundles" => names,
        ])
        .unwrap(),
    ));

    Arc::new(MockKernel {
        bundles,
        container,
        boots: AtomicUsize::new(0),
        get_bundles: AtomicUsize::new(0),
    })
}

#[test]
fn testNoBundleIsInstantiatedWhenNoneRegistersCommands() {
    let kernel = get_kernel_with_command_bundles(Vec::new());

    let mut application = new_application(&kernel);

    assert!(
        application
            .all(None)
            .unwrap()
            .iter()
            .all(|(name, _)| name != "example")
    );
    verify(&kernel, None);
    assert_eq!(0, kernel.get_bundles.load(Ordering::SeqCst));
}

#[test]
fn testOnlyTheBundlesRegisteringCommandsAreInstantiated() {
    let command = example_command();
    let bundle = create_bundle_mock(vec![command.clone()]);

    let kernel =
        get_kernel_with_command_bundles(vec![("CommandBundle".to_owned(), bundle.clone())]);

    let mut application = new_application(&kernel);

    let (found, deprecations) =
        symfony_deprecation_contracts::collect(|| application.get("example").unwrap());
    assert_deprecated(&deprecations, &register_commands_deprecation(MOCK_BUNDLE));

    assert!(command.ptr_eq(&found));
    verify(&kernel, None);
    verify_bundle(&bundle);
    assert_eq!(0, kernel.get_bundles.load(Ordering::SeqCst));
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

// provideCommandsSuggestingAPackage()
#[rstest]
#[case::api_openapi_export("api:openapi:export", "ApiPlatformBundle", "api-platform/symfony")]
#[case::bazinga_js_translation_dump(
    "bazinga:js-translation:dump",
    "BazingaJsTranslationBundle",
    "willdurand/js-translation-bundle"
)]
#[case::debug_live_component(
    "debug:live-component",
    "LiveComponentBundle",
    "symfony/ux-live-component"
)]
#[case::debug_twig_component(
    "debug:twig-component",
    "TwigComponentBundle",
    "symfony/ux-twig-component"
)]
#[case::doctrine_fixtures_load(
    "doctrine:fixtures:load",
    "DoctrineFixturesBundle",
    "doctrine/doctrine-fixtures-bundle --dev"
)]
#[case::doctrine_migrations_migrate(
    "doctrine:migrations:migrate",
    "DoctrineMigrationsBundle",
    "doctrine/doctrine-migrations-bundle"
)]
#[case::doctrine_mongodb_schema_create(
    "doctrine:mongodb:schema:create",
    "DoctrineMongoDBBundle",
    "doctrine/mongodb-odm-bundle"
)]
#[case::doctrine_schema_update("doctrine:schema:update", "Doctrine ORM", "symfony/orm-pack")]
#[case::hautelook_fixtures_load(
    "hautelook:fixtures:load",
    "HautelookAliceBundle",
    "hautelook/alice-bundle --dev"
)]
#[case::league_oauth2_server_create_client(
    "league:oauth2-server:create-client",
    "LeagueOAuth2ServerBundle",
    "league/oauth2-server-bundle"
)]
#[case::lexik_jwt_generate_keypair(
    "lexik:jwt:generate-keypair",
    "LexikJWTAuthenticationBundle",
    "lexik/jwt-authentication-bundle"
)]
#[case::make_admin_dashboard(
    "make:admin:dashboard",
    "EasyAdminBundle",
    "easycorp/easyadmin-bundle"
)]
#[case::make_controller("make:controller", "MakerBundle", "symfony/maker-bundle --dev")]
#[case::sass_build("sass:build", "SassBundle", "symfonycasts/sass-bundle")]
#[case::server_dump("server:dump", "Debug Bundle", "symfony/debug-bundle --dev")]
#[case::tailwind_build("tailwind:build", "TailwindBundle", "symfonycasts/tailwind-bundle")]
#[case::ux_icons_import("ux:icons:import", "UXIconsBundle", "symfony/ux-icons")]
#[case::ux_install("ux:install", "UXToolkitBundle", "symfony/ux-toolkit")]
#[case::ux_native_build_configs("ux:native:build-configs", "UXNativeBundle", "symfony/ux-native")]
#[case::ux_toolkit_create_kit("ux:toolkit:create-kit", "UXToolkitBundle", "symfony/ux-toolkit")]
#[case::ux_translator_warm_cache(
    "ux:translator:warm-cache",
    "UxTranslatorBundle",
    "symfony/ux-translator"
)]
fn testSuggestingPackageForCommand(
    #[case] command: &str,
    #[case] bundle: &str,
    #[case] package: &str,
) {
    let result = create_event_for_suggesting_packages(command, &[]);

    assert!(
        result.contains(&format!(
            "provided by the \"{bundle}\" which is currently not installed. Try running \"composer require {package}\"."
        )),
        "{result}"
    );
}

#[test]
fn testNotSuggestingPackageForUnknownNamespace() {
    let result = create_event_for_suggesting_packages("unknown:command", &[]);
    assert!(!result.contains("You may be looking for a command provided by"));
}

#[test]
fn testNotSuggestingPackageWithoutDefaultAndPartialMatch() {
    let result = create_event_for_suggesting_packages("ux:unknown", &[]);
    assert!(!result.contains("You may be looking for a command provided by"));
}

#[test]
fn testNotSuggestingPackageForACommandOfACoreNamespace() {
    let result = create_event_for_suggesting_packages("debug:route", &[]);
    assert!(!result.contains("You may be looking for a command provided by"));
}

#[test]
fn testSuggestingPackagesWithExactMatchAndAlternatives() {
    // a partially installed namespace: DoctrineBundle is there, the fixtures bundle is not
    let result = create_event_for_suggesting_packages(
        "doctrine:fixtures:load",
        &["doctrine", "doctrine:database", "doctrine:schema"],
    );

    assert!(
        result.contains("provided by the \"DoctrineFixturesBundle\""),
        "{result}"
    );
}

#[test]
fn long_version_has_the_kernel_environment() {
    let (kernel, _) = get_kernel(Vec::new(), false);
    let application = Application::new(kernel as Arc<dyn KernelInterface>).unwrap();
    assert_eq!(
        "Symfony <info>8.2</info> (env: <comment></>, debug: <comment>false</>)",
        application.get_long_version()
    );
}
