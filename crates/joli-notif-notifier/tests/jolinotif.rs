//! The tests of jolicode/jolinotif 3.4.2: `DefaultNotifierTest` and the tests
//! of the drivers, whose expected command lines are in
//! `tests/data/command_lines.tsv`.
//!
//! `JoliNotif` source copyright (c) 2015 Loïck Piera; distributed under MIT.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use php2rs_rustfony_joli_notif_notifier::jolinotif::{
    CliDriver, DefaultDrivers, DefaultNotifier, DriverInterface, Error, Notification,
    NotifierInterface as _, OperatingSystem, Priority, Program,
};
use psr_log::{Context, LogLevel, LoggerInterface, NullLogger};
use rstest::rstest;

const ICON: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/image.gif");
const COMMAND_LINES: &str = include_str!("data/command_lines.tsv");

/// `fixtures/ConfigurableDriver.php`.
#[derive(Debug)]
struct ConfigurableDriver {
    is_supported: bool,
    priority: Priority,
}

impl DriverInterface for ConfigurableDriver {
    fn class(&self) -> &'static str {
        "ConfigurableDriver"
    }

    fn is_supported(&self) -> bool {
        self.is_supported
    }

    fn get_priority(&self) -> Priority {
        self.priority
    }

    fn send(&self, _notification: &Notification) -> Result<bool, Error> {
        Ok(true)
    }
}

fn configurable(is_supported: bool, priority: Priority) -> Arc<dyn DriverInterface> {
    Arc::new(ConfigurableDriver {
        is_supported,
        priority,
    })
}

#[derive(Default)]
struct Logs(Mutex<Vec<(LogLevel, String)>>);

impl LoggerInterface for Logs {
    fn log(&self, level: LogLevel, message: &str, _context: Context) {
        self.0.lock().unwrap().push((level, message.to_owned()));
    }
}

fn driver(program: Program, system: OperatingSystem) -> CliDriver {
    CliDriver::new(program, system, Arc::new(NullLogger))
}

#[rstest]
// testItUsesTheOnlySupportedDriver
#[case(&[(true, 50)], 0)]
// testItUsesTheFirstSupportedDriverWhenNoPrioritiesAreGiven
#[case(&[(false, 50), (true, 50), (true, 50), (true, 50)], 1)]
// testItUsesTheBestSupportedDriver
#[case(&[(false, 50), (true, 5), (true, 8), (false, 50), (true, 6)], 2)]
// testItUsesTheFirstOfTheBestSupportedDrivers
#[case(&[(false, 50), (true, 5), (true, 8), (false, 50), (true, 8)], 2)]
fn uses_the_best_driver(#[case] drivers: &[(bool, i64)], #[case] expected: usize) {
    let drivers: Vec<_> = drivers
        .iter()
        .map(|(is_supported, priority)| configurable(*is_supported, Priority(*priority)))
        .collect();
    let notifier = DefaultNotifier::new(None, drivers.clone(), DefaultDrivers::Use);

    assert!(Arc::ptr_eq(
        &drivers[expected],
        notifier.get_driver().unwrap()
    ));
}

#[test]
fn testItLogsWhenNoDriverAvailable() {
    let logs = Arc::new(Logs::default());
    let notifier = DefaultNotifier::new(
        Some(Arc::clone(&logs) as _),
        vec![configurable(false, Priority::MEDIUM)],
        DefaultDrivers::Ignore,
    );

    assert!(notifier.get_driver().is_none());
    assert!(!notifier.send(&Notification::new()).unwrap());
    assert_eq!(
        [
            (
                LogLevel::Debug,
                "Could not find any suitable driver.".to_owned()
            ),
            (
                LogLevel::Warning,
                "No driver available to display a notification on your system.".to_owned()
            ),
        ],
        logs.0.lock().unwrap().as_slice()
    );
}

fn notification(kind: &str) -> Notification {
    let body = Notification::new().set_body("I'm the notification body");
    let title = "I'm the notification title";
    let subtitle = "I'm the notification subtitle";
    let url = "https://google.com";
    match kind {
        "Body" => body,
        "WithATitle" => body.set_title(title),
        "WithASubtitle" => body.add_option("subtitle", subtitle),
        "WithASound" => body.add_option("sound", "Frog"),
        "WithAnUrl" => body.add_option("url", url),
        "WithAnIcon" => body.set_icon(ICON),
        "WithAllOptions" => body
            .set_title(title)
            .add_option("subtitle", subtitle)
            .add_option("sound", "Frog")
            .add_option("url", url)
            .set_icon(ICON),
        _ => panic!("{kind}"),
    }
}

/// The command line as symfony/process writes it on Unix.
fn command_line(driver: &CliDriver, notification: &Notification) -> String {
    std::iter::once(driver.get_binary())
        .chain(driver.get_command_line_arguments(notification))
        .map(|argument| format!("'{}'", argument.replace('\'', "'\\''")))
        .collect::<Vec<_>>()
        .join(" ")
}

