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
//! Upstream: symfony/framework-bundle Tests/Functional/ConsoleProfilerTest.php

use std::sync::{Arc, PoisonError};

use php_value::{Key, Value, php_array};
use symfony_console::command::command::{Code, Command, SUCCESS};
use symfony_console::event::console_command_event::{self, ConsoleCommandEvent};
use symfony_console::exception::ConsoleError;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::REQUIRED;
use symfony_console::output::null_output::NullOutput;
use symfony_console::output::output::OutputInterface;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_event_dispatcher::dependency_injection::full_dispatcher_of;
use symfony_event_dispatcher::{Closure, Listener};
use symfony_framework_bundle::console::Application;
use symfony_framework_bundle::test::TestContainer;
use symfony_http_kernel::console::CommandDataCollector;
use symfony_http_kernel::data_collector::ExceptionDataCollector;
use symfony_http_kernel::profiler::Profiler;
use symfony_http_kernel::profiler::profile::ProfileRef;
use symfony_http_kernel::profiler::profiler_storage_interface::Find;
use symfony_http_kernel::profiler::services::ProfilerObject;
use symfony_var_dumper::Data;

use super::functional_app::{Case, data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ConsoleProfilerTest";

/// The listener a test adds to `console.command`.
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
    let mut command = Command::new(Some("app:profiled"), None).expect("command");
    command
        .add_argument(
            "name",
            Some(REQUIRED),
            "",
            Value::Null,
            SuggestedValues::None,
        )
        .expect("addArgument");
    command.set_code(Code::closure(
        |_: &mut Input, _: &mut dyn OutputInterface| Ok(SUCCESS),
    ));

    let kernel = case.kernel().expect("the kernel");
    let mut application = Application::new(kernel).expect("new Application");
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);
    application.add_command(command).expect("addCommand");
    application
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
            Err(Box::new(ConsoleError::Thrown(php_value::Thrown::new(
                "RuntimeException",
                "Access denied.",
                0,
            ))))
        }),
    };
    let dispatcher = full_dispatcher_of(&service(case, "event_dispatcher")).expect("a dispatcher");
    dispatcher
        .add_listener("console.command", Listener::Closure(closure), 0)
        .expect("addListener");
}

/// `$application->run(new ArrayInput([...]), new NullOutput())`.
fn run(application: &mut Application) -> Result<i64, ConsoleError> {
    let mut input = Input::array(
        php_array!["command" => "app:profiled", "name" => "Fabien", "--profile" => true],
        None,
    )
    .expect("ArrayInput");
    application.run(&mut input, &mut NullOutput::new())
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

fn text(value: Option<php_value::PhpString>) -> String {
    value.map_or_default(|s| s.to_string_lossy().into_owned())
}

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
    assert_eq!(recorded["url_input"].as_str(), Some(input));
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
