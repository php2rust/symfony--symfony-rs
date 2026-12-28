//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\ConsoleProfilerTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `ConsoleProfiler` test case (`functional_app`), in debug. Each run's
//! exit code, error and profile (the input part of its URL, method,
//! status code, collectors, the command's `name` argument, the exception
//! collector) are also compared with PHP's
//! (`data/functional/ConsoleProfiler.json`). The profile's client IP is the
//! application's name and version: its version is `MAJOR.MINOR` here (no
//! Composer, see the console `Application`), PHP's is the installed
//! package's.
//!
//! `StopCommandListener::$listener` is per thread here.
//!
//! The `See profile` tests are not upstream's.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ConsoleProfilerTest.php Tests/Functional/app/ConsoleProfiler/StopCommandListener.php

use std::cell::RefCell;
use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, php_array};
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::routing::RouterObject;
use php2rs_rustfony_framework_bundle::test::{TestContainer, TestKernel};
use symfony_console::command::command::{Code, Command, SUCCESS};
use symfony_console::event::console_command_event::{self, ConsoleCommandEvent};
use symfony_console::exception::ConsoleError;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::REQUIRED;
use symfony_console::output::null_output::NullOutput;
use symfony_console::output::output::{OutputInterface, VERBOSITY_NORMAL, VERBOSITY_VERBOSE};
use symfony_console::output::test_output::TestOutput;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_event_dispatcher::{
    Callable, Closure, EventDispatcherInterface, EventObject, Throwable, UndefinedMethod,
};
use symfony_http_kernel::console::CommandDataCollector;
use symfony_http_kernel::data_collector::ExceptionDataCollector;
use symfony_http_kernel::profiler::Profiler;
use symfony_http_kernel::profiler::profile::ProfileRef;
use symfony_http_kernel::profiler::profiler_storage_interface::Find;
use symfony_http_kernel::profiler::services::ProfilerObject;
use symfony_routing::request_context::RequestContext;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;
use symfony_routing::url_generator::UrlGenerator;
use symfony_var_dumper::Data;

use super::functional_app::{Case, data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ConsoleProfilerTest";

thread_local! {
    /// `StopCommandListener::$listener`, per thread: each test has one.
    static LISTENER: RefCell<Option<Closure>> = const { RefCell::new(None) };
}

/// `StopCommandListener`: the listener of `console.command` that a test
/// replaces.
struct StopCommandListener;

impl Callable for StopCommandListener {
    fn class(&self) -> &'static str {
        STOP_COMMAND_LISTENER
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        event_name: &str,
        dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        if method != "__invoke" {
            return Err(UndefinedMethod::error(self.class(), method));
        }
        match LISTENER.with_borrow(Clone::clone) {
            Some(listener) => listener.call(event, event_name, dispatcher),
            None => Ok(()),
        }
    }
}

const STOP_COMMAND_LISTENER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\app\\ConsoleProfiler\\StopCommandListener";

/// Declares the container constructor of `StopCommandListener`.
pub fn register_services(registry: &mut ClassRegistry) {
    registry.add_implementation(
        ClassMetadata::class(STOP_COMMAND_LISTENER).with_constructor(|_| {
            Ok(CallableObject::new(Arc::new(StopCommandListener)).into_value())
        }),
    );
}

/// The listener a test gives to `StopCommandListener`.
#[derive(Clone, Copy)]
enum Stop {
    None,
    Disable,
    Throw,
}

/// `static::getContainer()->get($id)`.
fn service(case: &Case, id: &str) -> Value {
    let container = case.get_container().expect("getContainer");
    TestContainer::from_value(&container)
        .expect("the test container")
        .get(id, InvalidBehavior::Exception)
        .expect(id)
        .expect(id)
}

fn profiler(case: &Case) -> Arc<std::sync::Mutex<Profiler>> {
    ProfilerObject::of(&service(case, "public_profiler")).expect("a Profiler")
}

/// `setUp()`.
fn set_up(case: &Case) {
    case.boot_kernel(&php_array!["test_case" => "ConsoleProfiler", "debug" => true])
        .expect("bootKernel");
    profiler(case)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .purge();
}

/// `createApplication()`.
fn create_application(case: &Case) -> Application {
    application_of(&case.kernel().expect("the kernel")).expect("new Application")
}

/// The application of `kernel` with the command `app:profiled`.
fn application_of(kernel: &TestKernel) -> Result<Application, ConsoleError> {
    let mut command = Command::new(Some("app:profiled"), None)?;
    command.add_argument(
        "name",
        Some(REQUIRED),
        "",
        Value::Null,
        SuggestedValues::None,
    )?;
    command.set_code(Code::closure(
        |_: &mut Input, _: &mut dyn OutputInterface| Ok(SUCCESS),
    ));

    let mut application = Application::new(kernel.clone())?;
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);
    application.add_command(command)?;
    Ok(application)
}

