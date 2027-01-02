//! XliffUpdateSourcesCommandTest.php at symfony/translation v8.2.3. Names
//! and assertions are PHPUnit's; each test has its own directory, and the
//! output is as wide as upstream sets it with `COLUMNS`.
//!
//! Upstream: symfony/translation Tests/Command/XliffUpdateSourcesCommandTest.php

use std::path::{Path, PathBuf};
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_translation::XliffFileLoader;
use php2rs_rustfony_translation::command::xliff_update_sources_command::XliffUpdateSourcesCommand;
use php2rs_rustfony_translation::dumper::XliffFileDumper;
use php2rs_rustfony_translation::reader::TranslationReader;
use php2rs_rustfony_translation::writer::TranslationWriter;
use rstest::rstest;
use symfony_console::ConsoleError;
use symfony_console::application::Application;
use symfony_console::command::command::Command;
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::{CompletionSuggestions, PathSuggestion};
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use crate::common::TmpDir;

type R = Result<(), ConsoleError>;

/// `Command::INVALID`.
const INVALID: i64 = 2;

const NAME: &str = "translation:update-xliff-sources";

/// `setUp()` / `tearDown()`: the application's directory of one test.
struct App(TmpDir);

impl App {
    fn new() -> Self {
        let app = Self(TmpDir::new("translation-xliff-update-source-test"));
        app.mkdir("translations");
        app
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.0.join(name)
    }

    fn mkdir(&self, name: &str) -> String {
        let path = self.path(name);
        std::fs::create_dir_all(&path).expect("mkdir()");
        path.to_string_lossy().into_owned()
    }

    /// `createFile($content, $filename, $directory)`.
    fn create_file(&self, content: &str, filename: &str, directory: &str) -> PathBuf {
        let path = self.path(directory).join(filename);
        std::fs::write(&path, content).expect("file_put_contents()");
        path
    }

    /// `createCommand($additionalTransPaths, $enabledLocales)`.
    fn create_command(
        &self,
        additional_trans_paths: &[&str],
        enabled_locales: &[&str],
    ) -> Result<Command, ConsoleError> {
        let mut reader = TranslationReader::new();
        reader.add_loader("xlf", Arc::new(XliffFileLoader::default()));
        let mut writer = TranslationWriter::new();
        writer.add_dumper("xlf", Arc::new(XliffFileDumper::default()));
        let mut paths = strings(additional_trans_paths);
        paths.push(self.path("translations").to_string_lossy().into_owned());

        XliffUpdateSourcesCommand::command(
            Arc::new(writer),
            Arc::new(reader),
            "en",
            paths,
            strings(enabled_locales),
        )
    }
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(
        values.iter().map(|value| Value::from(*value)),
    ))
}

/// The status and the display of the command run with `$input`.
fn execute(command: Command, input: &[(&str, Value)]) -> Result<(i64, String), ConsoleError> {
    let mut application = Application::default();
    application.add_command(command)?;
    let mut tester = CommandTester::new(application.find(NAME)?);
    let input = input
        .iter()
        .map(|(key, value)| (Key::from(*key), value.clone()))
        .collect();
    let status = tester.execute(input, ExecuteOptions::default())?;
    // a line of a block can be wrapped
    let display = tester
        .get_display(true)?
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    Ok((status, display))
}

/// `createXliff1($locale, 'hello', $source, 'Hello there')`.
fn create_xliff1(locale: &str, source: &str, target: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<xliff xmlns="urn:oasis:names:tc:xliff:document:1.2" version="1.2">
  <file source-language="en" target-language="{locale}" datatype="plaintext" original="file.ext">
    <header>
      <tool tool-id="symfony" tool-name="Symfony"/>
    </header>
    <body>
      <trans-unit id="some-id" resname="hello">
        <source>{source}</source>
        <target>{target}</target>
      </trans-unit>
    </body>
  </file>
</xliff>
"#
    )
}

