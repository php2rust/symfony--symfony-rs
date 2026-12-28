//! Port of Symfony\Component\Uid\Tests\Command\GenerateUuidCommandTest.php.
//!
//! Upstream: symfony/uid Tests/Command/GenerateUuidCommandTest.php

use php2rs_rustfony_uid::command::generate_uuid_command::GenerateUuidCommand;
use php2rs_rustfony_uid::factory::{UuidArg, UuidFactory};
use php2rs_rustfony_uid::uuid::{self, Static};
use php2rs_rustfony_uid::{AbstractUid as _, Uuid, UuidClass};
use rstest::rstest;
use symfony_console::command::command::Command;

use super::Arg::{self, Null, S};
use super::{complete, execute};

fn command() -> Command {
    command_with(UuidFactory::default())
}

fn command_with(factory: UuidFactory) -> Command {
    GenerateUuidCommand::command(factory).unwrap_or_else(|e| panic!("{e:?}"))
}

fn factory(classes: [UuidClass; 4], node: Option<&str>, namespace: Option<&str>) -> UuidFactory {
    let [default, time, name, random] = classes;
    UuidFactory::new(
        default,
        time,
        name,
        random,
        node.map(UuidArg::from),
        namespace.map(UuidArg::from),
    )
    .unwrap_or_else(|e| panic!("{e:?}"))
}

/// `Uuid::fromRfc4122(trim($display))`.
fn from_rfc4122(display: &str) -> Uuid {
    Uuid::from_rfc4122(Static::Class(UuidClass::Uuid), display.trim().as_bytes())
        .unwrap_or_else(|e| panic!("{e:?}"))
}

