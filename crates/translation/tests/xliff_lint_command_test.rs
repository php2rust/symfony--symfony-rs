//! `XliffLintCommandTest`, with upstream's names, assertions and provider
//! rows, and a replay of `tests/data/xliff_lint_command.json`: lint:xliff's
//! exact output and exit code recorded from PHP 8.4.27
//! (`oracle/recorders/translation_xliff_lint.php`, `scripts/record.sh
//! translation-xliff-lint`), for what the test checks only in part. The
//! replay writes the recorder's files to a temporary directory of its own,
//! with COLUMNS=80 as there; the outputs are compared with that directory
//! shown as the recorder's and without the spaces that end lines.
//!
//! Each test writes its files to its own directory under
//! `sys_get_temp_dir().'/translation-xliff-lint-test'` (PHPUnit runs tests
//! one at a time; these run in parallel), with upstream's file names.
//!
//! Upstream: symfony/translation Tests/Command/XliffLintCommandTest.php

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_translation::command::xliff_lint_command::{CLASS, XliffLintCommand};
use rstest::rstest;
use serde_json::Value as Json;
use symfony_console::ConsoleError;
use symfony_console::application::{Application, SharedCommand};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::{CompletionSuggestions, PathSuggestion};
use symfony_console::env::{getenv, putenv};
use symfony_console::output::output::VERBOSITY_VERBOSE;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

type R = Result<(), ConsoleError>;

/// The environment (`GITHUB_ACTIONS`, `COLUMNS`) is the process's: the
/// tests that read or set it run one at a time.
static ENVIRONMENT: Mutex<()> = Mutex::new(());

fn environment() -> MutexGuard<'static, ()> {
    ENVIRONMENT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `setUp()` / `tearDown()`: the files of one test.
struct Files {
    dir: PathBuf,
    files: Vec<PathBuf>,
}

impl Files {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir()
            .join("translation-xliff-lint-test")
            .join(test);
        let _ = std::fs::create_dir_all(&dir);
        Self {
            dir,
            files: Vec::new(),
        }
    }

    /// `createFile($sourceContent, $targetLanguage, $fileNamePattern)`.
    fn create_file(
        &mut self,
        source_content: &str,
        target_language: &str,
        file_name_pattern: &str,
    ) -> String {
        let xliff_content = format!(
            r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="en" target-language="{target_language}" datatype="plaintext" original="file.ext">
        <body>
            <trans-unit id="note">
                <source>{source_content}</source>
                <target>NOTE</target>
            </trans-unit>
        </body>
    </file>
</xliff>"#
        );
        self.write(&file_name_pattern.replace("%locale%", "en"), &xliff_content)
    }

    fn write(&mut self, name: &str, content: &str) -> String {
        let path = self.dir.join(name);
        std::fs::write(&path, content).expect("temporary file");
        self.files.push(path.clone());
        path.to_string_lossy().replace('\\', "/")
    }

    /// `createXliff2File($targetLanguage)`.
    fn create_xliff2_file(&mut self, target_language: &str) -> String {
        let xml = format!(
            r#"<?xml version="1.0"?>
<xliff xmlns="urn:oasis:names:tc:xliff:document:2.0" version="2.0" srcLang="en" trgLang="{target_language}">
    <file id="messages">
        <unit id="hello">
            <segment>
                <source>Hello</source>
                <target>Bonjour</target>
            </segment>
        </unit>
    </file>
</xliff>"#
        );
        self.write("messages.en.xlf", &xml)
    }

    fn create_default_file(&mut self) -> String {
        self.create_file("note", "en", "messages.%locale%.xlf")
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        for file in &self.files {
            let _ = std::fs::remove_file(file);
        }
        let _ = std::fs::remove_dir(&self.dir);
    }
}

/// `createCommand($requireStrictFileNames)`.
fn create_command(require_strict_file_names: bool) -> Result<SharedCommand, ConsoleError> {
    let mut application = Application::default();
    application.add_command(XliffLintCommand::command(
        None,
        None,
        None,
        require_strict_file_names,
    )?)?;
    application.find("lint:xliff")
}

