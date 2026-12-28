//! `ServerDumpPlaceholderCommand`, replayed from
//! `tests/data/server_dump_placeholder.json`
//! (`oracle/recorders/debug_bundle_server_dump_placeholder.php`,
//! `scripts/record.sh debug-bundle-server-dump-placeholder`): what it copies
//! from `ServerDumpCommand`, and the warning it writes. Upstream has no
//! test for the class.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_debug_bundle::command::server_dump_placeholder_command::ServerDumpPlaceholderCommand;
use rstest::{fixture, rstest};
use serde_json::Value as Json;
use symfony_console::command::command::Command;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

#[fixture]
fn data() -> Json {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/server_dump_placeholder.json"
    ))
    .unwrap();
    serde_json::from_str(&text).unwrap()
}

fn command() -> Command {
    ServerDumpPlaceholderCommand::command(None, Vec::new()).unwrap()
}

fn text(data: &Json, key: &str) -> String {
    data[key].as_str().unwrap().to_owned()
}

#[rstest]
#[case::name("name")]
#[case::description("description")]
#[case::help("help")]
#[case::synopsis("synopsis")]
#[case::format_description("format_description")]
fn test_copies_the_replaced_command(data: Json, #[case] key: &str) {
    let mut command = command();
    let actual = match key {
        "name" => command.get_name().unwrap().to_owned(),
        "description" => command.get_description().to_owned(),
        "help" => command.get_help().to_owned(),
        "synopsis" => command.get_synopsis(false),
        _ => command
            .get_definition()
            .get_option("format")
            .unwrap()
            .get_description()
            .to_owned(),
    };
    assert_eq!(text(&data, key), actual);
}

fn options() -> ExecuteOptions {
    ExecuteOptions {
        decorated: Some(false),
        ..ExecuteOptions::default()
    }
}

#[rstest]
fn test_execute_writes_the_warning(data: Json) {
    let mut tester = CommandTester::new(command());
    let status = tester.execute(PhpArray::new(), options()).unwrap();
    assert_eq!(
        (data["status"].as_i64().unwrap(), text(&data, "display")),
        (status, tester.get_display(true).unwrap())
    );
}

#[rstest]
fn test_execute_writes_the_warning_to_the_error_output(data: Json) {
    let expected = &data["separate"];
    let mut tester = CommandTester::new(command());
    tester.set_capture_stderr_separately(true);
    let status = tester.execute(PhpArray::new(), options()).unwrap();
    assert_eq!(
        (
            expected["status"].as_i64().unwrap(),
            text(expected, "display"),
            text(expected, "error_output"),
        ),
        (
            status,
            tester.get_display(true).unwrap(),
            tester.get_error_output(true).unwrap(),
        )
    );
}