fn assert_fails(input: &[(&str, Arg<'_>)], message: &str) {
    let (status, display) = execute(command(), input);
    assert_eq!(1, status);
    assert!(
        display.contains(message),
        "{display:?} contains {message:?}"
    );
}

#[test]
fn testDefaults() {
    let (status, display) = execute(command(), &[]);
    assert_eq!(0, status);
    assert_eq!(UuidClass::V7, from_rfc4122(&display).class());

    let v4 = UuidFactory::new(
        UuidClass::V4,
        UuidClass::V7,
        UuidClass::V5,
        UuidClass::V4,
        None,
        None,
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    let (status, display) = execute(command_with(v4), &[]);
    assert_eq!(0, status);
    assert_eq!(UuidClass::V4, from_rfc4122(&display).class());
}

#[test]
fn testTimeBasedWithInvalidNode() {
    assert_fails(
        &[("--time-based", S("now")), ("--node", S("foo"))],
        "Invalid node \"foo\"",
    );
}

#[test]
fn testTimeBasedWithUnparsableTimestamp() {
    assert_fails(&[("--time-based", S("foo"))], "Invalid timestamp \"foo\"");
}

#[test]
fn testTimeBasedWithTimestampBeforeUUIDEpoch() {
    assert_fails(
        &[("--time-based", S("@-16807797990"))],
        "The timestamp must be positive.",
    );
}

#[test]
fn testTimeBased() {
    let (status, display) = execute(command(), &[("--time-based", S("now"))]);
    assert_eq!(0, status);
    assert_eq!(UuidClass::V7, from_rfc4122(&display).class());

    let v1 = factory(
        [UuidClass::V7, UuidClass::V1, UuidClass::V5, UuidClass::V4],
        Some("b2ba9fa1-d84a-4d49-bb0a-691421b27a00"),
        None,
    );
    let (status, display) = execute(
        command_with(v1),
        &[("--time-based", S("2000-01-02 19:09:17.871524 +00:00"))],
    );
    assert_eq!(0, status);
    let uuid = from_rfc4122(&display).to_string();
    assert_eq!(UuidClass::V1, from_rfc4122(&display).class());
    // assertStringMatchesFormat('1c31e868-c148-11d3-%s-691421b27a00')
    assert!(uuid.starts_with("1c31e868-c148-11d3-"), "{uuid}");
    assert!(uuid.ends_with("-691421b27a00"), "{uuid}");
}

#[test]
fn testNameBasedWithInvalidNamespace() {
    assert_fails(
        &[("--name-based", S("foo")), ("--namespace", S("bar"))],
        "Invalid namespace \"bar\"",
    );
}

#[test]
fn testNameBasedWithoutNamespace() {
    assert_fails(&[("--name-based", S("foo"))], "Missing namespace");
}

#[test]
fn testNameBased() {
    let (status, display) = execute(
        command(),
        &[
            ("--name-based", S("foo")),
            ("--namespace", S("bcdf2a0e-e287-4d20-a92f-103eda39b100")),
        ],
    );
    assert_eq!(0, status);
    assert_eq!(UuidClass::V5, from_rfc4122(&display).class());

    let v3 = factory(
        [UuidClass::V7, UuidClass::V1, UuidClass::V3, UuidClass::V4],
        None,
        Some("6fc5292a-5f9f-4ada-94a4-c4063494d657"),
    );
    let (status, display) = execute(command_with(v3), &[("--name-based", S("bar"))]);
    assert_eq!(0, status);
    assert_eq!(
        Uuid::new_of(UuidClass::V3, Some("54950ff1-375c-33e8-a992-2109e384091f")).ok(),
        Some(from_rfc4122(&display))
    );
}

#[test]
fn testRandomBased() {
    let (status, display) = execute(command(), &[("--random-based", Null)]);
    assert_eq!(0, status);
    assert_eq!(UuidClass::V4, from_rfc4122(&display).class());
}

#[rstest]
#[case::time_and_name(&[("--time-based", S("now")), ("--name-based", S("foo"))])]
#[case::time_and_random(&[("--time-based", S("now")), ("--random-based", Null)])]
#[case::name_and_random(&[("--name-based", S("now")), ("--random-based", Null)])]
#[case::all_three(&[("--time-based", S("now")), ("--name-based", S("now")), ("--random-based", Null)])]
fn testInvalidCombinationOfBasedOptions(#[case] input: &[(&str, Arg<'_>)]) {
    assert_fails(
        input,
        "Only one of \"--time-based\", \"--name-based\" or \"--random-based\"",
    );
}

#[rstest]
#[case::node(&[("--node", S("foo"))])]
#[case::name_and_node(&[("--name-based", S("now")), ("--node", S("foo"))])]
#[case::random_and_node(&[("--random-based", Null), ("--node", S("foo"))])]
fn testExtraNodeOption(#[case] input: &[(&str, Arg<'_>)]) {
    assert_fails(
        input,
        "Option \"--node\" can only be used with \"--time-based\"",
    );
}

#[rstest]
#[case::namespace(&[("--namespace", S("foo"))])]
#[case::time_and_namespace(&[("--time-based", S("now")), ("--namespace", S("foo"))])]
#[case::random_and_namespace(&[("--random-based", Null), ("--namespace", S("foo"))])]
fn testExtraNamespaceOption(#[case] input: &[(&str, Arg<'_>)]) {
    assert_fails(
        input,
        "Option \"--namespace\" can only be used with \"--name-based\"",
    );
}

#[test]
fn testCount() {
    let (status, display) = execute(command(), &[("--count", S("10"))]);
    assert_eq!(0, status);

    let uuids: Vec<&str> = display.trim().lines().collect();
    assert_eq!(10, uuids.len());
    for uuid in uuids {
        assert!(
            Uuid::is_valid(uuid.as_bytes(), uuid::FORMAT_RFC_4122),
            "{uuid}"
        );
    }
}

#[test]
fn testInvalidFormat() {
    assert_fails(&[("--format", S("foo"))], "Invalid format \"foo\"");
}

#[test]
fn testFormat() {
    let (status, display) = execute(command(), &[("--format", S("base32"))]);
    assert_eq!(0, status);

    Uuid::from_base32(Static::Class(UuidClass::Uuid), display.trim().as_bytes())
        .unwrap_or_else(|e| panic!("{e:?}"));
}

#[test]
fn testTimestampIncrementWhenGeneratingSeveralTimeBasedUuids() {
    let (status, display) = execute(
        command(),
        &[("--time-based", S("now")), ("--count", S("2"))],
    );
    assert_eq!(0, status);

    let uuids: Vec<&str> = display.trim().lines().collect();
    assert_ne!(uuids[0], uuids[1]);
}

#[test]
fn testNamespacePredefinedKeyword() {
    let (status, display) = execute(
        command(),
        &[
            ("--name-based", S("https://symfony.com")),
            ("--namespace", S("url")),
        ],
    );
    assert_eq!(0, status);

    assert_eq!(
        "9c7d0eda-982d-5708-b4bd-79b3b179725d",
        from_rfc4122(&display).to_string()
    );
}

#[rstest]
#[case::option_format(&["--format", ""], &["base32", "base58", "rfc4122"])]
fn testComplete(#[case] input: &[&str], #[case] expected: &[&str]) {
    assert_eq!(expected, complete(command(), "uuid:generate", input));
}