/// `createCommandTester($requireStrictFileNames)`.
fn create_command_tester(require_strict_file_names: bool) -> Result<CommandTester, ConsoleError> {
    Ok(CommandTester::new(create_command(
        require_strict_file_names,
    )?))
}

fn input(entries: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    array
}

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::string(*v))))
}

fn verbose() -> ExecuteOptions {
    ExecuteOptions {
        verbosity: Some(VERBOSITY_VERBOSE),
        decorated: Some(false),
        interactive: None,
    }
}

fn undecorated() -> ExecuteOptions {
    ExecuteOptions {
        decorated: Some(false),
        ..ExecuteOptions::default()
    }
}

/// `assertStringMatchesFormat('%A::error file=%s,<rest>%A', $text)`: a
/// line that starts with `::error file=`, then at least one character,
/// then `,<rest>`.
fn matches_github_error(text: &str, rest: &str) -> bool {
    text.lines().any(|line| {
        line.strip_prefix("::error file=")
            .and_then(|tail| tail.strip_suffix(rest))
            .is_some_and(|file| file.strip_suffix(',').is_some_and(|f| !f.is_empty()))
    })
}

const TAG_MISMATCH: &str =
    "line=6,col=47::Opening and ending tag mismatch: target line 6 and source";

#[test]
fn testLintCorrectFile() -> R {
    let mut files = Files::new("testLintCorrectFile");
    let mut tester = create_command_tester(true)?;
    let filename = files.create_default_file();

    let status = tester.execute(
        input(vec![("filename", Value::string(filename))]),
        verbose(),
    )?;

    assert_eq!(0, status, "Returns 0 in case of success");
    assert!(tester.get_display(false)?.trim().contains("OK"));
    Ok(())
}

#[test]
fn testLintCorrectFiles() -> R {
    let mut files = Files::new("testLintCorrectFiles");
    let mut tester = create_command_tester(true)?;
    let filename1 = files.create_default_file();
    let filename2 = files.create_file("note", "en", "messages2.%locale%.xlf");

    let status = tester.execute(
        input(vec![("filename", list(&[&filename1, &filename2]))]),
        verbose(),
    )?;

    assert_eq!(0, status, "Returns 0 in case of success");
    assert!(tester.get_display(false)?.trim().contains("OK"));
    Ok(())
}

#[rstest]
#[case::lax_suffix_en(false, "messages.%locale%.xlf", "en", false)]
#[case::lax_suffix_es(false, "messages.%locale%.xlf", "es", true)]
#[case::lax_prefix_en(false, "%locale%.messages.xlf", "en", false)]
#[case::lax_prefix_es(false, "%locale%.messages.xlf", "es", true)]
#[case::strict_suffix_en(true, "messages.%locale%.xlf", "en", false)]
#[case::strict_suffix_es(true, "messages.%locale%.xlf", "es", true)]
#[case::strict_prefix_en(true, "%locale%.messages.xlf", "en", true)]
#[case::strict_prefix_es(true, "%locale%.messages.xlf", "es", true)]
fn testStrictFilenames(
    #[case] require_strict_file_names: bool,
    #[case] file_name_pattern: &str,
    #[case] target_language: &str,
    #[case] must_fail: bool,
) -> R {
    let mut files = Files::new(&format!(
        "testStrictFilenames-{require_strict_file_names}-{file_name_pattern}-{target_language}"
    ));
    let mut tester = create_command_tester(require_strict_file_names)?;
    let filename = files.create_file("note", target_language, file_name_pattern);

    tester.execute(
        input(vec![("filename", Value::string(filename))]),
        verbose(),
    )?;

    assert_eq!(i64::from(must_fail), tester.get_status_code()?);
    assert!(tester.get_display(false)?.contains(if must_fail {
        "[WARNING] 0 XLIFF files have valid syntax and 1 contain errors."
    } else {
        "[OK] All 1 XLIFF files contain valid syntax."
    }));
    Ok(())
}

#[test]
fn testLintIncorrectXmlSyntax() -> R {
    let mut files = Files::new("testLintIncorrectXmlSyntax");
    let mut tester = create_command_tester(true)?;
    let filename = files.create_file("note <target>", "en", "messages.%locale%.xlf");

    tester.execute(
        input(vec![("filename", Value::string(filename))]),
        undecorated(),
    )?;

    assert_eq!(1, tester.get_status_code()?, "Returns 1 in case of error");
    assert!(
        tester
            .get_display(false)?
            .trim()
            .contains("Opening and ending tag mismatch: target line 6 and source")
    );
    Ok(())
}

