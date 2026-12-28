//! Port of Symfony\Component\Translation\Command\XliffLintCommand.php:
//! `lint:xliff`.
//!
//! Behind the `console` feature. A document is parsed and validated with
//! php-dom (PLAN.md decision 9), which returns libxml's errors with each
//! load and validation instead of keeping them in a buffer: upstream reads
//! that buffer after the schema validation, so it holds the parse errors
//! first, then the validation's. A document that does not parse is an
//! empty `DOMDocument` to upstream, and validating it adds libxml's
//! "The document has no document element." (line -1, column 0, as
//! recorded). A document php-dom refuses (decision 14) is a
//! `RuntimeException` with the refusal's text.
//!
//! Directories are walked as `lint:yaml` walks them
//! ([`symfony_yaml::command::lint_command::walk`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Command/XliffLintCommand.php

use std::io::Read;

use php2rs_compatibility_tools::dom::{
    Document, LoadError, LoadOptions, libxml_use_internal_errors, load_xml,
};
use php2rs_compatibility_tools::regex::{Pcre, preg_quote};
use php2rs_compatibility_tools::value::json::{
    JSON_INVALID_UTF8_SUBSTITUTE, JSON_PRETTY_PRINT, JSON_UNESCAPED_SLASHES, encode,
};
use php2rs_compatibility_tools::value::path::basename;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::ci::github_action_reporter::GithubActionReporter;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::IS_ARRAY;
use symfony_console::input::input_option::{Shortcut, VALUE_REQUIRED};
use symfony_console::output::output::{OUTPUT_RAW, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;
pub use symfony_yaml::command::lint_command::{
    DirectoryIteratorProvider, DirectoryWalk, IsReadableProvider,
};
use symfony_yaml::command::lint_command::{extension, is_readable, local, walk};

use crate::util::xliff_utils::XliffUtils;

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// The class name.
pub const CLASS: &str = "Symfony\\Component\\Translation\\Command\\XliffLintCommand";

const FORMATS: [&str; 3] = ["txt", "json", "github"];

/// The message libxml gives for the schema validation of an empty
/// document.
const NO_DOCUMENT_ELEMENT: &str = "The document has no document element.";

/// One error of a file: `['line' => ..., 'column' => ..., 'message' => ...]`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct XmlMessage {
    line: i64,
    column: i64,
    message: String,
}

/// One file's result: `validate()`'s array.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FileInfo {
    file: Option<String>,
    /// `None` for an empty content, which has no `messages` key.
    messages: Option<Vec<XmlMessage>>,
}

impl FileInfo {
    fn is_valid(&self) -> bool {
        self.messages.as_ref().is_none_or(Vec::is_empty)
    }
}

/// `XliffLintCommand`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's $displayCorrectFiles and $requireStrictFileNames"
)]
pub struct XliffLintCommand {
    format: Option<String>,
    display_correct_files: bool,
    directory_iterator_provider: Option<DirectoryIteratorProvider>,
    is_readable_provider: Option<IsReadableProvider>,
    require_strict_file_names: bool,
}

impl XliffLintCommand {
    /// `new XliffLintCommand($name, $directoryIteratorProvider,
    /// $isReadableProvider, $requireStrictFileNames)`.
    pub fn command(
        name: Option<&str>,
        directory_iterator_provider: Option<DirectoryIteratorProvider>,
        is_readable_provider: Option<IsReadableProvider>,
        require_strict_file_names: bool,
    ) -> Result<Command> {
        Command::with_handler(
            Self::new(
                directory_iterator_provider,
                is_readable_provider,
                require_strict_file_names,
            ),
            name,
        )
    }

    /// The handler of [`Self::command`], for a subclass's handler that
    /// delegates to it (`FrameworkBundle`'s `XliffLintCommand`).
    #[must_use]
    pub fn new(
        directory_iterator_provider: Option<DirectoryIteratorProvider>,
        is_readable_provider: Option<IsReadableProvider>,
        require_strict_file_names: bool,
    ) -> Self {
        Self {
            format: None,
            display_correct_files: false,
            directory_iterator_provider,
            is_readable_provider,
            require_strict_file_names,
        }
    }

    /// `validate($content, $file)`.
    fn validate(&self, content: &[u8], file: Option<&str>) -> Result<FileInfo> {
        // '' === trim($content)
        // Avoid: Warning DOMDocument::loadXML(): Empty string supplied as input
        if content.iter().all(|b| b" \t\n\r\0\x0B".contains(b)) {
            return Ok(FileInfo {
                file: file.map(str::to_owned),
                messages: None,
            });
        }

        let internal = libxml_use_internal_errors(Some(true));
        let result = self.validate_document(content, file);
        libxml_use_internal_errors(Some(internal));
        result.map(|messages| FileInfo {
            file: file.map(str::to_owned),
            messages: Some(messages),
        })
    }