/// `stopCommandWith($listener)`.
fn stop_command_with(case: &Case, stop: Stop) {
    let closure = match stop {
        Stop::None => return,
        Stop::Disable => Closure::new(|event, _, _| {
            if let Some(event) = event.downcast_mut::<ConsoleCommandEvent>() {
                event.disable_command();
            }
            Ok(())
        }),
        Stop::Throw => Closure::new(|_, _, _| {
            Err(Box::new(ConsoleError::Thrown(Thrown::new(
                "RuntimeException",
                "Access denied.",
                0,
            ))))
        }),
    };
    // the service exists, and `console.command` calls it
    service(case, "stop_command_listener");
    LISTENER.set(Some(closure));
}

/// `$application->run(new ArrayInput([...]), new NullOutput())`.
fn run(application: &mut Application) -> Result<i64, ConsoleError> {
    let mut input = Input::array(profiled(), None).expect("ArrayInput");
    application.run(&mut input, &mut NullOutput::new())
}

/// `$application->run(new ArrayInput($input), new NullOutput())` in a new
/// application of `kernel`: upstream runs the same application again, whose
/// event dispatcher and profiler are the kernel's.
fn run_nested(kernel: &TestKernel, input: PhpArray) -> Result<i64, ConsoleError> {
    let mut application = application_of(kernel)?;
    application.add_command(failing_command())?;
    let mut input = Input::array(input, None)?;
    application.run(&mut input, &mut NullOutput::new())
}

/// `app:failing`: throws a `RuntimeException`.
fn failing_command() -> Command {
    let mut command = Command::new(Some("app:failing"), None).expect("command");
    command.set_code(Code::closure(
        |_: &mut Input, _: &mut dyn OutputInterface| {
            Err(ConsoleError::Thrown(Thrown::new(
                "RuntimeException",
                "Sub-command failed.",
                0,
            )))
        },
    ));
    command
}

/// Runs `app:parent`, whose code runs the command of `nested` (its error
/// is the code's when `caught` is not set).
fn run_parent(case: &Case, input: PhpArray, nested: PhpArray, caught: Option<&'static str>) {
    let kernel = case.kernel().expect("the kernel");
    let mut parent = Command::new(Some("app:parent"), None).expect("command");
    parent.set_code(Code::closure(
        move |_: &mut Input, _: &mut dyn OutputInterface| {
            let result = run_nested(&kernel, nested.clone());
            match (caught, result) {
                (Some(message), Err(error)) => {
                    assert!(error.message().contains(message), "{}", error.message());
                    Ok(SUCCESS)
                }
                (_, result) => result,
            }
        },
    ));
    let mut application = create_application(case);
    application.add_command(parent).expect("addCommand");
    let mut input = Input::array(input, None).expect("ArrayInput");
    let exit_code = application
        .run(&mut input, &mut NullOutput::new())
        .expect("run");

    assert_eq!(SUCCESS, exit_code);
}

/// The input of the profiled command.
fn profiled() -> PhpArray {
    php_array!["command" => "app:profiled", "name" => "Fabien", "--profile" => true]
}

/// `loadProfile()`.
fn load_profile(case: &Case) -> ProfileRef {
    let profiler = profiler(case);
    let profiler = profiler.lock().unwrap_or_else(PoisonError::into_inner);
    let tokens = profiler
        .find(
            &Find {
                limit: Some(2),
                ..Find::default()
            },
            None,
            None,
        )
        .expect("find");

    assert_eq!(1, tokens.len());

    let token = tokens[0]
        .get(&Key::from("token"))
        .and_then(Value::to_php_string)
        .expect("a token")
        .to_string_lossy()
        .into_owned();
    profiler
        .load_profile(&token)
        .expect("loadProfile")
        .expect("a profile")
}

/// `$profile->getCollector('command')->getArguments()['name']->getValue()`.
fn name_argument(profile: &ProfileRef) -> Value {
    let collector = profile.get_collector("command").expect("command");
    let collector = collector.lock().unwrap_or_else(PoisonError::into_inner);
    let command = collector
        .as_any()
        .downcast_ref::<CommandDataCollector>()
        .expect("a CommandDataCollector");
    let name = command
        .get_arguments()
        .get(&Key::from("name"))
        .cloned()
        .expect("name");
    Data::from_value(&name)
        .unwrap_or_else(|| panic!("Data: {name:?}"))
        .get_value(false)
}