/// `createXliff2($locale, 'hello', $source, $target)`.
fn create_xliff2(locale: &str, source: &str, target: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<xliff xmlns="urn:oasis:names:tc:xliff:document:2.0" version="2.0" srcLang="en" trgLang="{locale}">
  <file id="messages.{locale}">
    <unit id="some-id" name="hello">
      <segment>
        <source>{source}</source>
        <target>{target}</target>
      </segment>
    </unit>
  </file>
</xliff>
"#
    )
}

fn assert_file_contains_source(expected_source: &str, file: &Path) {
    let content = std::fs::read_to_string(file).expect("file_get_contents()");
    assert!(
        content.contains(&format!("<source>{expected_source}</source>")),
        "{content}"
    );
}

#[test]
fn testCommandUpdatesXliff1Files() -> R {
    let app = App::new();
    let en = app.create_file(
        &create_xliff1("en", "hello", "Hello there"),
        "messages.en.xlf",
        "translations",
    );
    let fr = app.create_file(
        &create_xliff1("fr", "hello", "Bonjour !"),
        "messages.fr.xlf",
        "translations",
    );

    let (status, _) = execute(app.create_command(&[], &["en", "fr"])?, &[])?;

    assert_eq!(0, status);
    // All locales should be updated
    assert_file_contains_source("Hello there", &en);
    assert_file_contains_source("Hello there", &fr);
    Ok(())
}

#[test]
fn testCommandUpdatesXliff2Files() -> R {
    let app = App::new();
    let en = app.create_file(
        &create_xliff2("en", "hello", "Hello there"),
        "messages.en.xlf",
        "translations",
    );
    let fr = app.create_file(
        &create_xliff2("fr", "hello", "Bonjour !"),
        "messages.fr.xlf",
        "translations",
    );

    let (status, _) = execute(
        app.create_command(&[], &["en", "fr"])?,
        &[("--format", Value::from("xlf20"))],
    )?;

    assert_eq!(0, status);
    // All locales should be updated
    assert_file_contains_source("Hello there", &en);
    assert_file_contains_source("Hello there", &fr);
    Ok(())
}

#[test]
fn testCommandUpdatesOnlyProvidedLocales() -> R {
    let app = App::new();
    let en = app.create_file(
        &create_xliff1("en", "hello", "Hello there"),
        "messages.en.xlf",
        "translations",
    );
    let fr = app.create_file(
        &create_xliff1("fr", "hello", "Bonjour !"),
        "messages.fr.xlf",
        "translations",
    );

    let (status, _) = execute(
        app.create_command(&[], &["en", "fr"])?,
        &[("--locales", list(&["fr"]))],
    )?;

    assert_eq!(0, status);
    // Default locale shouldn't be updated
    assert_file_contains_source("hello", &en);
    // Locale fr should be updated
    assert_file_contains_source("Hello there", &fr);
    Ok(())
}

#[test]
fn testCommandDoesNotRewriteFilesWhenSourcesAreUpToDate() -> R {
    let app = App::new();
    let original = create_xliff1("en", "Hello there", "Hello there");
    let en = app.create_file(&original, "messages.en.xlf", "translations");

    let (status, display) = execute(app.create_command(&[], &["en"])?, &[])?;

    assert_eq!(0, status);
    assert!(display.contains("already up-to-date"), "{display}");
    assert_eq!(original, std::fs::read_to_string(en).unwrap());
    Ok(())
}

#[test]
fn testCommandUpdatesAllAvailablePathsByDefault() -> R {
    let app = App::new();
    let other_path = app.mkdir("other");
    let original = create_xliff1("en", "hello", "Hello there");
    let in_default_dir = app.create_file(&original, "messages.en.xlf", "translations");
    let in_other_dir = app.create_file(&original, "messages.en.xlf", "other");

    let (status, _) = execute(app.create_command(&[&other_path], &["en"])?, &[])?;

    assert_eq!(0, status);
    assert_file_contains_source("Hello there", &in_default_dir);
    assert_file_contains_source("Hello there", &in_other_dir);
    Ok(())
}

