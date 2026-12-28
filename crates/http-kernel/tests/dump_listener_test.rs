//! Port of Symfony\Component\HttpKernel\Tests\EventListener\DumpListenerTest.php.
//!
//! `ob_start()`/`ob_get_clean()`: the mock dumper's `echo` writes to a
//! buffer the test reads. The stubbed `InputInterface` is an `Input`
//! whose definition has a `--profile` option (`hasOption()` true) or not,
//! given or not (`getOption()`).
//!
//! Upstream: symfony/http-kernel Tests/EventListener/DumpListenerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, php_array};
use php2rs_rustfony_http_kernel::dump_listener::{DumpListener, SharedCloner, SharedDumper};
use rstest::rstest;
use symfony_console::console_events;
use symfony_console::event::console_command_event::ConsoleCommandEvent;
use symfony_console::event::console_event::ConsoleEvent;
use symfony_console::event::event_output::EventOutput;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_definition::{InputDefinition, Item};
use symfony_console::input::input_option::{self, InputOption, Shortcut};
use symfony_console::output::null_output::NullOutput;
use symfony_event_dispatcher::Subscription;
use symfony_var_dumper::cloner::abstract_cloner::ClonerInterface;
use symfony_var_dumper::dumper::abstract_dumper::DataDumperInterface;
use symfony_var_dumper::{Data, var_dumper};

/// `MockCloner`: `new Data([[$var.'-']])`.
struct MockCloner;

impl ClonerInterface for MockCloner {
    fn clone_var(&mut self, var: &Value) -> Data {
        let mut value = var.to_php_string().unwrap_or_default().as_bytes().to_vec();
        value.push(b'-');
        Data::new(vec![PhpArray::list([Value::String(PhpString::from(
            value,
        ))])])
    }
}

/// `MockDumper`: `echo '+'.$data->getValue()`, into `output`.
struct MockDumper {
    output: Arc<Mutex<Vec<u8>>>,
}

impl DataDumperInterface for MockDumper {
    fn dump(&mut self, data: &Data, _return_dump: bool) -> Result<Option<PhpString>, Thrown> {
        let mut output = self.output.lock().unwrap_or_else(PoisonError::into_inner);
        output.push(b'+');
        output.extend_from_slice(
            data.get_value(false)
                .to_php_string()
                .unwrap_or_default()
                .as_bytes(),
        );
        Ok(None)
    }
}

/// `MockProfilerDumper`: keeps each `$data->getValue()`.
struct MockProfilerDumper {
    data: Arc<Mutex<Vec<String>>>,
}

impl DataDumperInterface for MockProfilerDumper {
    fn dump(&mut self, data: &Data, _return_dump: bool) -> Result<Option<PhpString>, Thrown> {
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(
                data.get_value(false)
                    .to_php_string()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            );
        Ok(None)
    }
}

/// `VarDumper::setHandler('var_dump')` then back: the handler to put back
/// when the test ends.
struct PreviousHandler(Option<var_dumper::Handler>);

impl Drop for PreviousHandler {
    fn drop(&mut self) {
        var_dumper::set_handler(self.0.take());
    }
}

fn cloner() -> SharedCloner {
    Arc::new(Mutex::new(MockCloner))
}

/// `new MockDumper()` and its output.
fn mock_dumper() -> (SharedDumper, Arc<Mutex<Vec<u8>>>) {
    let output = Arc::new(Mutex::new(Vec::new()));
    (
        Arc::new(Mutex::new(MockDumper {
            output: Arc::clone(&output),
        })),
        output,
    )
}

/// `VarDumper::dump('foo'); VarDumper::dump('bar');`
fn dump_foo_bar() {
    var_dumper::dump(&Value::from("foo"), None).unwrap();
    var_dumper::dump(&Value::from("bar"), None).unwrap();
}

fn text(output: &Mutex<Vec<u8>>) -> String {
    String::from_utf8_lossy(&output.lock().unwrap_or_else(PoisonError::into_inner)).into_owned()
}

#[test]
fn testSubscribedEvents() {
    let events = DumpListener::get_subscribed_events();
    assert!(
        matches!(
            events.as_slice(),
            [(
                console_events::COMMAND,
                Subscription::Prioritized("configure", 1024)
            )]
        ),
        "{events:?}"
    );
}

#[test]
fn testConfigure() {
    let _previous = PreviousHandler(var_dumper::set_handler(None));

    let (dumper, output) = mock_dumper();
    let listener = DumpListener::new(cloner(), dumper, None);

    listener.configure(None);

    dump_foo_bar();

    assert_eq!(text(&output), "+foo-+bar-");
}

/// The stubbed input: `hasOption()` and `getOption()` give `has_option`
/// and `option`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the two stubbed answers of the data provider"
)]
fn input(has_option: bool, option: bool) -> Input {
    let mut items = Vec::new();
    if has_option {
        items.push(Item::Option(
            InputOption::new(
                "profile",
                Shortcut::None,
                Some(input_option::VALUE_NONE),
                "",
                Value::Null,
                SuggestedValues::None,
            )
            .unwrap(),
        ));
    }
    let parameters = if option {
        php_array!["--profile" => true]
    } else {
        PhpArray::new()
    };
    Input::array(parameters, Some(InputDefinition::new(items).unwrap())).unwrap()
}

#[rstest]
#[case::no_option(false, false, "+foo-+bar-", &[])]
#[case::option_off(true, false, "+foo-+bar-", &[])]
#[case::option_on(true, true, "", &["foo-", "bar-"])]
fn testConfigureWithProfilerDumper(
    #[case] has_option: bool,
    #[case] option: bool,
    #[case] expected_output: &str,
    #[case] expected_data: &[&str],
) {
    let _previous = PreviousHandler(var_dumper::set_handler(None));

    let (dumper, output) = mock_dumper();
    let profiler_data = Arc::new(Mutex::new(Vec::new()));
    let profiler_dumper: SharedDumper = Arc::new(Mutex::new(MockProfilerDumper {
        data: Arc::clone(&profiler_data),
    }));

    let listener = DumpListener::new(cloner(), dumper, Some(profiler_dumper));

    // `new BufferedOutput()`: the output is not read.
    let mut buffered = NullOutput::new();
    let mut event = ConsoleCommandEvent::new(ConsoleEvent::new(
        None,
        input(has_option, option),
        EventOutput::of(&mut buffered),
    ));
    listener.configure(Some(&mut event));

    dump_foo_bar();

    let data = profiler_data
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(
        (text(&output), data),
        (
            expected_output.to_owned(),
            expected_data
                .iter()
                .map(|s| (*s).to_owned())
                .collect::<Vec<_>>()
        )
    );
}