    /// The errors of `validate()`, between its libxml calls.
    fn validate_document(&self, content: &[u8], file: Option<&str>) -> Result<Vec<XmlMessage>> {
        let loaded = match load_xml(content, LoadOptions::default()) {
            Ok(loaded) => loaded,
            Err(LoadError::Empty) => {
                return Err(other("ValueError", LoadError::EMPTY_MESSAGE));
            }
            Err(LoadError::Refused(refusal)) => {
                return Err(ConsoleError::Runtime(refusal.to_string()));
            }
        };
        let mut errors = Vec::new();

        if let Some(file) = file
            && let Some((attribute, target_language)) = loaded
                .document
                .as_ref()
                .and_then(get_target_language_from_file)
        {
            let expected = self.expected_filename_pattern(&target_language)?;
            let name = basename(file.as_bytes()).to_vec();
            let matched = expected
                .is_match(&name)
                .map_err(|e| ConsoleError::Runtime(e.0))?;
            if !matched {
                errors.push(XmlMessage {
                    line: -1,
                    column: -1,
                    message: format!(
                        "There is a mismatch between the language included in the file name (\"{}\") and the \"{target_language}\" value used in the \"{attribute}\" attribute of the file.",
                        String::from_utf8_lossy(&name)
                    ),
                });
            }
        }

        // XliffUtils::validateSchema($document): libxml's buffer, with the
        // load's errors first
        let mut xml_errors: Vec<XmlMessage> = loaded
            .errors
            .iter()
            .map(|e| XmlMessage {
                line: i64::from(e.line),
                column: i64::from(e.column),
                message: e.message.clone(),
            })
            .collect();
        match &loaded.document {
            Some(document) => match XliffUtils::validate_schema(document) {
                Ok(Ok(validation)) => {
                    if validation.is_empty() {
                        // a valid document: validateSchema() returns []
                        xml_errors.clear();
                    }
                    xml_errors.extend(validation.into_iter().map(|e| XmlMessage {
                        line: i64::from(e.line),
                        column: i64::from(e.column),
                        message: e.message,
                    }));
                }
                Ok(Err(refusal)) => return Err(ConsoleError::Runtime(refusal.to_string())),
                Err(e) => {
                    return Err(other(
                        e.class().name(),
                        &String::from_utf8_lossy(e.get_message()),
                    ));
                }
            },
            None => xml_errors.push(XmlMessage {
                line: -1,
                column: 0,
                message: NO_DOCUMENT_ELEMENT.to_owned(),
            }),
        }
        errors.extend(xml_errors);

        Ok(errors)
    }

    /// The `$expectedFilenamePattern` for a `target-language`.
    fn expected_filename_pattern(&self, target_language: &str) -> Result<Pcre> {
        let quote =
            |s: &str| String::from_utf8_lossy(&preg_quote(s.as_bytes(), Some(b'/'))).into_owned();
        let normalized_locale_pattern = format!(
            "({}|{})",
            quote(target_language),
            quote(&target_language.replace('-', "_"))
        );
        // strict file names require translation files to be named '____.locale.xlf'
        // otherwise, both '____.locale.xlf' and 'locale.____.xlf' are allowed
        // also, the regexp matching must be case-insensitive, as defined for 'target-language' values
        // http://docs.oasis-open.org/xliff/v1.2/os/xliff-core.html#target-language
        let pattern = if self.require_strict_file_names {
            format!("/^.*\\.(?i:{normalized_locale_pattern})\\.(?:xlf|xliff)/")
        } else {
            format!(
                "/^(?:.*\\.(?i:{normalized_locale_pattern})|(?i:{normalized_locale_pattern})\\..*)\\.(?:xlf|xliff)/"
            )
        };
        Pcre::new(pattern.as_bytes()).map_err(|e| ConsoleError::Runtime(format!("{e:?}")))
    }

    /// `display($io, $files)`.
    fn display(&self, io: &mut SymfonyStyle<'_>, files: &[FileInfo]) -> Result<i64> {
        match self.format.as_deref() {
            Some("txt") => self.display_txt(io, files, false),
            Some("json") => display_json(io, files),
            Some("github") => self.display_txt(io, files, true),
            _ => Err(other(
                "Symfony\\Component\\Translation\\Exception\\InvalidArgumentException",
                &format!("Supported formats are \"{}\".", FORMATS.join("\", \"")),
            )),
        }
    }