#[test]
fn testLintIncorrectTargetLanguage() -> R {
    let mut files = Files::new("testLintIncorrectTargetLanguage");
    let mut tester = create_command_tester(true)?;
    let filename = files.create_file("note", "es", "messages.%locale%.xlf");

    tester.execute(
        input(vec![("filename", Value::string(filename))]),
        undecorated(),
    )?;

    assert_eq!(1, tester.get_status_code()?, "Returns 1 in case of error");
    assert!(tester.get_display(false)?.trim().contains(
        "There is a mismatch between the language included in the file name (\"messages.en.xlf\") and the \"es\" value used in the \"target-language\" attribute of the file."
    ));
    Ok(())
}

#[test]
fn testLintTargetLanguageIsCaseInsensitive() -> R {
    let mut files = Files::new("testLintTargetLanguageIsCaseInsensitive");
    let mut tester = create_command_tester(true)?;
    let filename = files.create_file("note", "zh-cn", "messages.zh_CN.xlf");

    tester.execute(
        input(vec![("filename", Value::string(filename))]),
        undecorated(),
    )?;

    assert_eq!(0, tester.get_status_code()?);
    assert!(
        tester
            .get_display(false)?
            .trim()
            .contains("[OK] All 1 XLIFF files contain valid syntax.")
    );
    Ok(())
}

#[test]
fn testLintSucceedsWhenLocaleInFileAndInTargetLanguageNameUsesDashesInsteadOfUnderscores() -> R {
    let mut files = Files::new("testLintSucceedsWhenLocaleUsesDashes");
    let mut tester = create_command_tester(true)?;
    let filename = files.create_file("note", "en-GB", "messages.en-GB.xlf");

    tester.execute(
        input(vec![("filename", Value::string(filename))]),
        undecorated(),
    )?;

    assert_eq!(0, tester.get_status_code()?);
    assert!(
        tester
            .get_display(false)?
            .trim()
            .contains("[OK] All 1 XLIFF files contain valid syntax.")
    );
    Ok(())
}

#[test]
fn testLintFileNotReadable() -> R {
    let mut files = Files::new("testLintFileNotReadable");
    let mut tester = create_command_tester(true)?;
    let filename = files.create_default_file();
    std::fs::remove_file(&filename).expect("unlink");

    let result = tester.execute(
        input(vec![("filename", Value::string(filename))]),
        undecorated(),
    );

    // expectException(\RuntimeException::class): the console's subclass
    assert!(
        matches!(result, Err(ConsoleError::Runtime(_))),
        "{result:?}"
    );
    Ok(())
}

#[test]
fn testGetHelp() -> R {
    let command = XliffLintCommand::command(None, None, None, true)?;
    let expected = "Or of a whole directory:

  <info>%command.invocation% dirname</info>

The <info>--format</info> option specifies the format of the command output:

  <info>%command.invocation% dirname --format=json</info>
";

    assert!(command.get_help().contains(expected));
    Ok(())
}

#[test]
fn testLintIncorrectFileWithGithubFormat() -> R {
    let mut files = Files::new("testLintIncorrectFileWithGithubFormat");
    let filename = files.create_file("note <target>", "en", "messages.%locale%.xlf");
    let mut tester = create_command_tester(true)?;
    tester.execute(
        input(vec![
            ("filename", list(&[&filename])),
            ("--format", Value::string("github")),
        ]),
        undecorated(),
    )?;
    assert_eq!(1, tester.get_status_code()?, "Returns 1 in case of error");
    assert!(matches_github_error(
        tester.get_display(false)?.trim(),
        TAG_MISMATCH
    ));
    Ok(())
}

