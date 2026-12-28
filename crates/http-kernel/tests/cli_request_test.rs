//! `CliRequestTest` of symfony/console, whose `CliRequest` is a request of
//! this component. `BackupGlobals`: `$_SERVER` is the thread's here.
//!
//! Upstream: symfony/console Tests/Debug/CliRequestTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_http_kernel::console::cli_request::CliRequest;
use symfony_console::application::SharedCommand;
use symfony_console::command::command::Command;
use symfony_console::command::traceable_command::TraceableCommand;
use symfony_console::env::set_server;
use symfony_console::input::input::Input;
use symfony_stopwatch::Stopwatch;

/// `__FILE__`.
const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cli_request_test.rs");
const COMMAND_VARIABLE: &str = "SYMFONY_CLI_CONSOLE_COMMAND";
const SCRIPT_VARIABLE: &str = "SYMFONY_CLI_CONSOLE_SCRIPT";

/// `new CliRequest($command)` for `new TraceableCommand(new
/// Command('cache:clear'), new Stopwatch())` with this input.
fn cli_request(input: &str) -> (Arc<CliRequest>, String) {
    let command = Command::new(Some("cache:clear"), None).unwrap();
    let command = TraceableCommand::new(
        &SharedCommand::new(command),
        Arc::new(Stopwatch::new(false)),
    )
    .unwrap();
    let input = Input::string(input).unwrap().to_php_string();
    command.trace().input = Some(input.clone());

    (CliRequest::new(command, PhpArray::new()).unwrap(), input)
}

#[test]
fn testUriPreservesTheConsoleLauncher() {
    set_server("SCRIPT_FILENAME", Some(FILE));
    set_server(COMMAND_VARIABLE, Some(r#"["custom-symfony","console"]"#));
    set_server(SCRIPT_VARIABLE, Some(FILE));

    let (request, input) = cli_request("cache:clear --no-warmup");
    set_server(COMMAND_VARIABLE, None);
    set_server(SCRIPT_VARIABLE, None);

    assert_eq!(format!("custom-symfony console {input}"), request.get_uri());
    request.forget();
}

#[test]
fn testUriIgnoresTheBinaryMarkerForPhpCommands() {
    set_server("PHP_SELF", Some("bin/worker"));
    set_server("SYMFONY_CLI_BINARY_NAME", Some("symfony"));
    set_server(COMMAND_VARIABLE, None);
    set_server(SCRIPT_VARIABLE, None);

    let (request, input) = cli_request("cache:clear");

    let uri = request.get_uri();
    assert!(uri.ends_with(&format!("bin/worker {input}")), "{uri}");
    request.forget();
}