    /// `displayTxt($io, $filesInfo, $errorAsGithubAnnotations)`.
    fn display_txt(
        &self,
        io: &mut SymfonyStyle<'_>,
        files_info: &[FileInfo],
        error_as_github_annotations: bool,
    ) -> Result<i64> {
        let count_files = files_info.len();
        let mut errored_files = 0;

        for info in files_info {
            let in_file = match info.file.as_deref() {
                Some(file) if !file.is_empty() && file != "0" => {
                    format!(" in {}", OutputFormatter::escape(file))
                }
                _ => String::new(),
            };
            if info.is_valid() {
                if self.display_correct_files {
                    io.comment(&[&format!("<info>OK</info>{in_file}")])?;
                }
                continue;
            }
            errored_files += 1;
            io.text(&[&format!("<error> ERROR </error>{in_file}")])?;
            let mut elements = Vec::new();
            for error in info.messages.iter().flatten() {
                // general document errors have a '-1' line number
                let line = (error.line != -1).then_some(error.line);

                if error_as_github_annotations {
                    GithubActionReporter::new(io).error(
                        &error.message,
                        info.file.as_deref(),
                        line,
                        line.map(|_| error.column),
                    )?;
                }

                elements.push(OutputFormatter::escape(&match line {
                    None => error.message.clone(),
                    Some(line) => {
                        format!("Line {line}, Column {}: {}", error.column, error.message)
                    }
                }));
            }
            io.listing(&elements.iter().map(String::as_str).collect::<Vec<_>>())?;
        }

        if errored_files == 0 {
            io.success(&[&format!(
                "All {count_files} XLIFF files contain valid syntax."
            )])?;
        } else {
            io.warning(&[&format!(
                "{} XLIFF files have valid syntax and {errored_files} contain errors.",
                count_files - errored_files
            )])?;
        }

        Ok(i64::from(errored_files > 0))
    }

    /// `getFiles($fileOrDirectory)`.
    fn get_files(&self, file_or_directory: &PhpString) -> Result<Vec<PhpString>> {
        if local(file_or_directory).is_file() {
            return Ok(vec![file_or_directory.clone()]);
        }
        let files = match &self.directory_iterator_provider {
            Some(provider) => provider(file_or_directory, &walk)?,
            None => walk(file_or_directory)?,
        };
        Ok(files
            .into_iter()
            .filter(|file| matches!(extension(file.as_bytes()), b"xlf" | b"xliff"))
            .collect())
    }

    /// `isReadable($fileOrDirectory)`.
    fn is_readable(&self, file_or_directory: &PhpString) -> bool {
        match &self.is_readable_provider {
            Some(provider) => provider(file_or_directory, &is_readable),
            None => is_readable(file_or_directory),
        }
    }
}

impl CommandHandler for XliffLintCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "lint:xliff",
            Some("Lint an XLIFF file and outputs encountered errors"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_argument(
            "filename",
            Some(IS_ARRAY),
            "A file, a directory or \"-\" for reading from STDIN",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "format",
            Shortcut::None,
            Some(VALUE_REQUIRED),
            &format!("The output format (\"{}\")", FORMATS.join("\", \"")),
            Value::Null,
            SuggestedValues::None,
        )?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command lints an XLIFF file and outputs to STDOUT\n",
            "the first encountered syntax error.\n",
            "\n",
            "You can validates XLIFF contents passed from STDIN:\n",
            "\n",
            "  <info>cat filename | %command.invocation% -</info>\n",
            "\n",
            "You can also validate the syntax of a file:\n",
            "\n",
            "  <info>%command.invocation% filename</info>\n",
            "\n",
            "Or of a whole directory:\n",
            "\n",
            "  <info>%command.invocation% dirname</info>\n",
            "\n",
            "The <info>--format</info> option specifies the format of the command output:\n",
            "\n",
            "  <info>%command.invocation% dirname --format=json</info>\n",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        // (array) $input->getArgument('filename')
        let string = |value: &Value| value.to_php_string().unwrap_or_default();
        let filenames: Vec<PhpString> = match input.get_argument("filename")? {
            Value::Null => Vec::new(),
            Value::Array(array) => array.values().map(string).collect(),
            other => vec![string(&other)],
        };
        self.format = Some(match input.get_option("format")? {
            Value::Null => if GithubActionReporter::is_github_action_environment() {
                "github"
            } else {
                "txt"
            }
            .to_owned(),
            other => value_string(&other),
        });
        self.display_correct_files = output.is_verbose();

        if matches!(filenames.as_slice(), [one] if one.as_bytes() == b"-") {
            let mut content = Vec::new();
            std::io::stdin()
                .read_to_end(&mut content)
                .map_err(|e| ConsoleError::Runtime(format!("php://stdin: {e}")))?;
            let info = self.validate(&content, None)?;
            let mut io = SymfonyStyle::new(input, output)?;
            return self.display(&mut io, &[info]);
        }

        if filenames.is_empty() {
            return Err(ConsoleError::Runtime(
                "Please provide a filename or pipe file content to STDIN.".to_owned(),
            ));
        }

        let mut files_info = Vec::new();
        for filename in &filenames {
            if !self.is_readable(filename) {
                return Err(ConsoleError::Runtime(format!(
                    "File or directory \"{filename}\" is not readable."
                )));
            }

            for file in self.get_files(filename)? {
                let content = std::fs::read(local(&file)).map_err(|e| {
                    other(
                        "ErrorException",
                        &format!("file_get_contents({file}): Failed to open stream: {e}"),
                    )
                })?;
                files_info.push(self.validate(&content, Some(&file.to_string_lossy()))?);
            }
        }

        let mut io = SymfonyStyle::new(input, output)?;
        self.display(&mut io, &files_info)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_option_values_for("format") {
            suggestions.suggest_values(&FORMATS.map(Value::string));
        } else if input.must_suggest_argument_values_for("filename") {
            suggestions.suggest_paths();
        }
        Ok(())
    }
}