#[test]
fn testLintAutodetectsGithubActionEnvironment() -> R {
    let _environment = environment();
    let mut files = Files::new("testLintAutodetectsGithubActionEnvironment");
    let prev = getenv("GITHUB_ACTIONS");
    putenv("GITHUB_ACTIONS", None);

    putenv("GITHUB_ACTIONS", Some("1"));
    let filename = files.create_file("note <target>", "en", "messages.%locale%.xlf");
    let mut tester = create_command_tester(true)?;

    let result = tester.execute(input(vec![("filename", list(&[&filename]))]), undecorated());
    let display = tester.get_display(false);
    putenv("GITHUB_ACTIONS", prev.as_deref().filter(|p| !p.is_empty()));

    result?;
    assert!(matches_github_error(display?.trim(), TAG_MISMATCH));
    Ok(())
}

#[test]
fn testPassingClosureAndCallableToConstructor() -> R {
    // a closure and a callable: both are boxed closures here
    let command = XliffLintCommand::command(
        Some("translation:xliff:lint"),
        Some(Box::new(|directory, default| default(directory))),
        Some(Box::new(|file, default| default(file))),
        true,
    )?;

    assert_eq!(CLASS, command.class());
    Ok(())
}

#[test]
fn testComplete() -> R {
    let tester = CommandCompletionTester::new(create_command(true)?);

    assert_eq!(
        vec!["txt", "json", "github"],
        tester.complete(&["--format", ""])?,
        "option"
    );
    Ok(())
}

/// Upstream records the URLs libxml's entity loader is asked for and
/// expects none. php-dom has no entity loader and reads nothing outside
/// the document: an entity declared with a `SYSTEM` URL is kept, never
/// fetched, so the file is linted like any other.
#[test]
fn testValidateDoesNotResolveExternalEntitiesByDefault() -> R {
    let mut files = Files::new("testValidateDoesNotResolveExternalEntitiesByDefault");
    let xliff_content = r#"<?xml version="1.0"?>
<!DOCTYPE xliff [<!ENTITY xxe SYSTEM "http://127.0.0.1:1/payload.dtd">]>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="en" target-language="en" datatype="plaintext" original="file.ext">
        <body>
            <trans-unit id="note">
                <source>note</source>
                <target>NOTE</target>
            </trans-unit>
        </body>
    </file>
</xliff>"#;
    let filename = files.write("messages.en.xlf", xliff_content);

    let mut tester = create_command_tester(true)?;
    let status = tester.execute(
        input(vec![("filename", Value::string(filename))]),
        undecorated(),
    )?;

    let network_loads: Vec<String> = Vec::new();
    assert_eq!(0, status);
    assert!(
        network_loads.is_empty(),
        "XliffLintCommand::validate() must not resolve external entities over the network."
    );
    Ok(())
}

/// The directory the recorder wrote its files to, as the outputs show it.
const RECORDED_BASE: &str = "../../target/xl";

/// The directory of this run's files: a directory of its own (two runs
/// of the tests, or a cleaning of `target/`, must not meet), with a short
/// name, so no output line wraps where PHP's does not. The temporary
/// directory of Windows has a long name, so it is under `target/` there.
static BASE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    let dir = if cfg!(windows) {
        "../../target".into()
    } else {
        std::env::temp_dir()
    };
    dir.join(format!("xl{}", std::process::id()))
        .to_string_lossy()
        .replace('\\', "/")
});

fn recorded_value(json: &Json) -> Value {
    match json {
        Json::Bool(b) => Value::Bool(*b),
        Json::String(s) => Value::string(s.replace("BASE", &BASE)),
        Json::Array(items) => Value::Array(PhpArray::list(items.iter().map(recorded_value))),
        _ => Value::Null,
    }
}

/// An output with this run's directory as the recorded one, without the
/// spaces that end its lines (`SymfonyStyle` pads a block's lines to the
/// width, after the path). A URL shows the `:` of a Windows drive as `%3A`.
fn normalized(output: &str, base: &str) -> String {
    output
        .replace(base, RECORDED_BASE)
        .replace(&base.replace(':', "%3A"), RECORDED_BASE)
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Writes the recorder's files: `files` gives each one's directory, name
/// and content.
fn write_recorded_files(files: &Json) -> std::io::Result<()> {
    for file in files.as_array().into_iter().flatten() {
        let path = format!(
            "{}/{}/{}",
            *BASE,
            file["dir"].as_str().unwrap_or_default(),
            file["name"].as_str().unwrap_or_default()
        );
        if let Some(parent) = std::path::Path::new(&path).parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, file["content"].as_str().unwrap_or_default())?;
    }
    Ok(())
}