fn has_exception(profile: &ProfileRef) -> bool {
    let collector = profile.get_collector("exception").expect("exception");
    let collector = collector.lock().unwrap_or_else(PoisonError::into_inner);
    collector
        .as_any()
        .downcast_ref::<ExceptionDataCollector>()
        .expect("an ExceptionDataCollector")
        .has_exception()
}

fn text(value: Option<php2rs_compatibility_tools::value::PhpString>) -> String {
    value.map_or_default(|s| s.to_string_lossy().into_owned())
}

/// The script of PHP's runs.
const RECORDER: &str = "oracle/recorders/framework_bundle_functional_kernel.php ";

/// Compares the run and its profile with PHP's run `index`.
fn compare(index: usize, result: &Result<i64, ConsoleError>, profile: &ProfileRef) {
    let recorded = &data("ConsoleProfiler").expect("recorded")["kernels"]["config.yml"]["console_profile_runs"]
        [index];
    match result {
        Ok(exit_code) => assert_eq!(recorded["exit_code"].as_i64(), Some(*exit_code)),
        Err(e) => assert_eq!(recorded["error"].as_str(), Some(e.message())),
    }
    let url = text(profile.get_url());
    let input = url.split_once(' ').map_or("", |(_, input)| input);
    // PHP's run is `php <recorder> <input>`: the part after the first space
    // starts with the recorder's path. This program has no `php` in front.
    let recorded_input = recorded["url_input"]
        .as_str()
        .and_then(|input| input.strip_prefix(RECORDER))
        .expect("the input after the recorder's path");
    assert_eq!(recorded_input, input);
    assert_eq!(
        recorded["method"].as_str(),
        Some(text(profile.get_method()).as_str())
    );
    assert_eq!(recorded["status_code"].as_i64(), profile.get_status_code());
    let collectors: Vec<String> = profile
        .get_collectors()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    let expected: Vec<&str> = recorded["collectors"]
        .as_array()
        .expect("collectors")
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect();
    assert_eq!(expected, collectors);
    assert_eq!(
        recorded["has_exception"].as_bool(),
        Some(has_exception(profile))
    );
    // The application's name; the version differs (module documentation).
    let ip = text(profile.get_ip());
    let recorded_ip = recorded["ip"].as_str().expect("ip");
    assert_eq!(
        recorded_ip.split_once(' ').map(|(name, _)| name),
        ip.split_once(' ').map(|(name, _)| name)
    );
}

#[test]
fn testProfileCommandDisabledByListener() {
    with_test_case(CLASS, "testProfileCommandDisabledByListener", |case| {
        set_up(case);
        let mut application = create_application(case);
        stop_command_with(case, Stop::Disable);

        let result = run(&mut application);
        let exit_code = *result.as_ref().expect("run");

        assert_eq!(console_command_event::RETURN_CODE_DISABLED, exit_code);

        let profile = load_profile(case);

        assert!(text(profile.get_url()).contains("app:profiled"));
        assert_eq!(
            Some(console_command_event::RETURN_CODE_DISABLED),
            profile.get_status_code()
        );
        assert_eq!(Value::from("Fabien"), name_argument(&profile));
        compare(0, &result, &profile);
    });
}

#[test]
fn testProfileCommandStoppedByThrowingListener() {
    with_test_case(
        CLASS,
        "testProfileCommandStoppedByThrowingListener",
        |case| {
            set_up(case);
            let mut application = create_application(case);
            stop_command_with(case, Stop::Throw);

            let result = run(&mut application);
            match &result {
                Ok(_) => panic!("The listener should have stopped the command."),
                Err(e) => assert_eq!("Access denied.", e.message()),
            }

            let profile = load_profile(case);

            assert_eq!(Some(1), profile.get_status_code());
            assert_eq!(Value::from("Fabien"), name_argument(&profile));
            assert!(has_exception(&profile));
            compare(1, &result, &profile);
        },
    );
}

#[test]
fn testProfileCommandThatRuns() {
    with_test_case(CLASS, "testProfileCommandThatRuns", |case| {
        set_up(case);
        let mut application = create_application(case);
        stop_command_with(case, Stop::None);

        let result = run(&mut application);

        assert_eq!(SUCCESS, *result.as_ref().expect("run"));

        let profile = load_profile(case);

        assert_eq!(Some(SUCCESS), profile.get_status_code());
        assert_eq!(Value::from("Fabien"), name_argument(&profile));
        compare(2, &result, &profile);
    });
}

#[test]
fn testProfileSubCommandFromNonProfiledParentCommand() {
    with_test_case(
        CLASS,
        "testProfileSubCommandFromNonProfiledParentCommand",
        |case| {
            set_up(case);

            run_parent(
                case,
                php_array!["command" => "app:parent"],
                profiled(),
                None,
            );

            let profile = load_profile(case);

            assert!(text(profile.get_url()).contains("app:profiled"));
            assert_eq!(Some(SUCCESS), profile.get_status_code());
            assert_eq!(Value::from("Fabien"), name_argument(&profile));
        },
    );
}

