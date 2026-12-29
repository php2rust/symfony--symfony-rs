//! Port of the classes `Joli\JoliNotif\Driver\*Driver` that run a program.
//!
//! Upstream: none

use std::sync::{Arc, OnceLock};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use php2rs_compatibility_tools::value::Value;
use psr_log::LoggerInterface;
use symfony_process::{ExecutableFinder, Process};

use super::{DriverInterface, Error, Notification, OperatingSystem, Priority};

/// The program that shows the notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Program {
    /// `AppleScriptDriver`: `osascript` of macOS.
    AppleScript,
    /// `GrowlNotifyDriver`: `growlnotify`.
    GrowlNotify,
    /// `KDialogDriver`: `kdialog` of KDE.
    KDialog,
    /// `NotifySendDriver`: `notify-send` of libnotify.
    NotifySend,
    /// `PowerShellDriver`: `powershell.exe` of Windows 10.
    PowerShell,
    /// `SnoreToastDriver`: `snoretoast`.
    SnoreToast,
    /// `TerminalNotifierDriver`: `terminal-notifier` for macOS.
    TerminalNotifier,
}

/// `abstract class AbstractCliBasedDriver` with its `Program`.
pub struct CliDriver {
    program: Program,
    system: OperatingSystem,
    logger: Arc<dyn LoggerInterface>,
    is_binary_available: OnceLock<bool>,
}

impl std::fmt::Debug for CliDriver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CliDriver")
            .field("program", &self.program)
            .field("system", &self.system)
            .finish_non_exhaustive()
    }
}

impl CliDriver {
    /// `new …Driver($logger)`.
    pub fn new(
        program: Program,
        system: OperatingSystem,
        logger: Arc<dyn LoggerInterface>,
    ) -> Self {
        Self {
            program,
            system,
            logger,
            is_binary_available: OnceLock::new(),
        }
    }

    /// `getBinary()`.
    #[must_use]
    pub fn get_binary(&self) -> String {
        let name = match self.program {
            Program::AppleScript => "osascript",
            Program::GrowlNotify => "growlnotify",
            Program::KDialog => "kdialog",
            Program::NotifySend => "notify-send",
            Program::PowerShell => "powershell.exe",
            Program::SnoreToast => "snoretoast",
            Program::TerminalNotifier => "terminal-notifier",
        };
        let is_powershell_in_linux = self.program == Program::PowerShell
            && self.system == OperatingSystem::WindowsSubsystemForLinux;
        // It can be in the PATH, or in its usual directory of Windows.
        is_powershell_in_linux
            .then(|| {
                let directory = "/mnt/c/Windows/System32/WindowsPowerShell/v1.0";
                ExecutableFinder::new().find(name, None, &[directory])
            })
            .flatten()
            .unwrap_or_else(|| name.to_owned())
    }

    /// `getCommandLineArguments($notification)`.
    #[must_use]
    pub fn get_command_line_arguments(&self, notification: &Notification) -> Vec<String> {
        let body = notification.get_body().unwrap_or_default();
        let title = notification.get_title().filter(|title| !title.is_empty());
        let icon = notification.get_icon().filter(|icon| is_true(icon));
        let option = |name| notification.get_option(name).and_then(option_text);

        let mut arguments = Arguments::default();
        match self.program {
            Program::AppleScript => {
                let mut script = format!("display notification {}", quote(body));
                for (words, value) in [
                    (" with title ", title.map(str::to_owned)),
                    (" subtitle ", option("subtitle")),
                    (" sound name ", option("sound")),
                ] {
                    if let Some(value) = value {
                        script.push_str(words);
                        script.push_str(&quote(&value));
                    }
                }
                arguments.add(["-e", &script]);
            }
            Program::GrowlNotify => {
                arguments.add(["--message", body]);
                arguments.add_option("--title", title);
                arguments.add_option("--image", icon);
            }
            Program::KDialog => {
                arguments.add_option("--title", title);
                // The time to show it, in seconds.
                arguments.add(["--passivepopup", body, "5"]);
            }
            Program::NotifySend => {
                arguments.add_option("--icon", icon);
                arguments.add(["--"]);
                arguments.add(title);
                arguments.add([body]);
            }
            Program::PowerShell => {
                let command = self.powershell_command(notification);
                let options = ["-NoProfile", "-NonInteractive", "-EncodedCommand"];
                arguments.add(options);
                arguments.add([command.as_str()]);
            }
            Program::SnoreToast => {
                arguments.add(["-m", body]);
                arguments.add_option("-t", title);
                arguments.add_option("-p", icon);
            }
            Program::TerminalNotifier => {
                arguments.add(["-message", body]);
                arguments.add_option("-title", title);
                // The PHP code also needs macOS 10.9.
                let is_mac = self.system == OperatingSystem::MacOs;
                arguments.add_option("-contentImage", icon.filter(|_| is_mac));
                arguments.add_option("-open", option("url").as_deref());
                arguments.add_option("-sound", option("sound").as_deref());
            }
        }
        arguments.0
    }