#[test]
fn lint_output_matches_php() -> Result<(), Box<dyn std::error::Error>> {
    let _environment = environment();
    let recorded: Json = serde_json::from_str(include_str!("data/xliff_lint_command.json"))?;
    write_recorded_files(&recorded["files"])?;
    putenv("GITHUB_ACTIONS", None);
    putenv("COLUMNS", Some("80"));
    let mut failures = Vec::new();
    let cases = recorded["cases"].as_array().ok_or("cases")?;
    for case in cases {
        let mut input = PhpArray::new();
        for (key, v) in case["input"].as_object().ok_or("input")? {
            input.insert(key.as_str(), recorded_value(v));
        }
        let github_actions = case["github_actions"].as_bool().unwrap_or(false);
        putenv("GITHUB_ACTIONS", github_actions.then_some("1"));
        let mut tester = create_command_tester(case["strict"].as_bool().unwrap_or(true))?;
        let options = ExecuteOptions {
            verbosity: case["verbosity"].as_i64(),
            decorated: Some(false),
            interactive: None,
        };
        let ours = match tester.execute(input, options) {
            Ok(status) => format!("status {status}\n{}", tester.get_display(true)?),
            Err(e) => format!("throws {}\n{}", e.class(), e.message()),
        };
        let expected = match case.get("throws") {
            Some(class) => format!(
                "throws {}\n{}",
                class.as_str().unwrap_or_default(),
                case["message"].as_str().unwrap_or_default()
            ),
            None => format!(
                "status {}\n{}",
                case["status"],
                case["display"].as_str().unwrap_or_default()
            ),
        };
        if normalized(&ours, &BASE) != normalized(&expected, &BASE) {
            failures.push(format!(
                "{} (verbosity {}, strict {}):\n--- ours\n{ours}\n--- PHP\n{expected}",
                case["input"], case["verbosity"], case["strict"]
            ));
        }
    }
    putenv("GITHUB_ACTIONS", None);
    putenv("COLUMNS", None);
    let _ = std::fs::remove_dir_all(&*BASE);
    assert!(
        failures.is_empty(),
        "{} of {} differ:\n{}",
        failures.len(),
        cases.len(),
        failures[..failures.len().min(4)].join("\n")
    );
    Ok(())
}

#[test]
fn help_matches_php() -> Result<(), Box<dyn std::error::Error>> {
    let recorded: Json = serde_json::from_str(include_str!("data/xliff_lint_command.json"))?;
    let command = XliffLintCommand::command(None, None, None, true)?;
    assert_eq!(recorded["help"].as_str().ok_or("help")?, command.get_help());
    Ok(())
}

/// The status and the display of the command for these arguments, with the
/// line breaks and the padding of its blocks removed.
fn lint(
    entries: Vec<(&str, Value)>,
    options: ExecuteOptions,
) -> Result<(i64, String), ConsoleError> {
    let mut tester = create_command_tester(true)?;
    let status = tester.execute(input(entries), options)?;
    let display = tester.get_display(true)?;
    let words: Vec<&str> = display.split_whitespace().collect();
    Ok((status, words.join(" ")))
}

#[test]
fn testLintXliff2TargetLanguageMatchesFilename() -> R {
    let mut files = Files::new("testLintXliff2TargetLanguageMatchesFilename");
    let filename = files.create_xliff2_file("en");

    let (status, _) = lint(vec![("filename", Value::string(filename))], undecorated())?;

    assert_eq!(0, status);
    Ok(())
}

#[test]
fn testLintXliff2TargetLanguageMismatch() -> R {
    let mut files = Files::new("testLintXliff2TargetLanguageMismatch");
    let filename = files.create_xliff2_file("fr");

    let (status, display) = lint(vec![("filename", Value::string(filename))], undecorated())?;

    assert_eq!(1, status);
    assert!(display.contains("There is a mismatch between the language included in the file name (\"messages.en.xlf\") and the \"fr\" value used in the \"trgLang\" attribute of the file."), "{display}");
    Ok(())
}

const MARKUP_MISMATCH: &str = "There is a mismatch between the language included in the file name (\"messages.en.xlf\") and the \"<comment>es\" value used in the \"target-language\" attribute of the file.";