#[test]
fn testCommandUpdatesOnlyProvidedPaths() -> R {
    let app = App::new();
    let foo_dir = app.mkdir("foo");
    let original = create_xliff1("en", "hello", "Hello there");
    let in_foo_dir = app.create_file(&original, "messages.en.xlf", "foo");
    let in_default_dir = app.create_file(&original, "messages.en.xlf", "translations");

    let (status, _) = execute(
        app.create_command(&[], &["en"])?,
        &[("paths", list(&[&foo_dir]))],
    )?;

    assert_eq!(0, status);
    assert_file_contains_source("Hello there", &in_foo_dir);
    assert_eq!(original, std::fs::read_to_string(in_default_dir).unwrap());
    Ok(())
}

#[test]
fn testCommandUpdatesAllDomainsByDefault() -> R {
    let app = App::new();
    let original = create_xliff1("en", "hello", "Hello there");
    let messages = app.create_file(&original, "messages.en.xlf", "translations");
    let others = app.create_file(&original, "others.en.xlf", "translations");

    let (status, _) = execute(
        app.create_command(&[], &[])?,
        &[("--locales", list(&["en"]))],
    )?;

    assert_eq!(0, status);
    // All files should be updated
    assert_file_contains_source("Hello there", &messages);
    assert_file_contains_source("Hello there", &others);
    Ok(())
}

#[test]
fn testCommandOnlyUpdatesProvidedDomains() -> R {
    let app = App::new();
    let original = create_xliff1("en", "hello", "Hello there");
    let messages = app.create_file(&original, "messages.en.xlf", "translations");
    let others = app.create_file(&original, "others.en.xlf", "translations");

    let (status, _) = execute(
        app.create_command(&[], &[])?,
        &[
            ("--locales", list(&["en"])),
            ("--domains", list(&["others"])),
        ],
    )?;

    assert_eq!(0, status);
    // messages.en.xlf shouldn't be updated
    assert_file_contains_source("hello", &messages);
    // others.en.xlf should be updated
    assert_file_contains_source("Hello there", &others);
    Ok(())
}

/// A command with a writer and a reader that are not used.
fn stubbed(trans_paths: &[&str]) -> Result<Command, ConsoleError> {
    XliffUpdateSourcesCommand::command(
        Arc::new(TranslationWriter::new()),
        Arc::new(TranslationReader::new()),
        "en",
        strings(trans_paths),
        Vec::new(),
    )
}

#[test]
fn testCommandFailsIfFormatIsNotSupported() -> R {
    let (status, display) = execute(stubbed(&[])?, &[("--format", Value::from("unknown"))])?;

    assert_eq!(INVALID, status);
    assert!(display.contains("Unknown format \"unknown\"."), "{display}");
    Ok(())
}

#[test]
fn testCommandFailsIfNoTranslationPathIsAvailable() -> R {
    let (status, display) = execute(stubbed(&[])?, &[("--locales", list(&["en"]))])?;

    assert_eq!(INVALID, status);
    assert!(
        display.contains(
            "No paths specified in arguments, and no default paths provided to the command."
        ),
        "{display}"
    );
    Ok(())
}

#[test]
fn testCommandFailsIfNoLocaleProvidedAndNoEnabledLocalesAreAvailable() -> R {
    let (status, display) = execute(stubbed(&["some/path"])?, &[])?;

    assert!(
        display.contains(
            "No locales provided in --locales options and no defaults provided to the command."
        ),
        "{display}"
    );
    assert_eq!(INVALID, status);
    Ok(())
}

#[rstest]
#[case::locales(&["--locales"], &["en", "fr", "it"])]
#[case::domains(
    &["--locales", "fr", "--locales", "it", "--domains"],
    &["messages", "validators"]
)]
fn testComplete(#[case] input: &[&str], #[case] expected_suggestions: &[&str]) -> R {
    let app = App::new();
    for (locale, domains) in [
        ("en", &["messages", "others"][..]),
        ("fr", &["messages"]),
        ("it", &["validators"]),
    ] {
        for domain in domains {
            app.create_file(
                &create_xliff1(locale, "foo", "bar"),
                &format!("{domain}.{locale}.xlf"),
                "translations",
            );
        }
    }

    let mut application = Application::default();
    application.add_command(app.create_command(&[], &["en", "fr", "it"])?)?;

    let tester = CommandCompletionTester::new(application.get(NAME)?);
    assert_eq!(expected_suggestions, tester.complete(input)?.as_slice());
    Ok(())
}