    /// The script in the form that `-EncodedCommand` needs: UTF-16 in base64.
    /// The texts are base64 in the script too, so that no text can end a
    /// string of the script.
    fn powershell_command(&self, notification: &Notification) -> String {
        let mut icon = notification.get_icon().unwrap_or_default();
        if is_true(icon)
            && self.system == OperatingSystem::WindowsSubsystemForLinux
            && !is_on_windows_volume(icon)
        {
            self.logger.warning(
                "Only images from Windows volume can be used for PowerShell notification icon \
                 inside WSL. Please use a path starting by something like \"c:\\\" or \
                 \"/mnt/c/\".",
                vec![("path".to_owned(), Value::from(icon).into())],
            );
            icon = "";
        }
        let icon = if is_true(icon) {
            format!("file:///{}", icon.replace('\\', "/"))
        } else {
            String::new()
        };
        let script = include_str!("toast.ps1")
            .trim_end()
            .replace("\r\n", "\n")
            .replace(
                "{body}",
                &STANDARD.encode(notification.get_body().unwrap_or_default()),
            )
            .replace(
                "{title}",
                &STANDARD.encode(notification.get_title().unwrap_or_default()),
            )
            .replace("{icon}", &STANDARD.encode(icon));
        let utf_16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
        STANDARD.encode(utf_16)
    }

    /// `isBinaryAvailable()`.
    fn is_binary_available(&self) -> bool {
        *self.is_binary_available.get_or_init(|| {
            ExecutableFinder::new()
                .find(&self.get_binary(), None, &[])
                .is_some()
        })
    }
}

impl DriverInterface for CliDriver {
    fn class(&self) -> &str {
        match self.program {
            Program::AppleScript => "Joli\\JoliNotif\\Driver\\AppleScriptDriver",
            Program::GrowlNotify => "Joli\\JoliNotif\\Driver\\GrowlNotifyDriver",
            Program::KDialog => "Joli\\JoliNotif\\Driver\\KDialogDriver",
            Program::NotifySend => "Joli\\JoliNotif\\Driver\\NotifySendDriver",
            Program::PowerShell => "Joli\\JoliNotif\\Driver\\PowerShellDriver",
            Program::SnoreToast => "Joli\\JoliNotif\\Driver\\SnoreToastDriver",
            Program::TerminalNotifier => "Joli\\JoliNotif\\Driver\\TerminalNotifierDriver",
        }
    }

    fn is_supported(&self) -> bool {
        match self.program {
            Program::AppleScript => {
                self.system == OperatingSystem::MacOs && self.is_binary_available()
            }
            Program::PowerShell => matches!(
                self.system,
                OperatingSystem::Windows | OperatingSystem::WindowsSubsystemForLinux
            ),
            _ => self.is_binary_available(),
        }
    }

    fn get_priority(&self) -> Priority {
        match self.program {
            Program::GrowlNotify | Program::KDialog | Program::PowerShell => Priority::HIGH,
            Program::NotifySend | Program::SnoreToast | Program::TerminalNotifier => {
                Priority::MEDIUM
            }
            Program::AppleScript => Priority::LOW,
        }
    }

    fn send(&self, notification: &Notification) -> Result<bool, Error> {
        if notification.get_body().is_none_or(str::is_empty) {
            return Err(Error::InvalidNotification(
                "Notification body can not be empty".to_owned(),
            ));
        }
        let mut command = vec![self.get_binary()];
        command.extend(self.get_command_line_arguments(notification));
        let process = Process::new(command);
        if self.program == Program::SnoreToast {
            process.start()?;
            return Ok(true);
        }
        process.run()?;
        if !process.is_successful() {
            let context = [
                ("driver", Value::from(self.class())),
                ("command", Value::from(process.get_command_line())),
                (
                    "exit_code",
                    process.get_exit_code().map_or(Value::Null, Value::from),
                ),
            ];
            self.logger.error(
                &format!(
                    "Failed to send notification: {}",
                    process.get_error_output()?
                ),
                context
                    .map(|(key, value)| (key.to_owned(), value.into()))
                    .to_vec(),
            );
        }
        Ok(process.get_exit_code() == Some(0))
    }
}

/// The arguments of a program.
#[derive(Default)]
struct Arguments(Vec<String>);

impl Arguments {
    fn add<'a>(&mut self, arguments: impl IntoIterator<Item = &'a str>) {
        self.0.extend(arguments.into_iter().map(str::to_owned));
    }

    fn add_option(&mut self, name: &str, value: Option<&str>) {
        if let Some(value) = value {
            self.add([name, value]);
        }
    }
}

/// A string is `true` in a condition of PHP.
fn is_true(text: &str) -> bool {
    !text.is_empty() && text != "0"
}

/// An option (a string or an integer) as text, when it is `true` in a
/// condition of PHP.
fn option_text(option: &Value) -> Option<String> {
    let text = match option {
        Value::Int(number) => number.to_string(),
        Value::String(text) => String::from_utf8_lossy(text.as_ref()).into_owned(),
        _ => return None,
    };
    is_true(&text).then_some(text)
}

/// `quote($value)` of `AppleScriptDriver`.
fn quote(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `c:…` or `/mnt/c…`.
fn is_on_windows_volume(path: &str) -> bool {
    let is_letter = |byte: Option<&u8>| byte.is_some_and(u8::is_ascii_alphabetic);
    let bytes = path.as_bytes();
    (is_letter(bytes.first()) && bytes.get(1) == Some(&b':'))
        || (bytes
            .get(..5)
            .is_some_and(|start| start.eq_ignore_ascii_case(b"/mnt/"))
            && is_letter(bytes.get(5)))
}