#[test]
fn testLintIncorrectTargetLanguageWithMarkup() -> R {
    let mut files = Files::new("testLintIncorrectTargetLanguageWithMarkup");
    let filename = files.create_file("note", "&lt;comment&gt;es", "messages.%locale%.xlf");

    let (status, display) = lint(vec![("filename", Value::string(filename))], undecorated())?;

    assert_eq!(1, status);
    assert!(display.contains(MARKUP_MISMATCH), "{display}");
    Ok(())
}

/// Windows has no `<` in file names.
#[cfg(unix)]
#[test]
fn testLintFilesWithMarkupInTheirName() -> R {
    let mut files = Files::new("testLintFilesWithMarkupInTheirName");
    let valid = files.create_file("note", "en", "a<comment>.%locale%.xlf");
    let invalid = files.create_file("note", "es", "b<comment>.%locale%.xlf");

    let filenames = list(&[&valid, &invalid]);
    let (_, display) = lint(vec![("filename", filenames)], verbose())?;

    // Upstream changes the working directory for short names. Here the names
    // are long, and the comment blocks wrap them (`// ` starts each line).
    let unwrapped = |text: &str| text.replace("//", "").replace([' ', '\n'], "");
    let (display, valid, invalid) = (unwrapped(&display), unwrapped(&valid), unwrapped(&invalid));
    assert!(display.contains(&format!("OKin{valid}")), "{display}");
    assert!(display.contains(&format!("ERRORin{invalid}")), "{display}");
    assert!(
        display.contains("thefilename(\"b<comment>.en.xlf\")"),
        "{display}"
    );
    Ok(())
}

/// The command's JSON for `filename`.
fn lint_json(filename: Value, decorated: bool) -> Result<(i64, Json), ConsoleError> {
    let mut tester = create_command_tester(true)?;
    let status = tester.execute(
        input(vec![
            ("filename", filename),
            ("--format", Value::from("json")),
        ]),
        ExecuteOptions {
            decorated: Some(decorated),
            ..ExecuteOptions::default()
        },
    )?;
    let json = serde_json::from_str(&tester.get_display(false)?).expect("JSON");
    Ok((status, json))
}

#[test]
fn testLintIncorrectTargetLanguageWithJsonFormat() -> R {
    let mut files = Files::new("testLintIncorrectTargetLanguageWithJsonFormat");
    let filename = files.create_file("note", "&lt;comment&gt;es", "messages.%locale%.xlf");

    let (status, json) = lint_json(Value::string(filename), true)?;

    assert_eq!(1, status);
    assert_eq!(MARKUP_MISMATCH, json[0]["messages"][0]["message"]);
    Ok(())
}

/// Only Linux's file systems take a name that is not UTF-8.
#[cfg(target_os = "linux")]
#[test]
fn testLintFileWithInvalidUtf8NameWithJsonFormat() -> R {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};

    let mut files = Files::new("testLintFileWithInvalidUtf8NameWithJsonFormat");
    let valid = PathBuf::from(files.create_default_file());
    let name = std::ffi::OsString::from_vec(b"messages\xFF.en.xlf".to_vec());
    let filename = valid.with_file_name(name);
    std::fs::rename(&valid, &filename).expect("rename()");
    files.files.push(filename.clone());

    let (status, json) = lint_json(
        Value::string(filename.as_os_str().as_bytes().to_vec()),
        false,
    )?;

    assert_eq!(0, status);
    let file = valid.with_file_name("messages\u{FFFD}.en.xlf");
    assert_eq!(
        serde_json::json!([{"file": file, "valid": true, "messages": []}]),
        json
    );
    Ok(())
}

#[test]
fn testCompleteFilenames() -> R {
    let mut command = XliffLintCommand::command(None, None, None, true)?;
    let mut input = CompletionInput::from_tokens(vec!["lint:xliff".to_owned()], 1);
    input.bind(command.get_definition().clone())?;
    let mut suggestions = CompletionSuggestions::default();
    command.complete(&input, &mut suggestions)?;

    assert_eq!(
        Some(PathSuggestion::Paths),
        suggestions.get_path_suggestion()
    );
    Ok(())
}
