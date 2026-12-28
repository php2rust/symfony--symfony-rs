//! Replays `data/server_log_command.json`
//! (`oracle/recorders/monolog_server_log_command.php`, `scripts/record.sh
//! monolog-server-log-command`): the `server:log` command on the lines
//! `ServerLogHandler` sends, with its options, at a verbosity, decorated
//! or not, and what it prints. upstream has no tests for the command.
//!
//! Each case serves on a free port until its one client disconnects
//! (`ServerLogCommand::stop_after(1)`).
//!
//! Upstream: none

use std::io::Write as _;
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_monolog_bridge::command::ServerLogCommand;
use rstest::{fixture, rstest};
use serde_json::Value as Json;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

/// The recorded cases.
#[fixture]
#[once]
fn recorded() -> Vec<Json> {
    serde_json::from_str(include_str!("data/server_log_command.json")).unwrap()
}

/// A free local address.
fn free_host() -> String {
    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    probe.local_addr().unwrap().to_string()
}

/// Connects to `host` once it listens, sends `lines` and disconnects.
fn send(host: String, lines: Vec<String>) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut client = None;
        for _ in 0..200 {
            if let Ok(stream) = TcpStream::connect(&host) {
                client = Some(stream);
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let mut client = client.unwrap();
        for line in lines {
            client.write_all(line.as_bytes()).unwrap();
        }
    })
}

#[rstest]
#[case::plain("plain")]
#[case::debug_verbosity("debug_verbosity")]
#[case::filter("filter")]
#[case::format("format")]
#[case::not_a_record("not_a_record")]
#[case::decorated_log_ids("decorated_log_ids")]
fn server_log_prints_what_php_prints(recorded: &[Json], #[case] name: &str) {
    let case = recorded.iter().find(|c| c["name"] == name).unwrap();
    let host = free_host();
    let mut input = PhpArray::new();
    input.insert("--host", Value::from(host.as_str()));
    if let Some(options) = case["input"].as_object() {
        for (option, value) in options {
            input.insert(option.as_str(), Value::from(value.as_str().unwrap()));
        }
    }
    let lines = case["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap().to_owned())
        .collect();

    let client = send(host, lines);
    let mut tester = CommandTester::new(ServerLogCommand::stop_after(1).unwrap());
    tester
        .execute(
            input,
            ExecuteOptions {
                decorated: Some(case["decorated"].as_bool().unwrap()),
                verbosity: Some(case["verbosity"].as_i64().unwrap()),
                ..ExecuteOptions::default()
            },
        )
        .unwrap();
    client.join().unwrap();

    assert_eq!(
        tester.get_display(false).unwrap(),
        case["output"].as_str().unwrap()
    );
}
