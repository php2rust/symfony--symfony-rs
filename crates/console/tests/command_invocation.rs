//! `CommandInvocationTest` of symfony/console 8.2, with upstream's names,
//! assertions and provider rows.
//!
//! Upstream: none

use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::application::Application;
use php2rs_rustfony_console::command::command::Command;
use php2rs_rustfony_console::env::{server, set_server};
#[cfg(not(windows))]
use php2rs_rustfony_console::formatter::output_formatter::OutputFormatter;
#[cfg(not(windows))]
use php2rs_rustfony_console::helper::command_invocation::format_escaped;
use php2rs_rustfony_console::helper::command_invocation::{Invoked, format as invocation};

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");

const NAMES: [&str; 4] = [
    "PHP_SELF",
    "SCRIPT_FILENAME",
    "SYMFONY_CLI_CONSOLE_COMMAND",
    "SYMFONY_CLI_CONSOLE_SCRIPT",
];

/// `#[BackupGlobals(true)]`.
struct BackupGlobals([Option<String>; 4]);

impl BackupGlobals {
    fn new() -> Self {
        Self(NAMES.map(server))
    }
}

impl Drop for BackupGlobals {
    fn drop(&mut self) {
        for (name, value) in NAMES.iter().zip(&self.0) {
            set_server(name, value.as_deref());
        }
    }
}

/// The launcher of the Symfony CLI for the current script.
fn launcher(command: &str) -> BackupGlobals {
    let backup = BackupGlobals::new();
    set_server("SCRIPT_FILENAME", Some(FILE));
    set_server("SYMFONY_CLI_CONSOLE_COMMAND", Some(command));
    set_server("SYMFONY_CLI_CONSOLE_SCRIPT", Some(FILE));
    backup
}

/// No launcher, and the script as the current one.
#[cfg(unix)]
fn without_launcher(script: &str) -> BackupGlobals {
    let backup = BackupGlobals::new();
    set_server("PHP_SELF", Some(script));
    set_server("SYMFONY_CLI_CONSOLE_COMMAND", None);
    set_server("SYMFONY_CLI_CONSOLE_SCRIPT", None);
    backup
}

