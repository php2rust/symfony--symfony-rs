//! Port of Symfony\Bridge\Twig\Command\LintCommand.php: `lint:twig`,
//! which tokenizes, parses and compiles templates and reports the syntax
//! errors (and, with `--show-deprecations`, the deprecations) it finds.
//!
//! The command reads the `twig` service ([`EnvironmentObject`]): each
//! thread builds its own Twig environment from it. Upstream sets an
//! `ArrayLoader` with the template while it parses it; the parser and
//! compiler of this port never read the loader, so the loader stays.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Command/LintCommand.php

use std::io::Read;
use std::path::Path;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::json::{
    JSON_INVALID_UTF8_SUBSTITUTE, JSON_PRETTY_PRINT, JSON_UNESCAPED_SLASHES, encode,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use regex::bytes::Regex;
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
use symfony_console::input::input_option::{Shortcut, VALUE_IS_ARRAY, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::{OUTPUT_RAW, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_finder::{Args, Finder};
use twig::Source;

use crate::service::{EnvironmentObject, FilesystemLoaderObject};

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// `LintCommand::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Command\\LintCommand";

/// `getAvailableFormatOptions()`.
const FORMATS: [&str; 3] = ["txt", "json", "github"];

/// ` at line (\d+)[ .]` in a deprecation message.
static AT_LINE: LazyLock<Regex> = LazyLock::new(|| {
    #[expect(clippy::unwrap_used, reason = "a constant pattern")]
    Regex::new(r" at line (\d+)[ .]").unwrap()
});

/// A deprecation `validate()` collected: its line is the matched digits
/// (a string), or 0 when the message has no line.
#[derive(Debug, Clone)]
struct DeprecationInfo {
    message: PhpString,
    file: String,
    line: Value,
}

/// What `validate()` returns for a template.
#[derive(Debug)]
struct FileInfo {
    template: Vec<u8>,
    file: String,
    outcome: Outcome,
}

#[derive(Debug)]
enum Outcome {
    /// `'valid' => true` with the deprecations.
    Valid(Vec<DeprecationInfo>),
    /// `'valid' => false` with the error's template line, raw message
    /// (`getRawMessage()`) and message (`getMessage()`).
    Invalid {
        line: i64,
        raw_message: String,
        message: String,
    },
}

/// A subclass's `findFiles($filename)`: given the file name and the
/// parent's `findFiles()` (`TwigBundle`'s resolves `@Bundle` paths first).
pub type FindFiles =
    Box<dyn Fn(&str, &dyn Fn(&str) -> Result<Vec<String>>) -> Result<Vec<String>> + Send + Sync>;

/// `LintCommand`.
pub struct LintCommand {
    twig: Arc<EnvironmentObject>,
    name_patterns: Vec<String>,
    excludes: Vec<String>,
    format: String,
    find_files: Option<FindFiles>,
}

impl LintCommand {
    /// `new LintCommand($twig, $namePatterns)` as a console command.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(
        name: Option<&str>,
        twig: Arc<EnvironmentObject>,
        name_patterns: Option<Vec<String>>,
    ) -> Result<Command> {
        Command::with_handler(Self::new(twig, name_patterns), name)
    }

    /// `new LintCommand($twig, $namePatterns)`: `['*.twig']` by default.
    #[must_use]
    pub fn new(twig: Arc<EnvironmentObject>, name_patterns: Option<Vec<String>>) -> Self {
        Self {
            twig,
            name_patterns: name_patterns.unwrap_or_else(|| vec!["*.twig".to_owned()]),
            excludes: Vec::new(),
            format: String::new(),
            find_files: None,
        }
    }

    /// The command with a subclass's `findFiles()`.
    #[must_use]
    pub fn with_find_files(mut self, find_files: FindFiles) -> Self {
        self.find_files = Some(find_files);
        self
    }

    /// `getFilesInfo($filenames, $showDeprecations)`.
    fn get_files_info(
        &self,
        filenames: &[String],
        show_deprecations: bool,
    ) -> Result<Vec<FileInfo>> {
        let mut files_info = Vec::new();
        for filename in filenames {
            for file in self.find_files(filename)? {
                let template = std::fs::read(&file).map_err(|e| ConsoleError::Other {
                    class: "ErrorException".to_owned(),
                    message: format!("file_get_contents({file}): Failed to open stream: {e}"),
                })?;
                files_info.push(self.validate(template, &file, show_deprecations)?);
            }
        }

        Ok(files_info)
    }

    /// `findFiles($filename)`: a subclass's, or [`Self::parent_find_files`].
    fn find_files(&self, filename: &str) -> Result<Vec<String>> {
        match &self.find_files {
            Some(find_files) => find_files(filename, &|f| self.parent_find_files(f)),
            None => self.parent_find_files(filename),
        }
    }

    /// This class's `findFiles($filename)`: the file, or the files of the
    /// directory whose names match the name patterns, outside the
    /// excluded directories.
    fn parent_find_files(&self, filename: &str) -> Result<Vec<String>> {
        let path = Path::new(filename);
        if path.is_file() {
            return Ok(vec![filename.to_owned()]);
        } else if path.is_dir() {
            let mut finder = Finder::create();
            finder
                .files()
                .r#in(filename)
                .map_err(|e| finder_error(&e))?
                .name(Args(
                    self.name_patterns
                        .iter()
                        .map(|p| p.clone().into_bytes())
                        .collect(),
                ))
                .exclude(Args(
                    self.excludes
                        .iter()
                        .map(|e| e.clone().into_bytes())
                        .collect(),
                ));
            return finder
                .get_iterator()
                .map_err(|e| finder_error(&e))?
                .map(|file| {
                    file.map(|f| String::from_utf8_lossy(f.get_pathname()).into_owned())
                        .map_err(|e| finder_error(&e))
                })
                .collect();
        }

        Err(ConsoleError::Runtime(format!(
            "File or directory \"{filename}\" is not readable."
        )))
    }

    /// `validate($template, $file, $collectDeprecation)`: tokenizes,
    /// parses and compiles the template; with `collect_deprecation`, the
    /// deprecations this triggers are kept.
    fn validate(
        &self,
        template: Vec<u8>,
        file: &str,
        collect_deprecation: bool,
    ) -> Result<FileInfo> {
        let compile = |environment: &twig::Environment| {
            environment
                .tokenize(Source::new(template.clone(), file))
                .and_then(|stream| environment.parse(stream))
                .and_then(|node_tree| {
                    twig::compiler::Compiler::new(environment).compile(&node_tree)
                })
        };
        let (result, deprecations) = if collect_deprecation {
            let (result, deprecations) = symfony_deprecation_contracts::collect(|| {
                self.twig
                    .with_environment(|environment| Ok(compile(environment)))
            });
            (
                result,
                deprecations.into_iter().map(|d| d.message).collect(),
            )
        } else {
            (
                self.twig
                    .with_environment(|environment| Ok(compile(environment))),
                Vec::new(),
            )
        };
        let result = result.map_err(|e| ConsoleError::Other {
            class: e.class().to_owned(),
            message: String::from_utf8_lossy(e.message()).into_owned(),
        })?;

        let outcome = match result {
            Ok(_) => Outcome::Valid(
                deprecations
                    .into_iter()
                    .map(|message: Vec<u8>| {
                        let line = AT_LINE
                            .captures(&message)
                            .map_or(Value::Int(0), |captures| {
                                Value::String(PhpString::from(&captures[1]))
                            });
                        DeprecationInfo {
                            message: PhpString::from(message),
                            file: file.to_owned(),
                            line,
                        }
                    })
                    .collect(),
            ),
            Err(e) => Outcome::Invalid {
                line: e.template_line(),
                raw_message: String::from_utf8_lossy(e.raw_message()).into_owned(),
                message: String::from_utf8_lossy(e.message()).into_owned(),
            },
        };

        Ok(FileInfo {
            template,
            file: file.to_owned(),
            outcome,
        })
    }

    /// `display($input, $output, $io, $files)`.
    fn display(
        &self,
        output: &mut dyn OutputInterface,
        input: &Input,
        files: &[FileInfo],
    ) -> Result<i64> {
        match self.format.as_str() {
            "txt" => display_txt(input, output, files, false),
            "json" => display_json(output, files),
            "github" => display_txt(input, output, files, true),
            _ => Err(ConsoleError::InvalidArgument(format!(
                "Supported formats are \"{}\".",
                FORMATS.join("\", \"")
            ))),
        }
    }
}

impl CommandHandler for LintCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "lint:twig",
            Some("Lint a Twig template and outputs encountered errors"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_option(
            "format",
            Shortcut::None,
            Some(VALUE_REQUIRED),
            &format!("The output format (\"{}\")", FORMATS.join("\", \"")),
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "show-deprecations",
            Shortcut::None,
            Some(VALUE_NONE),
            "Show deprecations as errors",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_argument(
            "filename",
            Some(IS_ARRAY),
            "A file, a directory or \"-\" for reading from STDIN",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "excludes",
            Shortcut::None,
            Some(VALUE_REQUIRED | VALUE_IS_ARRAY),
            "Excluded directories",
            Value::Array(PhpArray::new()),
            SuggestedValues::None,
        )?;
        command.set_help(include_str!("lint_command_help.txt"));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let mut filenames = strings(&input.get_argument("filename")?);
        let show_deprecations = input.get_option("show-deprecations")?.is_truthy();
        self.excludes = strings(&input.get_option("excludes")?);
        self.format = match input.get_option("format")? {
            Value::Null => if GithubActionReporter::is_github_action_environment() {
                "github"
            } else {
                "txt"
            }
            .to_owned(),
            format => value_string(&format),
        };

        if filenames == ["-"] {
            let mut template = Vec::new();
            std::io::stdin()
                .read_to_end(&mut template)
                .map_err(|e| ConsoleError::Runtime(format!("php://stdin: {e}")))?;
            let info = self.validate(template, "Standard Input", show_deprecations)?;
            return self.display(output, input, &[info]);
        }

        if filenames.is_empty() {
            let loader = self.twig.loader();
            if let Some(loader) = FilesystemLoaderObject::of(&loader) {
                filenames = loader
                    .paths()
                    .into_iter()
                    .flat_map(|(_, paths)| paths)
                    .collect();
            }

            if filenames.is_empty() {
                return Err(ConsoleError::Runtime(
                    "Please provide a filename or pipe template content to STDIN.".to_owned(),
                ));
            }
        }

        let files_info = self.get_files_info(&filenames, show_deprecations)?;
        self.display(output, input, &files_info)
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

/// `displayTxt($output, $io, $filesInfo, $errorAsGithubAnnotations)`.
fn display_txt(
    input: &Input,
    output: &mut dyn OutputInterface,
    files_info: &[FileInfo],
    error_as_github_annotations: bool,
) -> Result<i64> {
    let mut errors = 0;
    let verbose = output.is_verbose();
    let deprecations: Vec<&DeprecationInfo> = files_info
        .iter()
        .filter_map(|info| match &info.outcome {
            Outcome::Valid(deprecations) => Some(deprecations),
            Outcome::Invalid { .. } => None,
        })
        .flatten()
        .collect();

    for deprecation in &deprecations {
        let line = php2rs_compatibility_tools::value::ops::to_int(&deprecation.line);
        let message = deprecation.message.to_string_lossy();
        if error_as_github_annotations {
            GithubActionReporter::new(output).error(
                &message,
                Some(&deprecation.file),
                (line > 0).then_some(line),
                None,
            )?;
        }
        let mut io = SymfonyStyle::new(input, output)?;
        render_deprecation(&mut io, line, &message, &deprecation.file)?;
    }

    for info in files_info {
        match &info.outcome {
            Outcome::Valid(_) if verbose => {
                let in_file = if info.file.is_empty() {
                    String::new()
                } else {
                    format!(" in {}", OutputFormatter::escape(&info.file))
                };
                SymfonyStyle::new(input, output)?
                    .comment(&[&format!("<info>OK</info>{in_file}")])?;
            }
            Outcome::Valid(_) => {}
            Outcome::Invalid {
                line, raw_message, ..
            } => {
                errors += 1;
                if error_as_github_annotations {
                    GithubActionReporter::new(output).error(
                        raw_message,
                        Some(&info.file),
                        (*line > 0).then_some(*line),
                        None,
                    )?;
                }
                let mut io = SymfonyStyle::new(input, output)?;
                render_exception(&mut io, &info.template, *line, raw_message, &info.file)?;
            }
        }
    }

    let mut io = SymfonyStyle::new(input, output)?;
    if errors == 0 {
        io.success(&[&format!(
            "All {} Twig files contain valid syntax.",
            files_info.len()
        )])?;
    } else {
        io.warning(&[&format!(
            "{} Twig files have valid syntax and {errors} contain errors.",
            files_info.len() - errors
        )])?;
    }

    Ok(i64::from(!deprecations.is_empty() || errors > 0))
}

/// `displayJson($output, $filesInfo)`: the files info without the
/// templates, with the error message instead of the exception.
fn display_json(output: &mut dyn OutputInterface, files_info: &[FileInfo]) -> Result<i64> {
    let mut errors = 0;
    let mut list = Vec::with_capacity(files_info.len());
    for info in files_info {
        let mut entry = PhpArray::new();
        entry.insert("file", Value::string(info.file.as_str()));
        match &info.outcome {
            Outcome::Valid(deprecations) => {
                let deprecations = deprecations.iter().map(|deprecation| {
                    let mut item = PhpArray::new();
                    item.insert("message", Value::String(deprecation.message.clone()));
                    item.insert("file", Value::string(deprecation.file.as_str()));
                    item.insert("line", deprecation.line.clone());
                    Value::Array(item)
                });
                entry.insert("deprecations", Value::Array(PhpArray::list(deprecations)));
                entry.insert("valid", Value::Bool(true));
            }
            Outcome::Invalid { line, message, .. } => {
                entry.insert("line", Value::Int(*line));
                entry.insert("valid", Value::Bool(false));
                entry.insert("message", Value::string(message.as_str()));
                errors += 1;
            }
        }
        list.push(Value::Array(entry));
    }

    let json = encode(
        &Value::Array(PhpArray::list(list)),
        JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE,
        512,
    )
    .ok()
    .and_then(|encoded| encoded.json)
    .unwrap_or_default();
    output.write_messages(&[&json], true, OUTPUT_RAW)?;

    Ok(errors.min(1))
}

/// `renderDeprecation($output, $line, $message, $file, $githubReporter)`
/// without the GitHub annotation (written by the caller first).
fn render_deprecation(
    io: &mut SymfonyStyle<'_>,
    line: i64,
    message: &str,
    file: &str,
) -> Result<()> {
    if file.is_empty() {
        io.text(&[&format!("<info> DEPRECATION </info> (line {line})")])?;
    } else {
        io.text(&[&format!(
            "<info> DEPRECATION </info> in {} (line {line})",
            OutputFormatter::escape(file)
        )])?;
    }

    io.text(&[&format!(
        "<info> >> {}</info> ",
        OutputFormatter::escape(message)
    )])
}

/// `renderException($output, $template, $exception, $file,
/// $githubReporter)` without the GitHub annotation (written by the
/// caller first): the lines around the error's line, with the message.
fn render_exception(
    io: &mut SymfonyStyle<'_>,
    template: &[u8],
    line: i64,
    raw_message: &str,
    file: &str,
) -> Result<()> {
    if file.is_empty() {
        io.text(&[&format!("<error> ERROR </error> (line {line})")])?;
    } else {
        io.text(&[&format!(
            "<error> ERROR </error> in {} (line {line})",
            OutputFormatter::escape(file)
        )])?;
    }

    let raw_message = OutputFormatter::escape(raw_message);

    // If the line is not known (this might happen for deprecations if we fail at detecting the line for instance),
    // we render the message without context, to ensure the message is displayed.
    if line <= 0 {
        return io.text(&[&format!("<error> >> {raw_message}</error> ")]);
    }

    for (line_number, code) in get_context(template, line, 3) {
        io.text(&[&format!(
            "{} {:<6} {}",
            if line_number == line {
                "<error> >> </error>"
            } else {
                "    "
            },
            line_number,
            OutputFormatter::escape(&String::from_utf8_lossy(code))
        )])?;
        if line_number == line {
            io.text(&[&format!("<error> >> {raw_message}</error> ")])?;
        }
    }

    Ok(())
}

/// `getContext($template, $line, $context)`: the template's lines from
/// `line - context` to `line + context - 1`, numbered from 1.
fn get_context(template: &[u8], line: i64, context: i64) -> Vec<(i64, &[u8])> {
    let lines: Vec<&[u8]> = template.split(|&b| b == b'\n').collect();
    let count = i64::try_from(lines.len()).unwrap_or(i64::MAX);

    let mut position = 0.max(line - context);
    let max = count.min(line - 1 + context);

    let mut result = Vec::new();
    while position < max {
        let index = usize::try_from(position).unwrap_or(usize::MAX);
        if let Some(code) = lines.get(index) {
            result.push((position + 1, *code));
        }
        position += 1;
    }

    result
}

/// An array argument or option as strings.
fn strings(value: &Value) -> Vec<String> {
    match value {
        Value::Null => Vec::new(),
        Value::Array(array) => array.values().map(value_string).collect(),
        other => vec![value_string(other)],
    }
}

/// `(string) $value`.
fn value_string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// A Finder error as the exception it is in PHP.
fn finder_error(e: &symfony_finder::Error) -> ConsoleError {
    ConsoleError::Other {
        class: e.class().to_owned(),
        message: e.to_string(),
    }
}