#[test]
fn testCompletePaths() -> R {
    let app = App::new();
    let mut command = app.create_command(&[], &[])?;
    let mut input = CompletionInput::from_tokens(vec![NAME.to_owned()], 1);
    input.bind(command.get_definition().clone())?;
    let mut suggestions = CompletionSuggestions::default();
    command.complete(&input, &mut suggestions)?;

    assert_eq!(
        Some(PathSuggestion::Directories),
        suggestions.get_path_suggestion()
    );
    Ok(())
}

#[test]
fn testCommandUpdatesIntlIcuFiles() -> R {
    let app = App::new();
    let en = app.create_file(
        &create_xliff1("en", "hello", "Hello {name}"),
        "messages+intl-icu.en.xlf",
        "translations",
    );
    let fr = app.create_file(
        &create_xliff1("fr", "hello", "Bonjour {name}"),
        "messages+intl-icu.fr.xlf",
        "translations",
    );

    let (status, _) = execute(app.create_command(&[], &["en", "fr"])?, &[])?;

    assert_eq!(0, status);
    assert_file_contains_source("Hello {name}", &en);
    assert_file_contains_source("Hello {name}", &fr);

    let (_, display) = execute(app.create_command(&[], &["en", "fr"])?, &[])?;

    assert!(display.contains("already up-to-date"), "{display}");
    Ok(())
}

/// `<trans-unit>` with a target that may not be translated yet.
fn unit(id: &str, source: &str, target: &str, state: &str) -> String {
    format!(
        r#"<trans-unit id="{id}" resname="{id}"><source>{source}</source><target{state}>{target}</target></trans-unit></body>"#
    )
}

#[rstest]
#[case("messages")]
#[case("messages+intl-icu")]
fn testCommandKeepsUntranslatedMessages(#[case] domain: &str) -> R {
    const NEEDS_TRANSLATION: &str = r#" state="needs-translation""#;
    let app = App::new();
    app.create_file(
        &create_xliff1("en", "hello", "Hello there")
            .replace("</body>", &unit("copied", "New", "New", "")),
        &format!("{domain}.en.xlf"),
        "translations",
    );

    let mut fr_content = create_xliff1("fr", "hello", "Bonjour !");
    for (id, source, target) in [("copied", "Old", "Old"), ("unknown", "Unknown", "unknown")] {
        fr_content = fr_content.replace("</body>", &unit(id, source, target, NEEDS_TRANSLATION));
    }
    let fr = app.create_file(&fr_content, &format!("{domain}.fr.xlf"), "translations");

    let (status, _) = execute(app.create_command(&[], &["en", "fr"])?, &[])?;

    assert_eq!(0, status);
    assert_file_contains_source("Hello there", &fr);

    // a copy of the source follows it, else it would be taken for a translation
    assert_file_contains_source("New", &fr);
    let content = std::fs::read_to_string(&fr).expect("file_get_contents()");
    assert!(
        content.contains(r#"<target state="needs-translation">New</target>"#),
        "{content}"
    );

    assert_file_contains_source("Unknown", &fr);
    assert!(
        content.contains(r#"<target state="needs-translation">unknown</target>"#),
        "{content}"
    );
    Ok(())
}

#[test]
fn testCommandDoesNotWriteTheUntranslatedMessagesOfOtherDomains() -> R {
    let app = App::new();
    app.create_file(
        &create_xliff1("en", "hello", "Hello there"),
        "messages.en.xlf",
        "translations",
    );
    let other = create_xliff1("en", "bye", "bye")
        .replace(r#"resname="hello""#, r#"resname="bye""#)
        .replace("<target>", r#"<target state="needs-translation">"#);
    let other_file = app.create_file(&other, "other.en.xlf", "translations");

    let (status, _) = execute(
        app.create_command(&[], &["en"])?,
        &[("--domains", list(&["messages"]))],
    )?;

    assert_eq!(0, status);
    assert_eq!(
        other,
        std::fs::read_to_string(other_file).expect("file_get_contents()")
    );
    Ok(())
}