#[test]
fn testCurrentAndSiblingCommands() -> Result<(), ConsoleError> {
    let _globals = launcher(r#"["symfony","console"]"#);
    for single_command in [false, true] {
        let mut application = Application::default();
        application.add_command(Command::new(Some("secrets:list"), None)?)?;
        application.set_default_command("secrets:list", single_command)?;
        let command = application.find("secrets:list")?;
        let command = command.lock();

        let name = if single_command { "" } else { " secrets:list" };
        assert_eq!(
            format!("symfony console{name}"),
            invocation(Invoked::Command(&command), None)
        );
        assert_eq!(
            "symfony console secrets:set",
            invocation(Invoked::Name("secrets:set"), None)
        );
        assert_eq!("symfony console", invocation(Invoked::Launcher, None));
    }
    Ok(())
}

#[test]
#[cfg(not(windows))]
fn testReturnsRawShellText() {
    let _globals = launcher(r#"["/tmp/<info>/symfony","console"]"#);

    assert_eq!(
        "'/tmp/<info>/symfony' console cache:clear",
        invocation(Invoked::Name("cache:clear"), None)
    );
}

#[test]
#[cfg(not(windows))]
fn testEscapedInvocationPreservesFormatterTags() -> Result<(), ConsoleError> {
    let _globals = launcher(r#"["/tmp/<info>/symfony","console"]"#);

    let command = Command::new(Some("cache:clear"), None)?;
    let escaped = format_escaped(Invoked::Command(&command), None);

    assert_eq!(
        "'/tmp/<info>/symfony' console cache:clear",
        OutputFormatter::default().format(Some(&format!("<comment>{escaped}</comment>")))?
    );
    Ok(())
}

#[test]
fn testUnnamedCommandOnlyReturnsThePrefix() -> Result<(), ConsoleError> {
    let _globals = launcher(r#"["symfony","console"]"#);

    assert_eq!(
        "symfony console",
        invocation(Invoked::Command(&Command::new(None, None)?), None)
    );
    Ok(())
}

/// A script of the mode in the directory, deleted at the end of the test.
#[cfg(unix)]
struct Script(std::path::PathBuf);

#[cfg(unix)]
impl Script {
    fn new(directory: &std::path::Path, name: &str, mode: u32) -> std::io::Result<Self> {
        use std::os::unix::fs::PermissionsExt;

        let path = directory.join(format!("console-invocation-{}-{name}", std::process::id()));
        std::fs::write(&path, "")?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))?;
        Ok(Self(path))
    }

    fn path(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

#[cfg(unix)]
impl Drop for Script {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
#[cfg(unix)]
fn testExecutableScriptRunsWithoutPhp() -> std::io::Result<()> {
    let script = Script::new(&std::env::temp_dir(), "executable", 0o755)?;
    let _globals = without_launcher(&script.path());

    assert_eq!(
        format!("{} cache:clear", script.path()),
        invocation(Invoked::Name("cache:clear"), None)
    );
    Ok(())
}

#[test]
#[cfg(unix)]
fn testNonExecutableScriptRunsWithPhp() -> std::io::Result<()> {
    let script = Script::new(&std::env::temp_dir(), "plain", 0o644)?;
    let _globals = without_launcher(&script.path());

    assert_eq!(
        format!("php {} cache:clear", script.path()),
        invocation(Invoked::Name("cache:clear"), None)
    );
    Ok(())
}

/// Upstream changes to the directory of the script; the tests of this
/// program share one working directory, so the script is in it.
#[test]
#[cfg(unix)]
fn testExecutableScriptWithoutDirectoryRunsWithPhp() -> std::io::Result<()> {
    let script = Script::new(&std::env::current_dir()?, "directory", 0o755)?;
    let name = script.path().rsplit('/').next().map(str::to_owned);
    let name = name.unwrap_or_default();
    let _globals = without_launcher(&name);

    assert_eq!(
        format!("php {name} cache:clear"),
        invocation(Invoked::Name("cache:clear"), None)
    );
    Ok(())
}

#[test]
#[cfg(unix)]
fn testFallbackScriptForStandaloneCallers() -> std::io::Result<()> {
    let script = Script::new(&std::env::temp_dir(), "fallback", 0o755)?;
    let _globals = without_launcher(&script.path());
    set_server("SCRIPT_FILENAME", Some(FILE));

    assert_eq!(
        "php bin/console importmap:install",
        invocation(Invoked::Name("importmap:install"), Some("bin/console"))
    );
    Ok(())
}

#[test]
fn testLauncherTakesPrecedenceOverTheFallbackScript() {
    let _globals = launcher(r#"["symfony","console"]"#);
    set_server("PHP_SELF", Some("custom-console.php"));

    assert_eq!(
        "symfony console importmap:install",
        invocation(Invoked::Name("importmap:install"), Some("bin/console"))
    );
}

#[test]
fn testFallbackScriptCannotAuthenticateTheLauncher() {
    let _globals = launcher(r#"["symfony","console"]"#);
    set_server(
        "PHP_SELF",
        Some(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")),
    );
    set_server("SCRIPT_FILENAME", None);

    assert!(!invocation(Invoked::Name("cache:clear"), Some(FILE)).contains("symfony console"));
}

/// `%command.invocation%` in the help text.
#[test]
fn processed_help_has_the_invocation() -> Result<(), ConsoleError> {
    let _globals = launcher(r#"["symfony","console"]"#);
    let mut command = Command::new(Some("cache:clear"), None)?;
    command.set_help("Run <info>%command.invocation% --env=prod</info> (%command.name%)");

    assert_eq!(
        "Run <info>symfony console cache:clear --env=prod</info> (cache:clear)",
        command.get_processed_help()
    );
    Ok(())
}
