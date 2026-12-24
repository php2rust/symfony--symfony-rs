//! Port of SignalMapTest.php, with upstream's names and assertions, and
//! the pcntl emulation's facts checked against what PHP recorded
//! (`tests/data/pcntl.json`, `scripts/record.sh console-pcntl`).
//!
//! Upstream: symfony/console Tests/SignalRegistry/SignalMapTest.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use php2rs_rustfony_console::pcntl::{self, SIGINT, SIGKILL, SIGSYS, SIGTERM, SignalDisposition};
use php2rs_rustfony_console::signal_registry::signal_map::SignalMap;
use serde_json::Value as Json;

#[test]
fn testSignalExists() {
    assert_eq!(Some("SIGINT"), SignalMap::get_signal_name(SIGINT));
    assert_eq!(Some("SIGKILL"), SignalMap::get_signal_name(SIGKILL));
    assert_eq!(Some("SIGTERM"), SignalMap::get_signal_name(SIGTERM));
    assert_eq!(Some("SIGSYS"), SignalMap::get_signal_name(SIGSYS));
}

#[test]
fn testSignalDoesNotExist() {
    assert_eq!(None, SignalMap::get_signal_name(999_999));
}

fn recorded() -> Json {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/pcntl.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn constants_are_phps() {
    let recorded: Vec<(String, i64)> = recorded()["constants"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c[0].as_str().unwrap().to_owned(), c[1].as_i64().unwrap()))
        .collect();
    let ours: Vec<(String, i64)> = pcntl::CONSTANTS
        .iter()
        .map(|(name, value)| ((*name).to_owned(), *value))
        .collect();
    assert_eq!(recorded, ours);
}

#[test]
fn signal_names_are_phps() {
    for case in recorded()["names"].as_array().unwrap() {
        let signal = case[0].as_i64().unwrap();
        assert_eq!(
            case[1].as_str(),
            SignalMap::get_signal_name(signal),
            "signal {signal}"
        );
    }
}

/// `pcntl_signal()` and `pcntl_signal_get_handler()`: the default
/// handler, and what installing one gives or throws. PHP's fatal error
/// for a signal no handler can be installed for is an `Error` here.
#[test]
fn handlers_are_phps() {
    for case in recorded()["handlers"].as_array().unwrap() {
        let signal = case[0].as_i64().unwrap();
        let answer = &case[1];
        let (get, set) = match answer {
            Json::String(fatal) => {
                assert_eq!(
                    SignalDisposition::Default,
                    pcntl::pcntl_signal_get_handler(signal).unwrap(),
                    "signal {signal}"
                );
                let e = pcntl::pcntl_signal(signal, SignalDisposition::handler(|_| Ok(())))
                    .unwrap_err();
                let expected = format!("Error installing signal handler for {signal}");
                assert!(fatal.contains(&expected), "signal {signal}: {fatal}");
                assert_eq!(("Error", expected.as_str()), (e.class(), e.message()));
                continue;
            }
            Json::Array(parts) => (&parts[0], &parts[1]),
            _ => panic!("signal {signal}: {answer}"),
        };
        match pcntl::pcntl_signal_get_handler(signal) {
            Ok(handler) => {
                assert_eq!(&Json::from(0), get, "signal {signal}");
                assert_eq!(SignalDisposition::Default, handler);
            }
            Err(e) => assert_eq!(
                get,
                &serde_json::json!([e.class(), e.message()]),
                "signal {signal}"
            ),
        }
        match pcntl::pcntl_signal(signal, SignalDisposition::handler(|_| Ok(()))) {
            Ok(accepted) => {
                assert_eq!(&Json::from(accepted), set, "signal {signal}");
                pcntl::pcntl_signal(signal, SignalDisposition::Default).unwrap();
            }
            Err(e) => assert_eq!(
                set,
                &serde_json::json!([e.class(), e.message()]),
                "signal {signal}"
            ),
        }
    }
}

#[test]
fn alarm_returns_what_is_left() {
    let recorded: Vec<i64> = recorded()["alarm"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect();
    let ours = vec![
        pcntl::pcntl_alarm(5),
        pcntl::pcntl_alarm(3),
        pcntl::pcntl_alarm(0),
        pcntl::pcntl_alarm(0),
    ];
    assert_eq!(recorded, ours);
}
