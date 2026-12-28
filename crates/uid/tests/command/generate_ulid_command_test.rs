//! Port of Symfony\Component\Uid\Tests\Command\GenerateUlidCommandTest.php.
//!
//! Upstream: symfony/uid Tests/Command/GenerateUlidCommandTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_uid::command::generate_ulid_command::GenerateUlidCommand;
use php2rs_rustfony_uid::factory::UlidFactory;
use php2rs_rustfony_uid::ulid::{self, Static};
use php2rs_rustfony_uid::{Ulid, UlidClass};
use rstest::rstest;
use symfony_console::command::command::Command;

use super::Arg::S;
use super::{complete, execute};

fn command() -> Command {
    GenerateUlidCommand::command(UlidFactory).unwrap_or_else(|e| panic!("{e:?}"))
}

const ULID: Static<'static> = Static::Class(UlidClass::Ulid);

/// `#[Group('time-sensitive')]`: `ClockMock` fixes the clock.
#[test]
fn testDefaults() {
    let _clock = php2rs_compatibility_tools::value::clock::mock_at(
        php2rs_compatibility_tools::value::clock::microtime(),
    );
    // microtime(false): substr($time, 11).substr($time, 1, 4)
    let now = php2rs_compatibility_tools::value::clock::microtime();
    let seconds = now.floor();
    let fraction = format!("{:.8}", now - seconds);
    let time = format!("{seconds}{}", &fraction[1..5]);

    let (status, display) = execute(command(), &[]);
    assert_eq!(0, status);

    let ulid =
        Ulid::from_base32(ULID, display.trim().as_bytes()).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(
        DateTimeImmutable::create_from_format("U.u", &time, None).ok(),
        ulid.get_date_time().ok()
    );
}

#[test]
fn testUnparsableTimestamp() {
    let (status, display) = execute(command(), &[("--time", S("foo"))]);
    assert_eq!(1, status);
    assert!(display.contains("Invalid timestamp \"foo\""), "{display}");
}

#[test]
fn testTimestampBeforeUnixEpoch() {
    let (status, display) = execute(command(), &[("--time", S("@-42"))]);
    assert_eq!(1, status);
    assert!(
        display.contains("The timestamp must be positive"),
        "{display}"
    );
}

#[test]
fn testTimestamp() {
    let (status, display) = execute(command(), &[("--time", S("2021-02-16 18:09:42.999"))]);
    assert_eq!(0, status);

    let ulid =
        Ulid::from_base32(ULID, display.trim().as_bytes()).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(
        DateTimeImmutable::new("2021-02-16 18:09:42.999", None).ok(),
        ulid.get_date_time().ok()
    );
}

#[test]
fn testCount() {
    let (status, display) = execute(command(), &[("--count", S("10"))]);
    assert_eq!(0, status);

    let ulids: Vec<&str> = display.trim().lines().collect();
    assert_eq!(10, ulids.len());
    for ulid in ulids {
        assert!(
            Ulid::is_valid(ulid.as_bytes(), ulid::FORMAT_BASE_32),
            "{ulid}"
        );
    }
}

#[test]
fn testInvalidFormat() {
    let (status, display) = execute(command(), &[("--format", S("foo"))]);
    assert_eq!(1, status);
    assert!(display.contains("Invalid format \"foo\""), "{display}");
}

#[test]
fn testFormat() {
    let (status, display) = execute(command(), &[("--format", S("rfc4122"))]);
    assert_eq!(0, status);

    Ulid::from_rfc4122(ULID, display.trim().as_bytes()).unwrap_or_else(|e| panic!("{e:?}"));
}

#[test]
fn testUlidsAreDifferentWhenGeneratingSeveralNow() {
    let (status, display) = execute(command(), &[("--time", S("now")), ("--count", S("2"))]);
    assert_eq!(0, status);

    let ulids: Vec<&str> = display.trim().lines().collect();
    assert_ne!(ulids[0], ulids[1]);
}

#[rstest]
#[case::option_format(&["--format", ""], &["base32", "base58", "rfc4122"])]
fn testComplete(#[case] input: &[&str], #[case] expected: &[&str]) {
    assert_eq!(expected, complete(command(), "ulid:generate", input));
}