/// `getTargetLanguageFromFile($xliffContents)`, with the name of the
/// attribute that has it: `trgLang` of an XLIFF 2 document, or
/// `target-language` of the first `file` element.
fn get_target_language_from_file(document: &Document) -> Option<(&'static str, String)> {
    let xliff = document.document_element()?;
    let (element, name) = if document.local_name(xliff) == Some("xliff")
        && document.get_attribute(xliff, "version").starts_with("2.")
    {
        (xliff, "trgLang")
    } else {
        let files = document.get_elements_by_tag_name(document.root(), "file");
        (*files.first()?, "target-language")
    };
    let language = document.get_attribute(element, name);
    (!language.is_empty() && language != "0").then(|| (name, language.to_owned()))
}

/// `displayJson($io, $filesInfo)`.
fn display_json(io: &mut SymfonyStyle<'_>, files_info: &[FileInfo]) -> Result<i64> {
    let mut errors = 0;
    let mut list = PhpArray::new();
    for info in files_info {
        if !info.is_valid() {
            errors += 1;
        }
        let mut item = PhpArray::new();
        // (string) $v['file']
        item.insert("file", Value::string(info.file.clone().unwrap_or_default()));
        item.insert("valid", Value::Bool(info.is_valid()));
        if let Some(messages) = &info.messages {
            let mut array = PhpArray::new();
            for message in messages {
                let mut entry = PhpArray::new();
                entry.insert("line", Value::Int(message.line));
                entry.insert("column", Value::Int(message.column));
                entry.insert("message", Value::string(message.message.clone()));
                push(&mut array, Value::Array(entry));
            }
            item.insert("messages", Value::Array(array));
        }
        push(&mut list, Value::Array(item));
    }

    let json = encode(
        &Value::Array(list),
        JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE,
        512,
    )
    .ok()
    .and_then(|encoded| encoded.json)
    .unwrap_or_default();
    io.writeln_all(&[json], OUTPUT_RAW)?;
    Ok(i64::from(errors > 0))
}

/// `$array[] = $value` on a list.
fn push(array: &mut PhpArray, value: Value) {
    let key = i64::try_from(array.len()).unwrap_or(i64::MAX);
    array.insert(key, value);
}

/// A PHP exception with no console counterpart.
fn other(class: &str, message: &str) -> ConsoleError {
    ConsoleError::Other {
        class: class.to_owned(),
        message: message.to_owned(),
    }
}

/// A value as a string (`(string)` of a scalar).
fn value_string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[expect(non_snake_case, reason = "the test name is PHPUnit's")]
    fn testLintWithoutFilename() -> Result<()> {
        let xliff = r#"<?xml version="1.0"?>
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
        let xliff2 = r#"<?xml version="1.0"?>
<xliff xmlns="urn:oasis:names:tc:xliff:document:2.0" version="2.0" srcLang="en" trgLang="fr">
    <file id="messages">
        <unit id="hello">
            <segment>
                <source>Hello</source>
                <target>Bonjour</target>
            </segment>
        </unit>
    </file>
</xliff>"#;
        for content in [xliff, xliff2] {
            let result =
                XliffLintCommand::new(None, None, true).validate(content.as_bytes(), None)?;

            assert!(result.is_valid());
            assert_eq!(None, result.file);
        }
        Ok(())
    }
}
