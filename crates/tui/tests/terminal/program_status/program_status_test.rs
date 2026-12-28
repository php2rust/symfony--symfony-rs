//! Upstream: symfony/tui Tests/Terminal/ProgramStatus/ProgramStatusTest.php

use php2rs_rustfony_tui::Exception;
use php2rs_rustfony_tui::terminal::program_status::{
    ProgramBlockKind, ProgramState, ProgramStatus, ProgramStatusOptions,
};
use rstest::rstest;

fn options() -> ProgramStatusOptions {
    ProgramStatusOptions::default()
}

/// The length of `base64_encode($text)`.
fn base64_len(text: Option<&[u8]>) -> usize {
    text.unwrap().len().div_ceil(3) * 4
}

/// `$this->expectException(InvalidArgumentException::class)`.
#[track_caller]
fn assert_invalid<T>(result: php2rs_rustfony_tui::Result<T>) -> String {
    match result {
        Err(Exception::InvalidArgument(message)) => message,
        _ => panic!("expected an InvalidArgumentException"),
    }
}

#[test]
fn testEveryKey() {
    let status = ProgramStatus::new(
        ProgramState::Blocked,
        ProgramStatusOptions {
            message: Some(b"Approve deploy?".to_vec()),
            app: Some("deploy".to_owned()),
            kind: Some(ProgramBlockKind::Permission),
            progress: Some(40),
            id: Some("deploy/eu-west".to_owned()),
            title: Some(b"EU West".to_vec()),
        },
    )
    .unwrap();

    // The title and the message are in base64
    assert_eq!(
        b"\x1b]7501;state=blocked:id=deploy/eu-west:kind=permission:progress=40:app=deploy:title=RVUgV2VzdA==:msg=QXBwcm92ZSBkZXBsb3k/\x1b\\".as_slice(),
        status.to_escape_sequence()
    );
}

#[test]
fn testTheLargestReportFitsTheSequenceLimit() {
    let segment = "a".repeat(32);
    let id = format!("{segment}/{segment}/{segment}/{}", "b".repeat(29));
    let status = ProgramStatus::new(
        ProgramState::Blocked,
        ProgramStatusOptions {
            message: Some(vec![b'm'; 3000]),
            app: Some(segment),
            kind: Some(ProgramBlockKind::Permission),
            progress: Some(100),
            id: Some(id),
            title: Some(vec![b't'; 300]),
        },
    )
    .unwrap();

    assert_eq!(2732, base64_len(status.message()));
    assert_eq!(256, base64_len(status.title()));
    assert!(status.to_escape_sequence().len() <= 4096);
}

#[rstest]
#[case::empty("")]
#[case::empty_segment("build//test")]
#[case::separator("build:test")]
#[case::trailing_newline("build\n")]
#[case::segment_too_long(&"a".repeat(33))]
#[case::too_deep("1/2/3/4/5/6/7/8/9")]
#[case::too_long(&[(); 4].map(|()| "a".repeat(32)).join("/"))]
fn testInvalidId(#[case] id: &str) {
    assert_invalid(ProgramStatus::new(
        ProgramState::Working,
        ProgramStatusOptions {
            id: Some(id.to_owned()),
            ..options()
        },
    ));
}

#[rstest]
#[case::empty("")]
#[case::empty_segment("build//test")]
#[case::separator("build:test")]
#[case::trailing_newline("build\n")]
#[case::segment_too_long(&"a".repeat(33))]
#[case::too_deep("1/2/3/4/5/6/7/8/9")]
#[case::too_long(&[(); 4].map(|()| "a".repeat(32)).join("/"))]
fn testInvalidIdIsRejectedWhenClearing(#[case] id: &str) {
    assert_invalid(ProgramStatus::to_clear_escape_sequence(Some(id)));
}

#[test]
fn testDeepestValidId() {
    let status = ProgramStatus::new(
        ProgramState::Idle,
        ProgramStatusOptions {
            id: Some("1/2/3/4/5/6/7/8".to_owned()),
            ..options()
        },
    )
    .unwrap();

    assert_eq!(Some("1/2/3/4/5/6/7/8"), status.id());
}

fn with_message(state: ProgramState, message: &[u8]) -> ProgramStatus {
    ProgramStatus::new(
        state,
        ProgramStatusOptions {
            message: Some(message.to_vec()),
            ..options()
        },
    )
    .unwrap()
}

#[test]
fn testControlCharactersInTheMessageAreReplacedBySpaces() {
    let status = with_message(
        ProgramState::Error,
        b"rsync failed:\n\tdisk\x1b[31m full\xc2\x9b\x7f",
    );

    assert_eq!(Some(&b"rsync failed: disk full"[..]), status.message());
}

#[test]
fn testControlCharactersInTheTitleAreReplacedBySpaces() {
    let status = ProgramStatus::new(
        ProgramState::Working,
        ProgramStatusOptions {
            title: Some(b"EU\nWest\x1b".to_vec()),
            ..options()
        },
    )
    .unwrap();

    assert_eq!(Some(&b"EU West"[..]), status.title());
}

#[test]
fn testInvalidUtf8InTheMessageIsScrubbed() {
    let status = with_message(ProgramState::Done, b"caf\xe9");

    assert!(std::str::from_utf8(status.message().unwrap()).is_ok());
}

#[test]
fn testBlankMessageIsOmitted() {
    let status = with_message(ProgramState::Done, b" \n ");

    assert_eq!(None, status.message());
    assert_eq!(
        b"\x1b]7501;state=done\x1b\\".as_slice(),
        status.to_escape_sequence()
    );
}

#[test]
fn testLongMessageIsCutOnACharacterBoundary() {
    let status = with_message(
        ProgramState::Working,
        format!("a{}", "é".repeat(1100)).as_bytes(),
    );

    assert_eq!(
        Some(format!("a{}", "é".repeat(1023)).as_bytes()),
        status.message()
    );
}

#[rstest]
#[case::empty("")]
#[case::too_long(&"a".repeat(33))]
#[case::separator("my:app")]
#[case::trailing_newline("cargo\n")]
fn testInvalidApp(#[case] app: &str) {
    assert_invalid(ProgramStatus::new(
        ProgramState::Working,
        ProgramStatusOptions {
            app: Some(app.to_owned()),
            ..options()
        },
    ));
}

#[test]
fn testKindRequiresTheBlockedState() {
    let message = assert_invalid(ProgramStatus::new(
        ProgramState::Working,
        ProgramStatusOptions {
            kind: Some(ProgramBlockKind::Question),
            ..options()
        },
    ));

    assert_eq!(
        "A program status kind is only supported for the \"blocked\" state, \"working\" given.",
        message
    );
}

#[test]
fn testProgressRequiresAWorkingOrBlockedState() {
    assert_invalid(ProgramStatus::new(
        ProgramState::Done,
        ProgramStatusOptions {
            progress: Some(50),
            ..options()
        },
    ));
}

#[rstest]
#[case(-1)]
#[case(101)]
fn testProgressMustBeAPercentage(#[case] progress: i64) {
    assert_invalid(ProgramStatus::new(
        ProgramState::Working,
        ProgramStatusOptions {
            progress: Some(progress),
            ..options()
        },
    ));
}