/// The parent command is profiled and catches the error of `command`.
fn parent_profile_when_nested_command_fails(test: &str, command: &str, message: &'static str) {
    with_test_case(CLASS, test, |case| {
        set_up(case);

        run_parent(
            case,
            php_array!["command" => "app:parent", "--profile" => true],
            php_array!["command" => command],
            Some(message),
        );

        let profile = load_profile(case);

        assert!(text(profile.get_url()).contains("app:parent"));
        assert_eq!(Some(SUCCESS), profile.get_status_code());
        assert!(!has_exception(&profile));
    });
}

#[test]
fn testProfileParentCommandWhenNestedUnknownCommandFails() {
    parent_profile_when_nested_command_fails(
        "testProfileParentCommandWhenNestedUnknownCommandFails",
        "app:missing",
        "Command \"app:missing\" is not defined.",
    );
}

#[test]
fn testProfileParentCommandWhenNonProfiledSubCommandFails() {
    parent_profile_when_nested_command_fails(
        "testProfileParentCommandWhenNonProfiledSubCommandFails",
        "app:failing",
        "Sub-command failed.",
    );
}

#[test]
fn testProfileNestedProfiledSubCommand() {
    with_test_case(CLASS, "testProfileNestedProfiledSubCommand", |case| {
        set_up(case);

        run_parent(
            case,
            php_array!["command" => "app:parent", "--profile" => true],
            profiled(),
            None,
        );

        let profiler = profiler(case);
        let profiler = profiler.lock().unwrap_or_else(PoisonError::into_inner);
        let find = Find {
            limit: Some(5),
            ..Find::default()
        };
        let tokens = profiler.find(&find, None, None).expect("find");

        assert_eq!(2, tokens.len());

        let (children, parents): (Vec<ProfileRef>, Vec<ProfileRef>) = tokens
            .iter()
            .map(|token| {
                let token = token
                    .get(&Key::from("token"))
                    .and_then(Value::to_php_string)
                    .expect("a token");
                profiler
                    .load_profile(&token.to_string_lossy())
                    .expect("loadProfile")
                    .expect("a profile")
            })
            .partition(|profile| profile.get_parent_token().is_some());
        let parent = parents.first().expect("the parent's profile");
        let child = children.first().expect("the child's profile");
        assert_eq!(Some(parent.get_token()), child.get_parent_token());
        assert!(text(parent.get_url()).contains("app:parent"));
        assert!(text(child.get_url()).contains("app:profiled"));
    });
}

/// The `router` service generates `_profiler`, as with the routes of
/// `WebProfilerBundle`.
fn add_profiler_route(case: &Case) {
    let mut collection = RouteCollection::new();
    collection.add(
        "_profiler",
        Route::new("/_profiler/{token}").expect("a route"),
        0,
    );
    let generator = UrlGenerator::new(collection, RequestContext::default(), None, None);
    let router = RouterObject::of(&service(case, "router")).expect("a Router");
    router.lock().base_mut().set_generator(Box::new(generator));
}

/// The profiled command's output and error output.
fn output_of_profiled_run(case: &Case, verbosity: i64) -> (String, String) {
    let mut application = create_application(case);
    let mut input = Input::array(profiled(), None).expect("ArrayInput");
    let mut output = TestOutput::new(false, verbosity, None);
    let exit_code = application.run(&mut input, &mut output).expect("run");
    assert_eq!(SUCCESS, exit_code);
    (
        output.get_output_contents(),
        output.get_error_output_contents(),
    )
}

#[test]
fn a_verbose_profiled_run_writes_the_link_to_the_profile() {
    with_test_case(
        CLASS,
        "a_verbose_profiled_run_writes_the_link_to_the_profile",
        |case| {
            set_up(case);
            add_profiler_route(case);

            let (output, error_output) = output_of_profiled_run(case, VERBOSITY_VERBOSE);

            let token = load_profile(case).get_token();
            assert!(!output.contains("See profile"), "{output}");
            assert!(
                error_output.ends_with(&format!("See profile {token}\n")),
                "{error_output}"
            );
        },
    );
}

#[test]
fn a_normal_profiled_run_writes_no_link() {
    with_test_case(CLASS, "a_normal_profiled_run_writes_no_link", |case| {
        set_up(case);
        add_profiler_route(case);

        assert_eq!(
            (String::new(), String::new()),
            output_of_profiled_run(case, VERBOSITY_NORMAL)
        );
    });
}
