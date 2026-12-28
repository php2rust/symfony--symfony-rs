//! `ConsoleApplicationRunner`, replayed from
//! `tests/data/console_application_runner.json`
//! (`oracle/recorders/runtime_console_application_runner.php`,
//! `scripts/record.sh runtime-console-application-runner`): the options
//! the application has, the `--env` and `--no-debug` values its command
//! gets, and the exit code. Upstream tests the runner only through its
//! phpt applications.
//!
//! The command writes to a shared buffer instead of the runner's output,
//! which the runner keeps as a trait object.
//!
//! Upstream: none

#![expect(clippy::expect_used, reason = "test code; a panic is a test failure")]

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_runtime::console_application_runner::ConsoleApplicationRunner;
use php2rs_rustfony_runtime::runtime_interface::RunnerInterface;
use rstest::rstest;
use serde_json::Value as Json;
use symfony_console::application::Application;
use symfony_console::command::command::{Code, Command};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_OPTIONAL};
use symfony_console::output::output::BufferedOutput;

fn case(title: &str) -> Json {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/console_application_runner.json"
    ))
    .expect("tests/data/console_application_runner.json");
    let data: Json = serde_json::from_str(&text).expect("JSON");
    data.as_array()
        .expect("cases")
        .iter()
        .find(|row| row[0] == title)
        .expect("case")
        .clone()
}

/// `var_export($value, true)` of a string or bool.
fn export(value: &Value) -> String {
    match value {
        Value::Bool(b) => b.to_string(),
        Value::String(s) => format!("'{}'", s.to_string_lossy()),
        other => format!("{other:?}"),
    }
}

/// `[exit code, output]` of the runner for the recorded case.
fn run(row: &Json) -> (i64, String) {
    let mut application = Application::new("app", "1.0");
    application.set_auto_exit(false);
    if row[2].as_bool().expect("own env") {
        application
            .with_definition(|definition| {
                definition.add_option(InputOption::new(
                    "env",
                    Shortcut::None,
                    Some(VALUE_OPTIONAL),
                    "Own env.",
                    Value::from("own"),
                    SuggestedValues::None,
                )?)
            })
            .expect("addOption()");
    }
    let written = Arc::new(Mutex::new(String::new()));
    let mut command = Command::new(Some("show"), None).expect("command");
    let buffer = Arc::clone(&written);
    command.set_code(Code::closure(move |input, _output| {
        let names: Vec<&str> = input
            .definition()
            .get_options()
            .iter()
            .map(InputOption::get_name)
            .collect();
        let mut text = format!("{}\n", names.join(","));
        for name in ["env", "no-debug"] {
            let value = if input.has_option(name) {
                export(&input.get_option(name)?)
            } else {
                "-".to_owned()
            };
            text.push_str(&[name, "=", &value, "\n"].concat());
        }
        buffer.lock().expect("buffer").push_str(&text);
        Ok(3)
    }));
    application.add_command(command).expect("addCommand()");

    let mut parameters = PhpArray::new();
    for (key, value) in row[3].as_object().expect("parameters") {
        let value = match value {
            Json::Bool(b) => Value::Bool(*b),
            other => Value::from(other.as_str().expect("string parameter")),
        };
        parameters.insert(key.as_str(), value);
    }
    let input = Input::array(parameters, None).expect("ArrayInput");
    let default_env = row[1].as_str().map(str::to_owned);
    let output = Box::new(BufferedOutput::new(None, false, None));
    let mut runner = ConsoleApplicationRunner::new(application, default_env, input, Some(output));
    let code = runner.run().expect("run()");
    let text = written.lock().expect("buffer").clone();
    (code, text)
}

#[rstest]
#[case::no_default_env("no default env")]
#[case::default_env("default env")]
#[case::env_given("env given")]
#[case::shortcut_given("shortcut given")]
#[case::own_env_option("own env option")]
fn runs_the_application_as_php_does(#[case] title: &str) {
    let row = case(title);
    let expected = (
        row[4].as_i64().expect("code"),
        row[5].as_str().expect("output").to_owned(),
    );
    assert_eq!(expected, run(&row));
}