#[rstest]
#[case("AppleScript", Program::AppleScript, OperatingSystem::MacOs)]
#[case("GrowlNotify", Program::GrowlNotify, OperatingSystem::MacOs)]
#[case("KDialog", Program::KDialog, OperatingSystem::Unix)]
#[case("NotifySend", Program::NotifySend, OperatingSystem::Unix)]
#[case("PowerShell", Program::PowerShell, OperatingSystem::Windows)]
#[case("SnoreToast", Program::SnoreToast, OperatingSystem::Windows)]
#[case("TerminalNotifier", Program::TerminalNotifier, OperatingSystem::MacOs)]
fn testConfigureProcessAcceptAnyValidNotification(
    #[case] name: &str,
    #[case] program: Program,
    #[case] system: OperatingSystem,
) {
    let driver = driver(program, system);
    let mut count = 0;
    for line in COMMAND_LINES.lines().skip(1) {
        let columns: Vec<_> = line.split('\t').collect();
        let [of, kind, expected] = columns[..] else {
            panic!("{line}")
        };
        if of != name {
            continue;
        }
        count += 1;
        let notification = notification(kind);
        let actual = command_line(&driver, &notification);
        if program == Program::PowerShell {
            let icon = notification.get_icon().map_or_else(String::new, |icon| {
                format!("file:///{}", icon.replace('\\', "/"))
            });
            let of_the_test = "file:////tmp/jolinotif-tests-fixtures/image.gif";
            let expected =
                script(expected).replace(&STANDARD.encode(of_the_test), &STANDARD.encode(icon));
            assert_eq!(expected, script(&actual), "{kind}");
        } else {
            let expected = expected.replace("{icon}", notification.get_icon().unwrap_or_default());
            assert_eq!(expected, actual, "{kind}");
        }
    }
    assert_eq!(7, count);
}

/// The PowerShell script in the last argument.
fn script(command_line: &str) -> String {
    let argument = command_line.rsplit(' ').next().unwrap().trim_matches('\'');
    let bytes = STANDARD.decode(argument).unwrap();
    let units: Vec<_> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    String::from_utf16(&units).unwrap()
}

#[test]
fn testItDoesNotEvaluatePowerShellExpressions() {
    let body = "it's $(whoami) `\"; whoami; `\" ’); whoami; (‘";
    let arguments = driver(Program::PowerShell, OperatingSystem::Windows)
        .get_command_line_arguments(&Notification::new().set_body(body));

    let script = script(&arguments[3]);

    assert!(!script.contains("whoami"));
    let encoded = STANDARD.encode(body);
    assert!(script.contains(&format!("FromBase64String('{encoded}')")));
}

#[test]
fn testItEscapesBackslashesAndQuotes() {
    let notification = Notification::new().set_body("a\\\" & (do shell script \"id\") & \"");
    let arguments = driver(Program::AppleScript, OperatingSystem::MacOs)
        .get_command_line_arguments(&notification);

    assert_eq!(
        "display notification \"a\\\\\\\" & (do shell script \\\"id\\\") & \\\"\"",
        arguments[1]
    );
}

#[rstest]
fn a_notification_needs_a_body(
    #[values(Notification::new(), Notification::new().set_body(""))] notification: Notification,
) {
    let error = driver(Program::NotifySend, OperatingSystem::Unix)
        .send(&notification)
        .unwrap_err();

    assert!(matches!(error, Error::InvalidNotification(_)));
    assert_eq!("Notification body can not be empty", error.to_string());
}

#[rstest]
fn testTitleEqualToZeroIsNotIgnored(
    #[values(
        Program::AppleScript,
        Program::GrowlNotify,
        Program::KDialog,
        Program::NotifySend,
        Program::PowerShell,
        Program::SnoreToast,
        Program::TerminalNotifier
    )]
    program: Program,
) {
    let driver = driver(program, OperatingSystem::Unix);
    let body = Notification::new().set_body("body");

    assert_ne!(
        driver.get_command_line_arguments(&body),
        driver.get_command_line_arguments(&body.clone().set_title("0"))
    );
}

#[rstest]
#[case(Program::AppleScript, Priority::LOW)]
#[case(Program::GrowlNotify, Priority::HIGH)]
#[case(Program::KDialog, Priority::HIGH)]
#[case(Program::NotifySend, Priority::MEDIUM)]
#[case(Program::PowerShell, Priority::HIGH)]
#[case(Program::SnoreToast, Priority::MEDIUM)]
#[case(Program::TerminalNotifier, Priority::MEDIUM)]
fn testGetPriority(#[case] program: Program, #[case] expected: Priority) {
    assert_eq!(
        expected,
        driver(program, OperatingSystem::Unix).get_priority()
    );
}

/// A program with the name `notify-send` gets the texts, and its exit code is
/// the answer.
#[cfg(unix)]
#[test]
fn runs_the_program() {
    use std::os::unix::fs::PermissionsExt as _;

    let directory = std::env::temp_dir().join(format!("joli-notif-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let program = directory.join("notify-send");
    let log = directory.join("log");
    let script = format!(
        "#!/bin/sh\nprintf '%s|' \"$@\" > {}\n[ \"$2\" != fail ] || {{ echo no >&2; exit 3; }}\n",
        log.display()
    );
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = std::env::var("PATH").unwrap_or_default();
    let process = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "jolinotif::sends_in_a_process", "--ignored"])
        .env("PATH", format!("{}:{path}", directory.display()))
        .status()
        .unwrap();

    assert!(process.success());
    assert_eq!("--|fail|text|", std::fs::read_to_string(&log).unwrap());
    std::fs::remove_dir_all(&directory).unwrap();
}

/// Only for `runs_the_program`, which gives it a `PATH`.
#[cfg(unix)]
#[test]
#[ignore = "needs the PATH of runs_the_program()"]
fn sends_in_a_process() {
    let logs = Arc::new(Logs::default());
    let driver = CliDriver::new(
        Program::NotifySend,
        OperatingSystem::Unix,
        Arc::clone(&logs) as _,
    );
    let body = Notification::new().set_body("text");

    assert!(driver.is_supported());
    assert!(driver.send(&body.clone().set_title("title")).unwrap());
    assert!(!driver.send(&body.set_title("fail")).unwrap());
    assert_eq!(
        [(
            LogLevel::Error,
            "Failed to send notification: no\n".to_owned()
        )],
        logs.0.lock().unwrap().as_slice()
    );
}
